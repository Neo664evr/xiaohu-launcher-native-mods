//! The layouts of our textures in the list being recorded, and the barriers between its commands (`docs/PC_RENDER.md`, "Barriers").
//!
//! The rule that keeps lists independent of each other: every texture is at **home** (`COMMON`) when a list begins and when it ends. Home
//! is good for reading and copying on any queue, so only three things leave it: what shaders write, targets, and depth.
//!
//! * What shaders write is what the engine says: its barriers, and its note of the first state it wants a texture in in a segment
//!   ([`Tracker::state`]). That is remembered over the ends of our lists ([`Tracker::enter`]).
//! * A target is one as long as it is bound ([`Tracker::bind`]): the next draw into something else, a dispatch or a copy takes it back to
//!   what the engine said of it. So the engine's own barriers for its targets are not needed, and neither is its book-keeping of them.
//!
//! What a barrier without a change of layout waits for ([`super::waits`]) is everything in front of it, or, between two commands of the engine's and
//! with `XIAOHU_NATIVE_PC_EXACT_WAITS=1`, what the engine says. On an idle card that is 1 us either way; where there is work, a wait for everything
//! keeps the card from doing side by side what has nothing to do with each other. What does count too is that a texture's barrier says
//! exactly what is done in the layout it is written in ([`Layout::uses`]): "anything by anybody" on both sides took 2.6 us instead of a half
//! (measured in `barriers_cost.rs`), and there are some hundred in a frame.
//!
//! Before a command, only the way from the first layout of a part to the last counts ([`Tracker::settle`]): no command has seen the ones between.
//! So each part changes once at the most, and one call does for all.
use std::sync::Arc;

use windows::Win32::Graphics::Direct3D12::*;

use super::decode::Part;
use super::fast::Map;
use super::textures::Tex;
use super::waits::{Wait, Waits};
use crate::engine::parts::FEWER_CHANGES;

/// A layout a texture of ours can have.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub(crate) enum Layout {
    Home,
    /// Shaders write it.
    Written,
    Target,
    Depth,
    /// Depth that is tested against and may be read by shaders at the same time.
    DepthRead,
}

impl Layout {
    fn api(self) -> D3D12_BARRIER_LAYOUT {
        match self {
            Layout::Home => D3D12_BARRIER_LAYOUT_COMMON,
            Layout::Written => D3D12_BARRIER_LAYOUT_UNORDERED_ACCESS,
            Layout::Target => D3D12_BARRIER_LAYOUT_RENDER_TARGET,
            Layout::Depth => D3D12_BARRIER_LAYOUT_DEPTH_STENCIL_WRITE,
            Layout::DepthRead => D3D12_BARRIER_LAYOUT_DIRECT_QUEUE_GENERIC_READ,
        }
    }

    /// Who does something with a texture in this layout, and what.
    fn uses(self) -> (D3D12_BARRIER_SYNC, D3D12_BARRIER_ACCESS) {
        match self {
            // (Read by anybody, and copied from and into.)
            Layout::Home => (D3D12_BARRIER_SYNC_ALL, D3D12_BARRIER_ACCESS_COMMON),
            Layout::Written => (
                D3D12_BARRIER_SYNC(D3D12_BARRIER_SYNC_ALL_SHADING.0 | D3D12_BARRIER_SYNC_CLEAR_UNORDERED_ACCESS_VIEW.0),
                D3D12_BARRIER_ACCESS_UNORDERED_ACCESS,
            ),
            Layout::Target => (D3D12_BARRIER_SYNC_RENDER_TARGET, D3D12_BARRIER_ACCESS_RENDER_TARGET),
            Layout::Depth => (D3D12_BARRIER_SYNC_DEPTH_STENCIL, D3D12_BARRIER_ACCESS_DEPTH_STENCIL_WRITE),
            Layout::DepthRead => (
                D3D12_BARRIER_SYNC(D3D12_BARRIER_SYNC_DEPTH_STENCIL.0 | D3D12_BARRIER_SYNC_ALL_SHADING.0),
                D3D12_BARRIER_ACCESS(D3D12_BARRIER_ACCESS_DEPTH_STENCIL_READ.0 | D3D12_BARRIER_ACCESS_SHADER_RESOURCE.0),
            ),
        }
    }
}

/// A part of a texture: levels, slices and planes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Range {
    pub(crate) mips: [u32; 2],
    pub(crate) slices: [u32; 2],
    pub(crate) planes: [u32; 2],
}

/// `[mips, slices, planes]` of a texture.
fn shape(tex: &Tex) -> [u32; 3] {
    [tex.title.mips.max(1), tex.title.slices(), tex.planes.max(1)]
}

impl Range {
    pub(crate) fn whole(tex: &Tex) -> Range {
        let [m, s, p] = shape(tex);
        Range { mips: [0, m], slices: [0, s], planes: [0, p] }
    }

    /// The engine's short form of a part (`+0x4dbe170`): first level, plane and slice; their numbers; the texture's levels, or everything.
    pub(crate) fn of_engine(words: [u16; 3], tex: &Tex) -> Range {
        if words[2] >= 0xf000 {
            return Range::whole(tex);
        }
        let [first, count, _] = words.map(u32::from);
        Range { mips: [first & 0xf, count & 0xf], slices: [first >> 5, count >> 5], planes: [first >> 4 & 1, 1 + (count >> 4 & 1)] }.within(tex)
    }

    /// A barrier's `D3D12_BARRIER_SUBRESOURCE_RANGE`.
    pub(crate) fn of_barrier(sub: [u32; 6], tex: &Tex) -> Range {
        let [mips, slices, _] = shape(tex);
        if sub[1] != 0 {
            return Range { mips: [sub[0], sub[1]], slices: [sub[2], sub[3]], planes: [sub[4], sub[5]] }.within(tex);
        }
        if sub[0] == u32::MAX {
            return Range::whole(tex);
        }
        Range::one(sub[0], mips, slices).within(tex)
    }

    /// The subresource of number `n`.
    pub(crate) fn one(n: u32, mips: u32, slices: u32) -> Range {
        Range { mips: [n % mips, 1], slices: [n / mips % slices, 1], planes: [n / (mips * slices), 1] }
    }

    /// What a target view names, of plane `plane`.
    pub(crate) fn of_part(part: &Part, plane: u32) -> Range {
        Range { mips: [part.first_mip, part.mips], slices: [part.first_slice, part.slices], planes: [plane, 1] }
    }

    fn within(self, tex: &Tex) -> Range {
        let cut = |[first, count]: [u32; 2], of: u32| {
            let first = first.min(of);
            [first, count.min(of - first)]
        };
        let [m, s, p] = shape(tex);
        Range { mips: cut(self.mips, m), slices: cut(self.slices, s), planes: cut(self.planes, p) }
    }

    /// The numbers of its subresources in a texture of `mips` levels and `slices` slices.
    fn each(self, mips: u32, slices: u32) -> impl Iterator<Item = usize> {
        let run = |[first, count]: [u32; 2]| first..first + count;
        run(self.planes).flat_map(move |p| run(self.slices).flat_map(move |s| run(self.mips).map(move |m| (m + mips * (s + slices * p)) as usize)))
    }

    fn api(self) -> D3D12_BARRIER_SUBRESOURCE_RANGE {
        D3D12_BARRIER_SUBRESOURCE_RANGE {
            IndexOrFirstMipLevel: self.mips[0],
            NumMipLevels: self.mips[1],
            FirstArraySlice: self.slices[0],
            NumArraySlices: self.slices[1],
            FirstPlane: self.planes[0],
            NumPlanes: self.planes[1],
        }
    }
}

struct State {
    tex: Arc<Tex>,
    /// Of each subresource: the layout it has, and the one the engine said.
    now: Box<[Layout]>,
    want: Box<[Layout]>,
    /// The list being recorded may write it.
    wrote: bool,
}

/// A bound target: the texture, its part and the layout it must have.
#[derive(Clone)]
pub(crate) struct Bound {
    pub(crate) tex: Arc<Tex>,
    pub(crate) range: Range,
    pub(crate) layout: Layout,
}

impl Bound {
    /// For people.
    pub(crate) fn says(&self) -> String {
        format!("tex{}:{:?}", self.tex.id, self.layout)
    }
}

/// One texture barrier to come. Of a depth texture whose twins shaders write ([`Tex::twins`]), [`Layout::Written`] is the twins': the texture
/// itself is at home meanwhile, and the texels go to the other side when that one is next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Change {
    /// The texture's ([`Tex::id`]).
    id: u32,
    resource: usize,
    /// What shaders write in place of each of its planes (0: the texture has none such).
    twins: [usize; 2],
    /// The levels and slices there are.
    of: [u32; 2],
    from: Layout,
    to: Layout,
    /// `None`: all of it.
    range: Option<Range>,
    /// On the way to the twins: what is there is not needed any more, so no texels are copied ([`Tracker::anew`]).
    anew: bool,
}

/// The texture barriers to come. Those of one batch go into one call, in no order; what changes a part a second time waits for the next.
#[derive(Default)]
struct Pending {
    changes: Vec<Change>,
    /// Where the last batch begins, and those before it.
    batch: usize,
    before: Vec<usize>,
}

impl Pending {
    fn clear(&mut self) {
        self.changes.clear();
        self.before.clear();
        self.batch = 0;
    }

    /// `true`: two changes of a part took each other back, but what was written between must still be seen.
    fn push(&mut self, c: Change) -> bool {
        if let Some(i) = self.changes[self.batch..].iter().position(|o| o.resource == c.resource && o.meets(&c)) {
            let i = self.batch + i;
            if self.changes[i].range == c.range {
                debug_assert_eq!(self.changes[i].to, c.from);
                self.changes[i].to = c.to;
                self.changes[i].anew = false;
                // (The twins may have been made between the two: with none the depth texture itself would become what no shader may write.)
                if c.twins[0] != 0 {
                    self.changes[i].twins = c.twins;
                }
                if self.changes[i].from == c.to {
                    self.changes.swap_remove(i);
                    return true;
                }
                return false;
            }
            self.before.push(self.batch);
            self.batch = self.changes.len();
        }
        self.changes.push(c);
        false
    }
}

/// One texture barrier.
fn barrier(resource: usize, from: Layout, to: Layout, range: Option<Range>) -> D3D12_TEXTURE_BARRIER {
    let ((before, wrote), (after, does)) = (from.uses(), to.uses());
    D3D12_TEXTURE_BARRIER {
        SyncBefore: before,
        SyncAfter: after,
        AccessBefore: wrote,
        AccessAfter: does,
        LayoutBefore: from.api(),
        LayoutAfter: to.api(),
        // SAFETY: the texture's own pointer, which its state keeps alive; it is only lent (nothing counts it).
        pResource: unsafe { std::mem::transmute::<usize, std::mem::ManuallyDrop<Option<ID3D12Resource>>>(resource) },
        Subresources: range.map_or(D3D12_BARRIER_SUBRESOURCE_RANGE { IndexOrFirstMipLevel: u32::MAX, ..Default::default() }, Range::api),
        Flags: D3D12_TEXTURE_BARRIER_FLAG_NONE,
    }
}

/// The same barrier in a Radeon's list for a compute queue: of the programs there are only those that compute. (The debug layer takes the other stages beside them
/// too, but a driver need not know what to do with them there; our classic engine does not name them either.)
fn of_a_compute_queue(b: &mut D3D12_TEXTURE_BARRIER) {
    for sync in [&mut b.SyncBefore, &mut b.SyncAfter] {
        if sync.0 & D3D12_BARRIER_SYNC_ALL_SHADING.0 != 0 {
            *sync = D3D12_BARRIER_SYNC(sync.0 & !D3D12_BARRIER_SYNC_ALL_SHADING.0 | D3D12_BARRIER_SYNC_COMPUTE_SHADING.0);
        }
    }
}

/// Puts what takes a texture of `mips` levels and `slices` slices from one set of layouts to another into parts: each subresource that changes is in
/// one of them, none that stays is in any. Levels next to each other are one part, and so are slices whose levels all do the same.
fn parts([mips, slices]: [u32; 2], was: &[Layout], then: &[Layout], mut put: impl FnMut(Layout, Layout, Option<Range>)) {
    let step = |i: usize| (was[i], then[i]);
    let first = step(0);
    if (1..was.len()).all(|i| step(i) == first) {
        if first.0 != first.1 {
            put(first.0, first.1, None);
        }
        return;
    }
    let of_plane = (mips * slices) as usize;
    for plane in 0..was.len() / of_plane {
        let at = |s: u32, m: u32| step(plane * of_plane + (s * mips + m) as usize);
        let mut s = 0;
        while s < slices {
            let end = (s + 1..slices).find(|&e| (0..mips).any(|m| at(e, m) != at(s, m))).unwrap_or(slices);
            let mut m = 0;
            while m < mips {
                let (from, to) = at(s, m);
                let over = (m + 1..mips).find(|&o| at(s, o) != (from, to)).unwrap_or(mips);
                if from != to {
                    put(from, to, Some(Range { mips: [m, over - m], slices: [s, end - s], planes: [plane as u32, 1] }));
                }
                m = over;
            }
            s = end;
        }
    }
}

/// One call's barriers: these waits (`globals`: room for them), and these layouts change.
fn put(list: &ID3D12GraphicsCommandList7, waits: &Waits, globals: &mut Vec<D3D12_GLOBAL_BARRIER>, textures: &[D3D12_TEXTURE_BARRIER]) -> bool {
    waits.write(globals);
    let group = |kind, n: usize, anonymous| D3D12_BARRIER_GROUP { Type: kind, NumBarriers: n as u32, Anonymous: anonymous };
    let global = group(D3D12_BARRIER_TYPE_GLOBAL, globals.len(), D3D12_BARRIER_GROUP_0 { pGlobalBarriers: globals.as_ptr() });
    let texture = group(D3D12_BARRIER_TYPE_TEXTURE, textures.len(), D3D12_BARRIER_GROUP_0 { pTextureBarriers: textures.as_ptr() });
    let groups = [global, texture];
    let which = match (globals.is_empty(), textures.is_empty()) {
        (false, false) => &groups[..],
        (false, true) => &groups[..1],
        (true, false) => &groups[1..],
        (true, true) => return false,
    };
    // SAFETY: the arrays live for the call, the textures in the tracker's states.
    unsafe { list.Barrier(which) };
    true
}

/// Copies the parts of a texture whose twins take over, or give back.
fn hand_over(list: &ID3D12GraphicsCommandList7, c: &Change) {
    let [mips, slices] = c.of;
    for i in c.parts().each(mips, slices) {
        let (plane, of_plane) = (i as u32 / (mips * slices), i as u32 % (mips * slices));
        let place = |resource: usize, part: u32| D3D12_TEXTURE_COPY_LOCATION {
            // SAFETY: as in [`barrier`].
            pResource: unsafe { std::mem::transmute::<usize, std::mem::ManuallyDrop<Option<ID3D12Resource>>>(resource) },
            Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: part },
        };
        // (A twin has the one plane it stands for.)
        let (own, twin) = (place(c.resource, i as u32), place(c.twins[plane as usize], of_plane));
        let (to, from) = if c.to == Layout::Written { (twin, own) } else { (own, twin) };
        // SAFETY: a plane and a texture of the same shape and family, both at home.
        unsafe { list.CopyTextureRegion(&to, 0, 0, 0, &from, None) };
    }
}

impl Change {
    fn new(tex: &Tex, from: Layout, to: Layout, range: Option<Range>) -> Change {
        let [mips, slices, _] = shape(tex);
        Change {
            id: tex.id,
            resource: windows::core::Interface::as_raw(&tex.resource) as usize,
            twins: tex.twins().map(|t| t.map_or(0, |t| windows::core::Interface::as_raw(t) as usize)),
            of: [mips, slices],
            from,
            to,
            range,
            anew: false,
        }
    }

    /// It hands the texels to the twins or back.
    fn hands_over(&self) -> bool {
        self.twins[0] != 0 && (self.from == Layout::Written) != (self.to == Layout::Written)
    }

    /// It copies texels on the way.
    fn copies(&self) -> bool {
        self.hands_over() && !(self.anew && self.to == Layout::Written)
    }

    /// The part it is of, of a texture with twins.
    fn parts(&self) -> Range {
        let planes = 1 + u32::from(self.twins[1] != 0);
        self.range.unwrap_or(Range { mips: [0, self.of[0]], slices: [0, self.of[1]], planes: [0, planes] })
    }

    /// The barriers of the twins for its part.
    fn of_twins(&self, from: Layout, to: Layout) -> impl Iterator<Item = D3D12_TEXTURE_BARRIER> {
        let (twins, of, parts) = (self.twins, self.range, self.parts());
        (parts.planes[0]..parts.planes[0] + parts.planes[1])
            .map(move |plane| barrier(twins[plane as usize], from, to, of.map(|r| Range { planes: [0, 1], ..r })))
    }

    /// Whether the two have a subresource in common (of the same texture).
    fn meets(&self, other: &Change) -> bool {
        let (Some(a), Some(b)) = (self.range, other.range) else { return true };
        let runs = [(a.mips, b.mips), (a.slices, b.slices), (a.planes, b.planes)];
        runs.iter().all(|(x, y)| x[0] < y[0] + y[1] && y[0] < x[0] + x[1])
    }
}

/// Since the start (one recorder's).
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Counts {
    pub(crate) emitted: u64,
    pub(crate) textures: u64,
    pub(crate) entered: u64,
    /// Parts of depth textures copied to what shaders write, or back; and those that were not, because the engine writes them anew.
    pub(crate) handed: u64,
    pub(crate) anew: u64,
}

/// See the module. One for each context.
#[derive(Default)]
pub(crate) struct Tracker {
    states: Map<u32, State>,
    bound: Vec<Bound>,
    /// The bound targets are in their layouts.
    settled: bool,
    pending: Pending,
    /// What was written before must be seen by what comes: these waits.
    waits: Waits,
    /// Scratch lists of barriers and layouts, kept between emits.
    before: Vec<D3D12_TEXTURE_BARRIER>,
    after: Vec<D3D12_TEXTURE_BARRIER>,
    globals: Vec<D3D12_GLOBAL_BARRIER>,
    last: Vec<Layout>,
    /// The lists go to a compute queue of a Radeon.
    compute: bool,
    pub(crate) counts: Counts,
}

impl Tracker {
    /// `compute`: for a context that records for a compute queue, on a Radeon.
    pub(crate) fn of(compute: bool) -> Tracker {
        Tracker { compute, ..Tracker::default() }
    }

    /// Changes the layout of a part: one barrier where all of it was in one layout, else one for each subresource.
    fn turn(pending: &mut Pending, waits: &mut Waits, state: &mut State, range: Range, to: impl Fn(usize) -> Layout) {
        let [mips, slices, _] = shape(&state.tex);
        let mut each = range.each(mips, slices);
        let Some(first) = each.next() else { return };
        state.wrote |= range.each(mips, slices).any(|i| to(i) != Layout::Home);
        let (from, target) = (state.now[first], to(first));
        let alike = each.all(|i| state.now[i] == from && to(i) == target);
        if alike {
            if from != target {
                let whole = range == Range::whole(&state.tex);
                if pending.push(Change::new(&state.tex, from, target, (!whole).then_some(range))) {
                    waits.all();
                }
                range.each(mips, slices).for_each(|i| state.now[i] = target);
            }
            return;
        }
        for i in range.each(mips, slices) {
            let (from, to) = (state.now[i], to(i));
            if from != to {
                if pending.push(Change::new(&state.tex, from, to, Some(Range::one(i as u32, mips, slices)))) {
                    waits.all();
                }
                state.now[i] = to;
            }
        }
    }

    fn entry(&mut self, tex: &Arc<Tex>) -> &mut State {
        self.states.entry(tex.id).or_insert_with(|| {
            tex.touch();
            let n = shape(tex).iter().product::<u32>() as usize;
            State { tex: tex.clone(), now: vec![Layout::Home; n].into(), want: vec![Layout::Home; n].into(), wrote: false }
        })
    }

    /// The engine says how a part of a texture is used from here on: shaders write it, or not. `now`: the change is due (a list of ours is
    /// being recorded, and it is no target the part becomes, which binding it sees to).
    pub(crate) fn state(&mut self, tex: &Arc<Tex>, range: Range, written: bool, now: bool) {
        let to = if written && tex.written() { Layout::Written } else { Layout::Home };
        if to == Layout::Home && !self.states.contains_key(&tex.id) {
            return;
        }
        let [mips, slices, _] = shape(tex);
        let state = self.entry(tex);
        range.each(mips, slices).for_each(|i| state.want[i] = to);
        if now {
            Self::turn(&mut self.pending, &mut self.waits, self.states.get_mut(&tex.id).expect("just there"), range, |_| to);
        }
        if self.bound.iter().any(|b| b.tex.id == tex.id) {
            self.settled = false;
        }
    }

    /// Behind [`Self::state`] for the same part, which shaders write from here on: the engine says that what was in it is not needed any more
    /// (`DISCARD`), so nothing of it has to come along to a depth texture's twins. What they hold is as good as what is there: neither means anything.
    pub(crate) fn anew(&mut self, tex: &Tex, range: Range) {
        if tex.twins()[0].is_none() {
            return;
        }
        let of = [tex.title.mips.max(1), tex.title.slices()];
        let within = |r: Range| {
            let all: Vec<usize> = range.each(of[0], of[1]).collect();
            r.each(of[0], of[1]).all(|i| all.contains(&i))
        };
        for c in self.pending.changes[self.pending.batch..].iter_mut().filter(|c| c.id == tex.id && c.to == Layout::Written && c.hands_over()) {
            c.anew |= within(c.range.unwrap_or_else(|| Range::whole(tex)));
        }
    }

    /// What was written before is seen by what comes, whatever either is.
    pub(crate) fn memory(&mut self) {
        self.waits.all();
    }

    /// What comes waits for this, and for no more.
    pub(crate) fn wait(&mut self, w: Wait) {
        self.waits.add(w);
    }

    /// The next draw's targets. (Told again for every draw: nothing to do as long as they are the same and nothing moved them.)
    pub(crate) fn bind(&mut self, targets: &[Bound]) {
        let same = self.bound.len() == targets.len()
            && self.bound.iter().zip(targets).all(|(a, b)| a.tex.id == b.tex.id && a.range == b.range && a.layout == b.layout);
        if same && self.settled {
            return;
        }
        if !same {
            // What is no target any more goes back; what stays one keeps its layout.
            let before = std::mem::take(&mut self.bound);
            for b in before.iter().filter(|b| !targets.iter().any(|t| t.tex.id == b.tex.id && t.range == b.range)) {
                self.back(b);
            }
            self.bound = targets.to_vec();
        }
        for b in targets {
            self.entry(&b.tex);
            let state = self.states.get_mut(&b.tex.id).expect("just there");
            Self::turn(&mut self.pending, &mut self.waits, state, b.range, |_| b.layout);
        }
        self.settled = true;
    }

    /// Nothing is drawn into for now: targets go back to what the engine said of them.
    #[cfg(test)]
    pub(crate) fn unbind(&mut self) {
        for b in std::mem::take(&mut self.bound) {
            self.back(&b);
        }
        self.settled = false;
    }

    fn back(&mut self, b: &Bound) {
        if let Some(state) = self.states.get_mut(&b.tex.id) {
            let want = state.want.clone();
            Self::turn(&mut self.pending, &mut self.waits, state, b.range, |i| want[i]);
        }
    }

    /// A command of ours (a copy) takes the part at home; [`Self::after_visit`] says that it is over.
    pub(crate) fn visit(&mut self, tex: &Arc<Tex>, range: Range) {
        tex.touch();
        if let Some(state) = self.states.get_mut(&tex.id) {
            Self::turn(&mut self.pending, &mut self.waits, state, range, |_| Layout::Home);
        }
    }

    /// What was at home for a command goes back to what the engine said.
    pub(crate) fn after_visit(&mut self, tex: &Arc<Tex>, range: Range) {
        if let Some(state) = self.states.get_mut(&tex.id) {
            let want = state.want.clone();
            Self::turn(&mut self.pending, &mut self.waits, state, range, |i| want[i]);
        }
        if self.bound.iter().any(|b| b.tex.id == tex.id) {
            self.settled = false;
        }
    }

    /// The list being recorded copies something into the texture.
    pub(crate) fn wrote(&mut self, tex: &Arc<Tex>) {
        if tex.in_place.is_some() {
            self.entry(tex).wrote = true;
        }
    }

    /// The textures the list may have written so far (since this was last asked) that the title's processor reads in place ([`Tex::in_place`]).
    pub(crate) fn written(&mut self) -> Vec<Arc<Tex>> {
        let read = |s: &mut State| (std::mem::take(&mut s.wrote) && s.tex.in_place.is_some()).then(|| s.tex.clone());
        self.states.values_mut().filter_map(read).collect()
    }

    /// A list begins: what the engine said of textures in this segment holds for it too. `waited`: whatever runs in front of it in the same call ends
    /// with a wait for everything ([`Self::leave`]), so this one needs none.
    pub(crate) fn enter(&mut self, waited: bool) {
        if !waited {
            self.waits.all();
        }
        self.settled = false;
        debug_assert!(self.pending.changes.is_empty());
        for state in self.states.values_mut() {
            if state.want.iter().any(|w| *w != Layout::Home) {
                self.counts.entered += 1;
                let (whole, want) = (Range::whole(&state.tex), state.want.clone());
                Self::turn(&mut self.pending, &mut self.waits, state, whole, |i| want[i]);
            }
        }
    }

    /// A list ends: everything goes home. Its [`Self::written`].
    pub(crate) fn leave(&mut self) -> Vec<Arc<Tex>> {
        let written = self.written();
        self.bound.clear();
        self.settled = false;
        self.waits.all();
        for state in self.states.values_mut() {
            let whole = Range::whole(&state.tex);
            Self::turn(&mut self.pending, &mut self.waits, state, whole, |_| Layout::Home);
        }
        written
    }

    /// Nothing recorded in the list is worth running: it is as if it had not begun (nothing was sent, everything is at home).
    pub(crate) fn forget(&mut self) {
        self.pending.clear();
        self.waits.clear();
    }

    /// The textures that left home in this segment.
    pub(crate) fn seen(&self) -> Vec<Arc<Tex>> {
        self.states.values().map(|s| s.tex.clone()).collect()
    }

    /// A segment of the engine's ended (no list is open): it says anew what it wants of a texture from here on.
    pub(crate) fn segment(&mut self) {
        debug_assert!(self.states.values().all(|s| s.now.iter().all(|l| *l == Layout::Home)));
        self.states.clear();
    }

    /// Whether a texture is written by shaders as far as the engine said (for the log).
    #[cfg(test)]
    fn layout(&self, tex: &Tex, subresource: usize) -> Layout {
        self.states.get(&tex.id).map_or(Layout::Home, |s| s.now[subresource])
    }

    /// No command has seen a layout between two changes that wait. So of a texture that changes only the way from the first to the last counts, in as few
    /// parts as there can be, and none has to wait for another: one call does for all. (A part that went to and fro has no barrier left, but what
    /// was written before it must still be seen.) Where a depth texture's twins take over or give back, texels are copied on the way, and all stays
    /// as it was said.
    fn settle(&mut self) {
        let Pending { changes, batch, before } = &mut self.pending;
        if changes.len() < 2 {
            // (The rest of its batch may have gone to and fro.)
            *batch = 0;
            before.clear();
            return;
        }
        if changes.iter().any(Change::hands_over) {
            return;
        }
        let (all, mut fro) = (std::mem::take(changes), false);
        for (i, c) in all.iter().enumerate() {
            if all[..i].iter().any(|o| o.id == c.id) {
                continue;
            }
            if !all[i + 1..].iter().any(|o| o.id == c.id) {
                changes.push(*c);
                continue;
            }
            let state = self.states.get_mut(&c.id).expect("a texture with a change that waits has a state");
            let whole = Range::whole(&state.tex);
            let of = |o: &Change| o.range.unwrap_or(whole).each(c.of[0], c.of[1]);
            self.last.clear();
            self.last.extend_from_slice(&state.now);
            // (Backwards: each part to where it was before.)
            for o in all.iter().rev().filter(|o| o.id == c.id) {
                of(o).for_each(|i| state.now[i] = o.from);
            }
            fro |= all.iter().filter(|o| o.id == c.id).any(|o| of(o).any(|i| state.now[i] == self.last[i]));
            parts(c.of, &state.now, &self.last, |from, to, range| changes.push(Change::new(&state.tex, from, to, range)));
            state.now.copy_from_slice(&self.last);
        }
        *batch = 0;
        before.clear();
        if fro {
            self.waits.all();
        }
    }

    /// Puts the barriers that wait into the list, in front of a command of our own: what the engine says waits for what does not speak of that.
    pub(crate) fn emit(&mut self, list: &ID3D12GraphicsCommandList7) {
        if !self.waits.none() {
            self.waits.all();
        }
        self.emit_said(list);
    }

    /// The same in front of a command of the engine's: what waits is what it said.
    pub(crate) fn emit_said(&mut self, list: &ID3D12GraphicsCommandList7) {
        if self.pending.changes.is_empty() {
            if !self.waits.none() {
                self.counts.emitted += u64::from(put(list, &self.waits, &mut self.globals, &[]));
                self.waits.clear();
            }
            self.pending.clear();
            return;
        }
        if FEWER_CHANGES.on() {
            self.settle();
        }
        let changes = std::mem::take(&mut self.pending.changes);
        let mut starts = std::mem::take(&mut self.pending.before);
        starts.push(self.pending.batch);
        let mut before = std::mem::take(&mut self.before);
        let mut after = std::mem::take(&mut self.after);
        for (n, &from) in starts.iter().enumerate() {
            let of = &changes[from..starts.get(n + 1).copied().unwrap_or(changes.len())];
            // What hands texels to twins or back has the copy between two barriers: both sides at home, then where they go.
            before.clear();
            after.clear();
            for c in of {
                if !c.hands_over() {
                    before.push(barrier(c.resource, c.from, c.to, c.range));
                    continue;
                }
                match (c.from, c.to) {
                    (Layout::Written, to) => {
                        before.extend(c.of_twins(Layout::Written, Layout::Home));
                        if to != Layout::Home {
                            after.push(barrier(c.resource, Layout::Home, to, c.range));
                        }
                    }
                    (from, _) => {
                        if from != Layout::Home {
                            before.push(barrier(c.resource, from, Layout::Home, c.range));
                        }
                        after.extend(c.of_twins(Layout::Home, Layout::Written));
                    }
                }
            }
            if self.compute {
                before.iter_mut().chain(&mut after).for_each(of_a_compute_queue);
            }
            let hands = of.iter().filter(|c| c.copies()).count() as u64;
            self.counts.anew += of.iter().filter(|c| c.anew).count() as u64;
            if hands != 0 {
                self.waits.all();
            } else {
                before.append(&mut after);
            }
            self.counts.emitted += u64::from(put(list, &self.waits, &mut self.globals, &before));
            self.waits.clear();
            if hands != 0 {
                of.iter().filter(|c| c.copies()).for_each(|c| hand_over(list, c));
                self.counts.handed += hands;
                self.waits.all();
                self.counts.emitted += u64::from(put(list, &self.waits, &mut self.globals, &after));
                self.waits.clear();
            }
        }
        self.before = before;
        self.after = after;
        self.counts.textures += changes.len() as u64;
        // (Their room is used again.)
        (self.pending.changes, self.pending.before) = (changes, starts);
        self.pending.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::testgpu::Gpu;
    use crate::render::textures::{DEPTH, Shape, TARGET, Textures, UNORDERED};

    fn texture(textures: &Textures, mips: u32, slices: u32, format: u32, flags: u32) -> Arc<Tex> {
        Arc::new(textures.make(Shape { dimension: 3, width: 64, height: 64, depth: slices, mips, format, samples: 1, flags }).expect("a texture"))
    }

    #[test]
    fn on_a_compute_queue_no_stage_that_draws_is_waited_for() {
        for (from, to) in [(Layout::Home, Layout::Written), (Layout::Written, Layout::Home)] {
            let asked = barrier(0, from, to, None);
            let mut b = barrier(0, from, to, None);
            of_a_compute_queue(&mut b);
            for (asked, is, layout) in [(asked.SyncBefore, b.SyncBefore, from), (asked.SyncAfter, b.SyncAfter, to)] {
                if layout == Layout::Home {
                    assert_eq!(is, asked, "everything, as before");
                } else {
                    assert_eq!(is.0, D3D12_BARRIER_SYNC_COMPUTE_SHADING.0 | D3D12_BARRIER_SYNC_CLEAR_UNORDERED_ACCESS_VIEW.0);
                }
            }
            assert_eq!((b.AccessBefore, b.AccessAfter, b.LayoutBefore, b.LayoutAfter), (asked.AccessBefore, asked.AccessAfter, asked.LayoutBefore, asked.LayoutAfter));
        }
        assert!(!Tracker::default().compute && Tracker::of(true).compute);
    }

    #[test]
    fn the_engines_short_ranges_and_barriers_name_the_same_parts() {
        let Some(gpu) = Gpu::get() else { return };
        let textures = Textures::new(&gpu.device).expect("textures");
        let t = texture(&textures, 5, 3, 28, TARGET);
        let r = |mips, slices, planes| Range { mips, slices, planes };
        assert_eq!(Range::of_engine([0xffff, 0xffff, 0xffff], &t), r([0, 5], [0, 3], [0, 1]));
        // Level 2 to 3 of slice 1.
        assert_eq!(Range::of_engine([2 | 1 << 5, 2 | 1 << 5, 0x5003], &t), r([2, 2], [1, 1], [0, 1]));
        assert_eq!(Range::of_barrier([2, 2, 1, 1, 0, 1], &t), r([2, 2], [1, 1], [0, 1]));
        assert_eq!(Range::of_barrier([u32::MAX, 0, 0, 0, 0, 0], &t), Range::whole(&t));
        assert_eq!(Range::of_barrier([7, 0, 0, 0, 0, 0], &t), r([2, 1], [1, 1], [0, 1]));
        // Past the end: what there is of it.
        assert_eq!(Range::of_barrier([4, 9, 2, 9, 0, 9], &t), r([4, 1], [2, 1], [0, 1]));
        assert_eq!(r([1, 2], [1, 2], [0, 1]).each(5, 3).collect::<Vec<_>>(), [6, 7, 11, 12]);
    }

    /// Goes through what a frame does to textures; the debug layer checks every barrier against the ones before it.
    #[test]
    fn textures_leave_home_and_come_back_with_barriers_the_card_takes() {
        let Some(gpu) = Gpu::get() else { return };
        let textures = Textures::new(&gpu.device).expect("textures");
        let colour = texture(&textures, 4, 2, 28, TARGET | UNORDERED);
        let other = texture(&textures, 1, 1, 10, TARGET);
        let depth = texture(&textures, 1, 1, 45, DEPTH);
        let mut t = Tracker::default();
        let target = |tex: &Arc<Tex>, range, layout| Bound { tex: tex.clone(), range, layout };
        let level = |m| Range { mips: [m, 1], slices: [0, 1], planes: [0, 1] };
        let work = crate::render::testgpu::committed(&gpu.device, D3D12_HEAP_TYPE_DEFAULT, 256, D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS);
        // (Whatever changed several times goes in one call: [`Tracker::settle`].)
        for calls in [2, 2] {
            t.enter(false);
            gpu.run(|l| {
                // (A list of barriers alone is something the debug layer remarks on.)
                // SAFETY: a buffer of ours that outlives the run.
                unsafe { l.WriteBufferImmediate(1, &D3D12_WRITEBUFFERIMMEDIATE_PARAMETER { Dest: work.GetGPUVirtualAddress(), Value: 1 }, None) };
                // Shaders write two levels, one is then drawn into and back.
                t.state(&colour, Range { mips: [1, 2], slices: [0, 2], planes: [0, 1] }, true, true);
                t.emit(l);
                assert_eq!((t.layout(&colour, 0), t.layout(&colour, 1), t.layout(&colour, 6)), (Layout::Home, Layout::Written, Layout::Written));
                let planes = |p| Range { mips: [0, 1], slices: [0, 1], planes: [p, 1] };
                let first = [target(&colour, level(1), Layout::Target), target(&depth, planes(0), Layout::DepthRead), target(&depth, planes(1), Layout::Depth)];
                t.bind(&first);
                t.emit(l);
                let before = t.counts.textures;
                t.bind(&first);
                t.emit(l);
                assert_eq!((t.counts.textures, t.layout(&colour, 1)), (before, Layout::Target), "the same targets again cost nothing");
                // The engine reads the level while it is still bound; the next draw takes it back.
                t.state(&colour, level(1), false, true);
                t.emit(l);
                assert_eq!(t.layout(&colour, 1), Layout::Home);
                t.bind(&first);
                t.emit(l);
                assert_eq!(t.layout(&colour, 1), Layout::Target);
                // Another target: the first goes to what was said last, depth stays.
                t.bind(&[target(&other, Range::whole(&other), Layout::Target), first[1].clone(), first[2].clone()]);
                t.emit(l);
                assert_eq!((t.layout(&colour, 1), t.layout(&colour, 2), t.layout(&depth, 0)), (Layout::Home, Layout::Written, Layout::DepthRead));
                t.unbind();
                t.emit(l);
                assert_eq!((t.layout(&other, 0), t.layout(&depth, 1)), (Layout::Home, Layout::Home));
                // Changed twice before a command: one barrier where it is the same part, two calls where it is not.
                let before = (t.counts.emitted, t.counts.textures);
                t.state(&colour, level(2), false, true);
                t.bind(&[target(&colour, level(2), Layout::Target)]);
                t.emit(l);
                assert_eq!((t.counts.emitted - before.0, t.counts.textures - before.1), (1, 1));
                t.unbind();
                t.state(&colour, Range { mips: [1, 3], slices: [0, 1], planes: [0, 1] }, true, true);
                t.visit(&colour, level(2));
                t.emit(l);
                assert_eq!((t.counts.emitted - before.0, t.layout(&colour, 2), t.layout(&colour, 3)), (calls, Layout::Home, Layout::Written));
                t.after_visit(&colour, level(2));
                t.emit(l);
                assert_eq!(t.layout(&colour, 2), Layout::Written);
                t.leave();
                t.emit(l);
            });
            assert!((0..8).all(|i| t.layout(&colour, i) == Layout::Home), "everything is home at the end of a list");
        }
        // The second list began with what shaders write; a new segment does not.
        assert_eq!(t.counts.entered, 1);
        t.segment();
        t.enter(false);
        assert!(t.pending.changes.is_empty() && !t.waits.none());
        // Without a list only the wish is noted.
        t.state(&colour, level(3), true, false);
        assert!(t.pending.changes.is_empty());
        t.enter(false);
        assert_eq!(t.pending.changes.len(), 1);
        let said = gpu.complaints();
        assert!(said.is_empty(), "{}", said.join(" | "));
    }

    /// What stands in front of one command, given to a card that keeps count: every barrier must begin with the layout the part has, and no part may be in
    /// two barriers of one call.
    fn given(t: &mut Tracker, has: &mut Map<u32, Vec<Layout>>, tex: &[Arc<Tex>]) -> usize {
        let p = &t.pending;
        let mut starts = p.before.clone();
        starts.push(p.batch);
        starts.push(p.changes.len());
        for call in starts.windows(2) {
            let mut seen = Vec::new();
            for c in &p.changes[call[0]..call[1]] {
                let of = tex.iter().find(|t| t.id == c.id).expect("one of ours");
                let has = has.get_mut(&c.id).expect("one of ours");
                for i in c.range.unwrap_or(Range::whole(of)).each(c.of[0], c.of[1]) {
                    assert_eq!(has[i], c.from, "part {i} of {}", c.id);
                    assert!(!seen.contains(&(c.id, i)), "part {i} of {} twice in one call", c.id);
                    seen.push((c.id, i));
                    has[i] = c.to;
                }
            }
        }
        let calls = starts.len() - 1;
        t.pending.clear();
        calls
    }

    /// Long sequences of what the engine says and binds and what copies visit, told to two trackers: one settles, the other gives every step. Both end each
    /// part where the other does and in the layout the tracker thinks it has; the first takes one call, and it waits for everything wherever the
    /// other does.
    #[test]
    fn what_is_settled_ends_where_every_step_ends() {
        let Some(gpu) = Gpu::get() else { return };
        let textures = Textures::new(&gpu.device).expect("textures");
        let tex = [texture(&textures, 4, 3, 28, TARGET | UNORDERED), texture(&textures, 1, 1, 28, TARGET | UNORDERED), texture(&textures, 3, 2, 45, DEPTH)];
        let mut n = 0x9e37_79b9_7f4a_7c15_u64;
        let mut any = |of: u32| {
            n ^= n << 13;
            n ^= n >> 7;
            n ^= n << 17;
            (n >> 33) as u32 % of
        };
        let (mut t, mut has) = ([Tracker::default(), Tracker::default()], [Map::default(), Map::default()]);
        for has in &mut has {
            tex.iter().for_each(|t| drop(has.insert(t.id, vec![Layout::Home; shape(t).iter().product::<u32>() as usize])));
        }
        let (mut fewer, mut open) = (0, false);
        for _ in 0..4000 {
            if !open {
                t.iter_mut().for_each(|t| t.enter(true));
                open = true;
            }
            for _ in 0..any(12) {
                let which = any(3) as usize;
                let of = &tex[which];
                let [m, s, p] = shape(of);
                let run = |of: u32, any: &mut dyn FnMut(u32) -> u32| {
                    let first = any(of);
                    [first, 1 + any(of - first)]
                };
                let range = Range { mips: run(m, &mut any), slices: run(s, &mut any), planes: run(p, &mut any) };
                match any(4) {
                    0 | 1 => {
                        let written = any(2) == 0;
                        t.iter_mut().for_each(|t| t.state(of, range, written, true));
                    }
                    2 => {
                        let layout = if which == 2 { [Layout::Depth, Layout::DepthRead][any(2) as usize] } else { Layout::Target };
                        let one = Bound { tex: of.clone(), range: Range { mips: [range.mips[0], 1], ..range }, layout };
                        t.iter_mut().for_each(|t| t.bind(std::slice::from_ref(&one)));
                    }
                    _ => t.iter_mut().for_each(|t| t.visit(of, range)),
                }
            }
            if any(8) == 0 {
                t.iter_mut().for_each(|t| drop(t.leave()));
                open = false;
            }
            let [settled, each] = &mut t;
            settled.settle();
            assert!(each.waits.none() || !settled.waits.none(), "a wait is lost");
            let calls = [given(settled, &mut has[0], &tex), given(each, &mut has[1], &tex)];
            assert_eq!(calls[0], 1);
            fewer += calls[1] - calls[0];
            for (t, has) in t.iter_mut().zip(&has) {
                t.waits.clear();
                for of in &tex {
                    let now = &has[&of.id];
                    assert!((0..now.len()).all(|i| t.layout(of, i) == now[i]) && (open || now.iter().all(|l| *l == Layout::Home)));
                }
            }
            assert_eq!(has[0], has[1]);
        }
        assert!(fewer > 500, "only {fewer} calls fewer: the sequences are too tame");
    }

    /// The card takes every wait that can come of what the engine may say, alone and several at once: a list with one it does not take does not close.
    #[test]
    fn the_card_takes_every_wait_there_can_be() {
        let Some(gpu) = Gpu::get() else { return };
        let bits = [0x1u32, 0x4, 0x8, 0x10, 0x20, 0x40, 0x80, 0x200, 0x400, 0x800, 0x1000, 0x90, 0x880, 0x18];
        let accesses = [0u32, 0x1, 0x2, 0x4, 0x8, 0x10, 0x20, 0x40, 0x80, 0x200, 0x400, 0x800, 0x1000, 0x2000, 0x1_0000, 0x8000_0000, 0x90, 0xc00, 0x60];
        let mut all: Vec<Wait> = Vec::new();
        for s in bits.iter().flat_map(|&a| bits.map(|b| [a, b])) {
            for a in accesses.iter().flat_map(|&a| accesses.map(|b| [a, b])) {
                all.extend(Wait::said(s, a).filter(|w| !all.contains(w)).as_slice());
            }
        }
        assert!(all.len() > 500, "{}", all.len());
        let work = crate::render::testgpu::committed(&gpu.device, D3D12_HEAP_TYPE_DEFAULT, 256, D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS);
        let (mut globals, mut waits) = (Vec::new(), Waits::default());
        for each in [1, 3, 7] {
            gpu.run(|l| {
                for some in all.chunks(each) {
                    some.iter().for_each(|w| waits.add(*w));
                    assert!(put(l, &waits, &mut globals, &[]));
                    waits.clear();
                    // (Something for them to stand between.)
                    // SAFETY: a buffer of ours that outlives the run.
                    unsafe { l.WriteBufferImmediate(1, &D3D12_WRITEBUFFERIMMEDIATE_PARAMETER { Dest: work.GetGPUVirtualAddress(), Value: 1 }, None) };
                }
            });
        }
        let said = gpu.complaints();
        assert!(said.is_empty(), "{}", said.join(" | "));
    }

    /// On a card with little memory a depth texture gets its twins as shaders are first to write it, which can be behind a change that still waits.
    #[test]
    fn a_change_that_waits_learns_of_twins_made_meanwhile() {
        let change = |twins, from, to| Change { id: 1, resource: 0x10, twins, of: [1, 1], from, to, range: None, anew: false };
        for (first, then) in [(Layout::Home, Layout::Written), (Layout::Depth, Layout::Written)] {
            let mut waits = Pending::default();
            assert!(!waits.push(change([0; 2], Layout::Target, first)));
            assert!(!waits.push(change([0x20, 0x30], first, then)));
            let [c] = waits.changes[..] else { panic!("one change") };
            assert_eq!((c.from, c.to, c.twins), (Layout::Target, Layout::Written, [0x20, 0x30]));
            assert!(c.hands_over() && c.copies(), "what was drawn comes along");
            // And back, before a command: nothing is left to do.
            assert!(waits.push(change([0x20, 0x30], Layout::Written, Layout::Target)) && waits.changes.is_empty());
        }
    }

    /// "Not needed any more" holds for the part it is said of, and only until something else is said.
    #[test]
    fn what_is_written_anew_is_the_part_that_is_said_and_no_more() {
        let Some(gpu) = Gpu::get() else { return };
        let textures = Textures::new(&gpu.device).expect("textures");
        let tex = texture(&textures, 1, 3, 53, DEPTH | UNORDERED);
        let slices = |first, count| Range { mips: [0, 1], slices: [first, count], planes: [0, 1] };
        let mut t = Tracker::default();
        let copied = |t: &Tracker| t.pending.changes.iter().map(Change::copies).collect::<Vec<_>>();
        t.enter(true);
        t.state(&tex, slices(0, 1), true, true);
        t.state(&tex, slices(1, 2), true, true);
        t.anew(&tex, slices(1, 2));
        assert_eq!(copied(&t), [true, false]);
        // A part of one that is on its way whole: that one is copied.
        t = Tracker::default();
        t.enter(true);
        t.state(&tex, slices(0, 3), true, true);
        t.anew(&tex, slices(0, 2));
        assert_eq!(copied(&t), [true]);
        t.anew(&tex, slices(0, 3));
        assert_eq!(copied(&t), [false]);
        // It is a target meanwhile: what is drawn there comes along.
        t.bind(&[Bound { tex: tex.clone(), range: slices(0, 3), layout: Layout::Depth }]);
        assert_eq!(t.pending.changes.iter().map(|c| (c.to, c.anew)).collect::<Vec<_>>(), [(Layout::Depth, false)]);
        // On the way back everything is copied.
        t = Tracker::default();
        let other = texture(&textures, 1, 1, 28, UNORDERED);
        t.enter(true);
        t.state(&other, Range::whole(&other), true, true);
        t.anew(&other, Range::whole(&other));
        assert!(t.pending.changes.iter().all(|c| !c.anew), "a texture without twins has nothing to copy");
    }

    #[test]
    fn neighbours_that_change_alike_are_one_part() {
        use Layout::{Home as H, Target as T, Written as W};
        let of = |shape: [u32; 2], was: &[Layout], then: &[Layout]| {
            let mut all = Vec::new();
            parts(shape, was, then, |from, to, range| all.push((from, to, range.map(|r| (r.mips, r.slices, r.planes)))));
            all
        };
        assert_eq!(of([2, 2], &[H; 4], &[H; 4]), []);
        assert_eq!(of([2, 2], &[H; 4], &[W; 4]), [(H, W, None)]);
        // Levels 1 and 2 of both slices.
        assert_eq!(of([4, 2], &[H; 8], &[H, W, W, H, H, W, W, H]), [(H, W, Some(([1, 2], [0, 2], [0, 1])))]);
        // From different layouts, and one slice alone.
        assert_eq!(of([2, 2], &[H, T, H, H], &[W, W, H, W]), [
            (H, W, Some(([0, 1], [0, 1], [0, 1]))),
            (T, W, Some(([1, 1], [0, 1], [0, 1]))),
            (H, W, Some(([1, 1], [1, 1], [0, 1])))
        ]);
        // One plane of two.
        assert_eq!(of([1, 2], &[H; 4], &[H, H, W, W]), [(H, W, Some(([0, 1], [0, 2], [1, 1])))]);
    }

    /// The card has no depth texture that shaders write: the texels go to another one, and come back when something else is next.
    #[test]
    fn what_shaders_write_of_a_depth_texture_goes_there_and_comes_back() {
        const ROW: u64 = 256;
        const SLICE: u64 = 64 * ROW;
        let Some(gpu) = Gpu::get() else { return };
        let device = &gpu.device;
        let textures = Textures::new(device).expect("textures");
        let tex = texture(&textures, 1, 3, 53, DEPTH | UNORDERED);
        let twin = tex.twins()[0].cloned().expect("one for shaders to write");
        let bytes = crate::render::testgpu::committed(device, D3D12_HEAP_TYPE_DEFAULT, 6 * SLICE, D3D12_RESOURCE_FLAG_NONE);
        let texels: Vec<u8> = (0..3 * SLICE / 2).flat_map(|i| ((i * 37 + 11) as u16).to_le_bytes()).collect();
        gpu.write_buffer(&bytes, 0, &texels);
        let slice = |s| Range { mips: [0, 1], slices: [s, 1], planes: [0, 1] };
        let lent = |r: &ID3D12Resource| std::mem::ManuallyDrop::new(Some(r.clone()));
        let texel_side = |s: u32| D3D12_TEXTURE_COPY_LOCATION {
            pResource: lent(&tex.resource),
            Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: s },
        };
        let byte_side = |at: u64| D3D12_TEXTURE_COPY_LOCATION {
            pResource: lent(&bytes),
            Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                PlacedFootprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
                    Offset: at,
                    Footprint: D3D12_SUBRESOURCE_FOOTPRINT { Format: windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT(53), Width: 64, Height: 64, Depth: 1, RowPitch: ROW as u32 },
                },
            },
        };
        // Views of what shaders write, one for each slice: where the processor finds them, and where the card does.
        // SAFETY: heaps of our own, views of a live texture.
        let (seen, plain, step) = unsafe {
            let heap = |flags| -> ID3D12DescriptorHeap {
                let desc = D3D12_DESCRIPTOR_HEAP_DESC { Type: D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV, NumDescriptors: 3, Flags: flags, NodeMask: 0 };
                device.CreateDescriptorHeap(&desc).expect("a heap")
            };
            let (seen, plain) = (heap(D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE), heap(D3D12_DESCRIPTOR_HEAP_FLAG_NONE));
            let step = device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
            for s in 0..3 {
                let asked = [57, 5, 0, s, 1, 0, 0, 0, 0, 0];
                let (w, _) = tex.view(Some(&asked), true).expect("a view for shaders to write");
                let w = crate::render::textures::as_desc::<D3D12_UNORDERED_ACCESS_VIEW_DESC, 10>(&w);
                for h in [&seen, &plain] {
                    let at = D3D12_CPU_DESCRIPTOR_HANDLE { ptr: h.GetCPUDescriptorHandleForHeapStart().ptr + (s * step) as usize };
                    device.CreateUnorderedAccessView(tex.viewed(true, 0), None, Some(&w), at);
                }
            }
            (seen, plain, step)
        };
        let write = |l: &ID3D12GraphicsCommandList7, s: u32, value: u32| {
            // SAFETY: the views just made; the heap stays until the work is done.
            unsafe {
                l.SetDescriptorHeaps(&[Some(seen.clone())]);
                let card = D3D12_GPU_DESCRIPTOR_HANDLE { ptr: seen.GetGPUDescriptorHandleForHeapStart().ptr + u64::from(s * step) };
                let here = D3D12_CPU_DESCRIPTOR_HANDLE { ptr: plain.GetCPUDescriptorHandleForHeapStart().ptr + (s * step) as usize };
                l.ClearUnorderedAccessViewUint(card, here, &twin, &[value; 4], &[]);
            }
        };
        let mut t = Tracker::default();
        t.enter(false);
        gpu.run(|l| {
            t.emit(l);
            // SAFETY: whole slices, both sides at home.
            (0..3).for_each(|s| unsafe { l.CopyTextureRegion(&texel_side(s), 0, 0, 0, &byte_side(u64::from(s) * SLICE), None) });
            t.memory();
            // Slice 1: from home and home again.
            t.state(&tex, slice(1), true, true);
            t.emit(l);
            assert_eq!((t.counts.handed, t.layout(&tex, 1), t.layout(&tex, 0)), (1, Layout::Written, Layout::Home));
            write(l, 1, 0x1234);
            // Said twice before a command, there and back: nothing to do.
            t.state(&tex, slice(1), false, true);
            t.state(&tex, slice(1), true, true);
            t.memory();
            t.emit(l);
            assert_eq!(t.counts.handed, 1);
            t.state(&tex, slice(1), false, true);
            // Slice 2: a target, then written, then a target again, and home with the list's end.
            let target = [Bound { tex: tex.clone(), range: slice(2), layout: Layout::Depth }];
            t.bind(&target);
            t.emit(l);
            t.unbind();
            t.state(&tex, slice(2), true, true);
            t.emit(l);
            write(l, 2, 0x4321);
            t.state(&tex, slice(2), false, false);
            t.bind(&target);
            t.emit(l);
            assert_eq!((t.counts.handed, t.layout(&tex, 2)), (4, Layout::Depth));
            t.leave();
            t.emit(l);
        });
        let read_back = || {
            gpu.run(|l| {
                // SAFETY: as above.
                (0..3).for_each(|s| unsafe { l.CopyTextureRegion(&byte_side((3 + u64::from(s)) * SLICE), 0, 0, 0, &texel_side(s), None) });
            });
            let all = gpu.read_buffer(&bytes, 3 * SLICE, 3 * SLICE);
            // (Of each row what the texture has: 128 bytes.)
            move |s: u64, y: u64| all[(s * SLICE + y * ROW) as usize..][..128].to_vec()
        };
        let of = |value: u16| value.to_le_bytes().repeat(64);
        let row = read_back();
        for y in [0, 63] {
            assert_eq!(row(0, y), texels[(y * ROW) as usize..][..128], "nobody wrote the first slice");
            assert_eq!((row(1, y), row(2, y)), (of(0x1234), of(0x4321)));
        }
        // On a compute queue too.
        // SAFETY: objects of our own; the wait returns when the queue is done.
        unsafe {
            let queue: ID3D12CommandQueue =
                device.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC { Type: D3D12_COMMAND_LIST_TYPE_COMPUTE, ..Default::default() }).expect("a queue");
            let allocator: ID3D12CommandAllocator = device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_COMPUTE).expect("an allocator");
            let l: ID3D12GraphicsCommandList7 = device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_COMPUTE, &allocator, None).expect("a list");
            t.segment();
            t.compute = true;
            t.enter(false);
            t.state(&tex, slice(0), true, true);
            // (All of it is written, and the engine says so: nothing is copied there. Of the slice that is read below nothing is said.)
            let handed = t.counts.handed;
            t.anew(&tex, slice(0));
            t.emit(&l);
            assert_eq!((t.counts.handed, t.counts.anew), (handed, 1));
            write(&l, 0, 0x777);
            t.leave();
            t.emit(&l);
            l.Close().expect("closed");
            queue.ExecuteCommandLists(&[Some(windows::core::Interface::cast(&l).expect("a list"))]);
            let fence: ID3D12Fence = device.CreateFence(0, D3D12_FENCE_FLAG_NONE).expect("a fence");
            queue.Signal(&fence, 1).expect("a signal");
            fence.SetEventOnCompletion(1, Default::default()).expect("done");
        }
        let row = read_back();
        assert_eq!((row(0, 0), row(0, 63), row(1, 5), row(2, 5)), (of(0x777), of(0x777), of(0x1234), of(0x4321)));
        let said = gpu.complaints();
        assert!(said.is_empty(), "{}", said.join(" | "));
    }
    /// Depth with a stencil: compute programs write each half on its own, and the other one keeps what it has.
    #[test]
    fn both_halves_of_depth_with_a_stencil_go_there_and_come_back() {
        const ROW: u64 = 256;
        const PART: u64 = 64 * ROW;
        let Some(gpu) = Gpu::get() else { return };
        let device = &gpu.device;
        let textures = Textures::new(device).expect("textures");
        // Two slices; the parts in the buffer as the texture numbers them: depth, depth, stencil, stencil.
        let tex = texture(&textures, 1, 2, 118, DEPTH | UNORDERED);
        let bytes = crate::render::testgpu::committed(device, D3D12_HEAP_TYPE_DEFAULT, 8 * PART, D3D12_RESOURCE_FLAG_NONE);
        let mut first = vec![0u8; 4 * PART as usize];
        for i in 0..2 * PART as usize / 4 {
            first[4 * i..][..4].copy_from_slice(&((i % 9973) as f32 / 9973.0).to_le_bytes());
        }
        for (i, b) in first[2 * PART as usize..].iter_mut().enumerate() {
            *b = if i % 256 < 64 { (i * 7 / 3) as u8 } else { 0 };
        }
        gpu.write_buffer(&bytes, 0, &first);
        let lent = |r: &ID3D12Resource| std::mem::ManuallyDrop::new(Some(r.clone()));
        let texels = |part: u32| D3D12_TEXTURE_COPY_LOCATION {
            pResource: lent(&tex.resource),
            Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: part },
        };
        let place = |at: u64, part: u32| D3D12_TEXTURE_COPY_LOCATION {
            pResource: lent(&bytes),
            Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                PlacedFootprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
                    Offset: at + u64::from(part) * PART,
                    Footprint: D3D12_SUBRESOURCE_FOOTPRINT {
                        Format: windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT(if part < 2 { 39 } else { 60 }),
                        Width: 64,
                        Height: 64,
                        Depth: 1,
                        RowPitch: ROW as u32,
                    },
                },
            },
        };
        // The views compute programs write through: 16-bit numbers and bytes, as the engine asks for them.
        // SAFETY: heaps of our own, views of a live texture.
        let (seen, plain, step) = unsafe {
            let heap = |flags| -> ID3D12DescriptorHeap {
                let desc = D3D12_DESCRIPTOR_HEAP_DESC { Type: D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV, NumDescriptors: 4, Flags: flags, NodeMask: 0 };
                device.CreateDescriptorHeap(&desc).expect("a heap")
            };
            let (seen, plain) = (heap(D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE), heap(D3D12_DESCRIPTOR_HEAP_FLAG_NONE));
            let step = device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
            for part in 0..4 {
                let (slice, plane) = (part % 2, part / 2);
                let (w, of) = tex.view(Some(&[[56, 62][plane as usize], 5, 0, slice, 1, plane, 0, 0, 0, 0]), true).expect("a view");
                assert_eq!(of.plane, plane);
                let w = crate::render::textures::as_desc::<D3D12_UNORDERED_ACCESS_VIEW_DESC, 10>(&w);
                for h in [&seen, &plain] {
                    let at = D3D12_CPU_DESCRIPTOR_HANDLE { ptr: h.GetCPUDescriptorHandleForHeapStart().ptr + (part * step) as usize };
                    device.CreateUnorderedAccessView(tex.viewed(true, plane), None, Some(&w), at);
                }
            }
            (seen, plain, step)
        };
        // A kind of light, as the engine writes it down and compares it, and bits beside it.
        let kind = |k: u32| k as f32 * 1.525_902_2e-5;
        let write = |l: &ID3D12GraphicsCommandList7, part: u32, value: u32| {
            // SAFETY: the views just made; the heap stays until the work is done.
            unsafe {
                l.SetDescriptorHeaps(&[Some(seen.clone())]);
                let card = D3D12_GPU_DESCRIPTOR_HANDLE { ptr: seen.GetGPUDescriptorHandleForHeapStart().ptr + u64::from(part * step) };
                let here = D3D12_CPU_DESCRIPTOR_HANDLE { ptr: plain.GetCPUDescriptorHandleForHeapStart().ptr + (part * step) as usize };
                if part < 2 {
                    l.ClearUnorderedAccessViewFloat(card, here, tex.viewed(true, 0), &[kind(value); 4], &[]);
                } else {
                    l.ClearUnorderedAccessViewUint(card, here, tex.viewed(true, 1), &[value; 4], &[]);
                }
            }
        };
        let read_back = || {
            gpu.run(|l| {
                // SAFETY: whole parts, both sides at home.
                (0..4).for_each(|p| unsafe { l.CopyTextureRegion(&place(4 * PART, p), 0, 0, 0, &texels(p), None) });
            });
            let all = gpu.read_buffer(&bytes, 4 * PART, 4 * PART);
            // (Of each row what the part has.)
            move |part: usize, y: usize| all[part * PART as usize + y * ROW as usize..][..if part < 2 { 256 } else { 64 }].to_vec()
        };
        let before = |part: usize, y: usize| first[part * PART as usize + y * ROW as usize..][..if part < 2 { 256 } else { 64 }].to_vec();
        let depth = |k: u32| kind(k).to_le_bytes().repeat(64);
        let mut t = Tracker::default();
        t.enter(false);
        gpu.run(|l| {
            t.emit(l);
            // SAFETY: whole parts, both sides at home.
            (0..4).for_each(|p| unsafe { l.CopyTextureRegion(&texels(p), 0, 0, 0, &place(0, p), None) });
            t.memory();
            // The stencil of the second slice alone, then both halves of the first.
            t.state(&tex, Range { mips: [0, 1], slices: [1, 1], planes: [1, 1] }, true, true);
            t.emit(l);
            assert_eq!((t.counts.handed, t.layout(&tex, 3), t.layout(&tex, 1)), (1, Layout::Written, Layout::Home));
            write(l, 3, 0x85);
            t.state(&tex, Range { mips: [0, 1], slices: [0, 1], planes: [0, 2] }, true, true);
            t.emit(l);
            write(l, 0, 3);
            write(l, 2, 7);
            t.leave();
            t.emit(l);
        });
        let row = read_back();
        for y in [0, 31, 63] {
            assert_eq!((row(0, y), row(2, y)), (depth(3), vec![7; 64]), "row {y}: both halves written");
            assert_eq!((row(1, y), row(3, y)), (before(1, y), vec![0x85; 64]), "row {y}: the stencil alone");
        }
        // All of it at once, of which one part is written, on its way to be a target that is only compared.
        t.segment();
        t.enter(false);
        gpu.run(|l| {
            t.state(&tex, Range::whole(&tex), true, true);
            t.emit(l);
            write(l, 1, 254);
            t.state(&tex, Range::whole(&tex), false, false);
            t.bind(&[Bound { tex: tex.clone(), range: Range::whole(&tex), layout: Layout::DepthRead }]);
            t.emit(l);
            assert_eq!(t.layout(&tex, 1), Layout::DepthRead);
            t.leave();
            t.emit(l);
        });
        let row = read_back();
        for y in [0, 63] {
            assert_eq!((row(0, y), row(1, y), row(2, y), row(3, y)), (depth(3), depth(254), vec![7; 64], vec![0x85; 64]), "row {y}");
        }
        let said = gpu.complaints();
        assert!(said.is_empty(), "{}", said.join(" | "));
    }
}
