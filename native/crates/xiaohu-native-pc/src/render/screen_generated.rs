//! The window with generated pictures between the engine's ([`generate`]). A part of [`super`]: it shares the window's lock.
//!
//! The pictures are made of the engine's without the interface, which is copied beside it (the engine draws into its own again before the last of
//! a frame's pictures is shown) and laid over each. A thread of ours shows them, the engine's own last, at even steps from when the card has made them.
//! Each is drawn into the window's buffer as soon as the one before is shown, and only handed over when its time comes: the card does not leave a long
//! piece of work for a picture, and one that is drawn when it is to be seen comes late by what is left of that.
//! A frame that has nothing to be made of (a menu, a film, a load), or nothing before it, is shown as if there were none of this.
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Condvar, MutexGuard, Weak};
use std::time::Duration;

use super::super::dlssg::{self, For};
use super::super::even::Even;
use super::super::fg_times;
use super::super::fsr::generated as fsrg;
use super::super::generate::{self, Generator, Lie, Next, One, View};
use super::super::mvfg;
use super::super::world_icons::{self, Icons, Look};
use super::super::warp;
use super::*;
use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_HIGHEST};

/// Failures one after the other until it is left alone.
const ENOUGH: u32 = 8;
/// Windows wakes a thread somewhat late: the end of a wait is not slept.
const AWAKE: Duration = Duration::from_micros(1200);

/// Ours for a frame, at home between lists.
struct Pictures {
    real: ID3D12Resource,
    generated: Vec<ID3D12Resource>,
    over: Option<ID3D12Resource>,
    /// What moved in `over` since the frame before, once somebody looked ([`world_icons`]).
    moves: OnceLock<ID3D12Resource>,
    /// The signal of the window's queue behind the last list that reads them (nought: none).
    until: AtomicU64,
    of: ([u32; 2], DXGI_FORMAT, u32, Option<([u32; 2], DXGI_FORMAT)>),
}

/// What a generator is made for: who it is, and marks of FSR's own and of ours.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Made {
    by: Generator,
    of: For,
    marks: u32,
}

enum Library {
    Dlss(dlssg::Feature),
    Fsr(fsrg::Generation),
    Mvfg(mvfg::Context),
}

/// A generator. It goes when the last list that used it has run: each keeps it until then.
struct Feature {
    library: Library,
    of: Made,
}

impl Feature {
    /// `list` is open.
    fn new(device: &ID3D12Device, list: &ID3D12GraphicsCommandList7, of: Made) -> Result<Feature, String> {
        let library = match of.by {
            Generator::Dlss => Library::Dlss(dlssg::Feature::new(list, of.of)?),
            Generator::Fsr => Library::Fsr(fsrg::Generation::new(device, of.of, of.marks)?),
            Generator::Mvfg => Library::Mvfg(mvfg::Context::new(device, of.of, of.marks)?),
            Generator::Xess => return Err("XeSS makes them at the present".into()),
        };
        Ok(Feature { library, of })
    }
}

/// A queue for programs, on which the pictures are made while the engine's draws its next frame ([`generate::beside`]).
struct Beside {
    queue: ID3D12CommandQueue,
    air: Air,
}

impl Beside {
    fn new(device: &ID3D12Device) -> Result<Beside, String> {
        // (It goes before the engine's next frame where both want the card: else a full card came to the pictures only when that frame was over.)
        let desc = D3D12_COMMAND_QUEUE_DESC { Type: D3D12_COMMAND_LIST_TYPE_COMPUTE, Priority: D3D12_COMMAND_QUEUE_PRIORITY_HIGH.0, ..Default::default() };
        // SAFETY: a plain creation.
        let queue = unsafe { device.CreateCommandQueue(&desc) }.map_err(err("a queue for generated pictures"))?;
        Ok(Beside { queue, air: Air::of(device, D3D12_COMMAND_LIST_TYPE_COMPUTE)? })
    }
}

/// What it takes to show a frame's pictures.
struct Frame {
    pictures: Arc<Pictures>,
    /// The signal behind the list that makes them ([`Generated::beside`], where there is one, else [`State::air`]).
    made: u64,
    canvas: Canvas,
    bright: bool,
    over_bright: bool,
    /// [`Pictures::moves`] is of this frame, which has so many generated ones.
    moved: Option<u32>,
    panes: Vec<Arc<Pane>>,
}

#[derive(Default)]
pub(super) struct Generated {
    each: u32,
    by: Option<Generator>,
    told: Option<(u32, Generator, Result<u32, String>)>,
    /// Those of the frames that wait, and those free for the next.
    pictures: Vec<Arc<Pictures>>,
    feature: Option<Arc<Feature>>,
    refused: Option<Made>,
    failures: u32,
    /// When the engine showed the frame before.
    shown: Option<Instant>,
    /// The camera of the frame before, if pictures can be made between it and the next.
    earlier: Option<View>,
    icons: Icons,
    pace: generate::Pace<Arc<Frame>>,
    /// What the window's next buffer has already, and the signal behind the list that draws it.
    drawn: Option<(Arc<Frame>, One, u64)>,
    wake: Arc<Condvar>,
    paced: bool,
    made: u64,
    /// Where the pictures are made, if that is not the engine's queue. Once it is there every frame's signal is one of its, whoever makes the pictures: the
    /// two count apart. `alone`: it was asked for; `fails`: the library does not take its lists, so they are made on the engine's queue after all.
    beside: Option<Beside>,
    alone: bool,
    fails: bool,
    /// How long the card takes ([`fg_times`]): for the copies, for the pictures (and whether on a queue beside), for one picture's way into the window.
    copying: Option<fg_times::Part>,
    making: Option<(bool, fg_times::Part)>,
    showing: Option<fg_times::Part>,
    /// How long the engine's thread takes to hand a frame over.
    hands: fg_times::Hands,
    /// Whose thread shows them has this while it is at a present without the screen's lock ([`puts`]). It is only taken by who has that lock, which nobody
    /// takes who has this.
    door: Arc<Mutex<()>>,
    /// The times of what is shown; none inside: they are not to be had.
    even: Option<Option<Even>>,
    /// The picture as neural rendering made it, of a frame that came to nothing here afterwards: it is shown as it is, and that works on it once.
    pub(super) worked: Option<(ID3D12Resource, DXGI_FORMAT)>,
}

impl Generated {
    pub(super) fn on(&self) -> bool {
        self.each > 0
    }

    /// The window's buffers and their queue are other ones from here on. (The card is through with all of the one before.)
    pub(super) fn anew(&mut self) {
        (self.even, self.drawn, self.showing) = (None, None, None);
        self.pictures.iter().for_each(|p| p.until.store(0, Relaxed));
    }

    /// Until the card is through with what is made beside the engine's queue.
    pub(super) fn settle(&mut self) -> Result<(), String> {
        self.beside.as_mut().map_or(Ok(()), |b| b.air.settle(&b.queue))
    }

    /// Until no present is under way: the window's buffers may change, or show something else. (Whoever calls has the screen's lock, so none begins.)
    pub(super) fn nobody_presents(&self) {
        drop(lock(&self.door));
    }

    /// The engine's thread handed a frame over: it stood so long at the screen's lock, and took so long in all.
    pub(super) fn handed(&mut self, stood: Duration, all: Duration) {
        if self.each > 0 && fg_times::wanted() && let Some(line) = self.hands.one(stood, all) {
            tracing::info!("{line}");
        }
    }

    /// Whether `by` makes its pictures beside the engine's queue. (AMD's library is given a list for graphics, as its swap chain would.)
    fn goes_beside(&mut self, device: &ID3D12Device, by: Generator) -> bool {
        if !generate::beside() {
            return false;
        }
        if !std::mem::replace(&mut self.alone, true) {
            match Beside::new(device) {
                Ok(beside) => {
                    tracing::info!("frame generation: the pictures are made on a queue of their own (XIAOHU_NATIVE_FG_COMPUTE)");
                    self.beside = Some(beside);
                }
                Err(why) => tracing::warn!("frame generation: the pictures are made on the engine's queue: {why}"),
            }
        }
        self.beside.is_some() && !self.fails && matches!(by, Generator::Dlss | Generator::Mvfg)
    }

    #[cfg(test)]
    pub(super) fn gaps(&self) -> Vec<f64> {
        self.even.iter().flatten().flat_map(|even| even.gaps().to_vec()).collect()
    }

    #[cfg(test)]
    pub(super) fn late(&self) -> usize {
        self.even.iter().flatten().map(Even::late).sum()
    }

    #[cfg(test)]
    pub(super) fn made(&self) -> u64 {
        self.made
    }
}

/// Before new pictures are made the engine's queue waits for the window's, which may still show the ones before. For all it was given, or only for the last
/// list that reads the pictures that are written now: those of the frames that wait are others. (`XIAOHU_NATIVE_FG_OWN_WAITS=1`; off until a run has shown
/// what comes of it.)
fn waits_for_its_own() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| xiaohu_native_core::switch::on("XIAOHU_NATIVE_FG_OWN_WAITS"))
}

/// The signal that is waited for: `all`, the window's queue was given so many; `until`, those pictures are read up to that one; `done`, it has come so far.
/// Nought: nothing is waited for. (Never one that is still to come: that list might wait for the engine's queue itself.)
fn awaited(own: bool, until: u64, all: u64, done: u64) -> u64 {
    if !own {
        return all;
    }
    Some(until.min(all)).filter(|&n| n > done).unwrap_or(0)
}

/// What the engine shows, for [`State::generates`].
pub(super) struct Engines<'a> {
    pub(super) picture: &'a Arc<Tex>,
    pub(super) bright: bool,
    pub(super) over: Option<&'a (Arc<Tex>, DXGI_FORMAT, bool)>,
    pub(super) size: [u32; 2],
    /// Where it lies in the window.
    pub(super) canvas: Canvas,
    pub(super) format: DXGI_FORMAT,
    pub(super) panes: &'a [Arc<Pane>],
}

/// Whether the thread that shows them sleeps nearly to the end of a wait and is woken by the card, where it else yields for [`AWAKE`] before each picture, at
/// a priority above the engine's threads, and asks the card again and again. (`XIAOHU_NATIVE_FG_SLEEPS=1`; off until a run has shown what comes of it.)
fn sleeps_longer() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| xiaohu_native_core::switch::on("XIAOHU_NATIVE_FG_SLEEPS"))
}

/// Whether a generated picture goes to the window without the screen's lock: the engine's thread, which gives the card its work, else stands at that for as
/// long as Windows takes to the present. (`XIAOHU_NATIVE_FG_PRESENT_APART=1`; off until a run has shown what comes of it.)
fn presents_apart() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| xiaohu_native_core::switch::on("XIAOHU_NATIVE_FG_PRESENT_APART"))
}

/// As [`State::put`], but the screen's lock, which comes as `s` and goes back, is free during the present. What changes the window's buffers or shows
/// something else waits for its end ([`Generated::nobody_presents`]).
fn puts<'a>(screen: &'a Mutex<State>, mut s: MutexGuard<'a, State>, frame: &Arc<Frame>, one: One) -> (MutexGuard<'a, State>, Result<(), String>) {
    let until = match s.lies_ready(frame, one) {
        Ok(until) => until,
        Err(why) => return (s, Err(why)),
    };
    let Some((swap, (interval, how))) = s.chain.as_ref().map(|c| (c.swap.clone(), c.how(true))) else { return (s, Err("there is no window".into())) };
    let door = s.generated.door.clone();
    let shut = lock(&door);
    drop(s);
    // SAFETY: the window's own buffers. Nothing draws into the one that is shown but what was sent, and nobody changes them before the door is open.
    let answer = unsafe { swap.Present(interval, how) };
    // (Before the door opens: buffers that somebody still has do not go.)
    drop(swap);
    drop(shut);
    let mut s = lock(screen);
    let done = s.chain.as_ref().map_or(Ok(()), |c| c.answers(answer, interval, how));
    if done.is_ok() {
        s.went(until, one);
    }
    (s, done)
}

/// Shows what waits, each at its time, for as long as there is a screen.
fn paces(screen: Weak<Mutex<State>>, wake: Arc<Condvar>) {
    /// How often the card is asked how far it is.
    const ASKS: Duration = Duration::from_micros(500);
    /// What is not slept of a wait even so: a fine timer wakes about that late.
    const LAST: Duration = Duration::from_micros(300);
    // SAFETY: a plain creation; it stays as long as the program.
    let event = if sleeps_longer() { unsafe { CreateEventW(None, false, false, None) }.ok() } else { None };
    while let Some(screen) = screen.upgrade() {
        let mut s = lock(&screen);
        let done = s.generated.beside.as_ref().map_or(&s.air, |b| &b.air).done();
        let now = Instant::now();
        let next = s.generated.pace.next(done, now);
        if !matches!(next, Next::Show(..)) && s.draws_ahead() {
            continue;
        }
        let sleeps = match next {
            Next::Nothing => Duration::from_millis(500),
            Next::Card => {
                let Some((event, n)) = event.zip(s.generated.pace.waits_for()) else {
                    drop(wake.wait_timeout(s, ASKS));
                    continue;
                };
                let fence = s.generated.beside.as_ref().map_or(&s.air, |b| &b.air).fence.clone();
                drop(s);
                // SAFETY: a live fence and an event of ours. (One that was meant for a wait before this only has it look once more.)
                unsafe {
                    if fence.SetEventOnCompletion(n, event).is_ok() {
                        let _ = WaitForSingleObject(event, 2);
                    } else {
                        std::thread::sleep(ASKS);
                    }
                }
                continue;
            }
            Next::At(at) => {
                let left = at.saturating_duration_since(now);
                if left <= AWAKE {
                    drop(s);
                    if let Some(sleeps) = left.checked_sub(LAST).filter(|_| event.is_some()) {
                        std::thread::sleep(sleeps);
                    }
                    while now.elapsed() < left {
                        std::thread::yield_now();
                    }
                    continue;
                }
                if s.generated.pace.makes() { ASKS.min(left - AWAKE) } else { left - AWAKE }
            }
            Next::Show(frame, one) => {
                let done = if presents_apart() {
                    let done;
                    (s, done) = puts(&screen, s, &frame, one);
                    done
                } else {
                    s.put(&frame, one)
                };
                if let Err(why) = done {
                    // (The engine's own thread hands its frames over to this one, and hears of no failure here.)
                    ends_if_gone(&s.device, &format!("a generated frame: {why}"));
                    note(&mut s.whys, format!("a generated frame: {why}"));
                }
                continue;
            }
        };
        drop(wake.wait_timeout(s, sleeps));
    }
}

/// Records a copy of the first picture of `from`, which is at home, into `to`.
///
/// # Safety
/// An open list; both live until it has run, and `to` is to be copied into.
unsafe fn copy(list: &ID3D12GraphicsCommandList7, from: &ID3D12Resource, to: &ID3D12Resource) {
    let whole = |r: &ID3D12Resource| D3D12_TEXTURE_COPY_LOCATION {
        // SAFETY: a borrowed pointer nobody releases.
        pResource: unsafe { std::mem::transmute_copy(r) },
        Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
        Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
    };
    // SAFETY: the caller's.
    unsafe { list.CopyTextureRegion(&whole(to), 0, 0, 0, &whole(from), None) };
}

impl State {
    /// How many are made to each frame from here on; what changes is said, and what is not needed any more goes.
    pub(super) fn each(&mut self) -> u32 {
        generate::sweep();
        let now = generate::stands();
        let (count, who) = (now.0, now.1);
        let each = now.2.clone().unwrap_or(0);
        let g = &mut self.generated;
        if g.told.as_ref() != Some(&now) {
            match &now.2 {
                Ok(0) if g.told.is_some() => tracing::info!("frame generation: off"),
                Ok(0) => {}
                Ok(n) => tracing::info!("frame generation: on, {}x by {who} ({}x was asked for)", n + 1, count + 1),
                Err(why) => tracing::warn!("frame generation: off, {}x was asked for: {why}", count + 1),
            }
            g.told = Some(now);
        }
        if g.by.replace(who) != Some(who) {
            // (Lists that still use the other's have it.)
            (g.feature, g.refused, g.earlier, g.failures) = (None, None, None, 0);
            generate::refused(false);
        }
        if each != g.each {
            g.each = each;
            g.earlier = None;
            if each == 0 {
                // (Lists that still use them have them.)
                (g.pictures, g.feature, g.refused) = (Vec::new(), None, None);
                generate::refused(false);
                generate::let_go();
            }
        }
        each
    }

    /// The thread that shows them, once there are any.
    pub(super) fn has_pacer(&mut self, of: &Arc<Mutex<State>>) {
        // (Intel's shows its own.)
        if self.generated.each == 0 || self.generated.paced || self.front.is_none() {
            return;
        }
        self.generated.paced = true;
        let (screen, wake) = (Arc::downgrade(of), self.generated.wake.clone());
        if let Err(e) = std::thread::Builder::new().name("pc-generated".into()).spawn(move || {
            // SAFETY: this thread's own priority.
            let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST) };
            paces(screen, wake);
        }) {
            generate::give_up(generate::stands().1, format!("no thread shows them: {e}"));
        }
    }

    /// Something is shown that is no turn's: the last frame that waits is shown now, and what was generated is left out.
    pub(super) fn catch_up(&mut self) -> Result<(), String> {
        self.generated.nobody_presents();
        let done = self.generated.pace.over().map_or(Ok(()), |frame| self.put(&frame, One::Real));
        // (What comes next goes into that buffer.)
        self.generated.drawn = None;
        done
    }

    /// Makes the pictures between the last frame and this one, and begins to show them. `false`: the frame is shown as it is. `plain`: it has to be.
    pub(super) fn generates(&mut self, of: &Engines, plain: bool) -> Result<bool, String> {
        let each = self.each();
        if each == 0 || self.front.is_none() {
            return Ok(false);
        }
        // (What was made beside this queue is over before anything here writes to a picture of ours again, or to the copies of the frame after the next.)
        if let Some(b) = self.generated.beside.as_ref().filter(|b| b.air.done() < b.air.n) {
            b.air.before(&self.queue, b.air.n)?;
        }
        // (Whatever ends this early leaves the next frame without one before it.)
        let earlier = self.generated.earlier.take();
        let now = Instant::now();
        // (How long the frame took, for AMD's.)
        let milliseconds = self.generated.shown.replace(now).map_or(0.0, |last| now.saturating_duration_since(last).as_secs_f32() * 1000.0);
        if earlier.is_none() && let Some(Some(even)) = &mut self.generated.even {
            even.anew();
        }
        let Some((inputs, view)) = generate::take().filter(|_| !plain).and_then(|i| i.view.map(|view| (i, view))) else { return Ok(false) };
        let by = self.generated.by.unwrap_or(Generator::Dlss);
        if by == Generator::Mvfg && !mvfg::ready(&self.device) {
            mvfg::waits();
            return Ok(false);
        }
        let bright = of.format == DXGI_FORMAT_R16G16B16A16_FLOAT || of.bright && self.chain.as_ref().is_some_and(|c| c.white > 0.0);
        let made_for = Made {
            by,
            of: For { size: of.size, format: of.format, render: inputs.said.render },
            marks: match by {
                Generator::Fsr => fsrg::marks(&inputs.said, of.format, bright),
                Generator::Mvfg => mvfg::marks(&inputs.said),
                _ => 0,
            },
        };
        if self.generated.refused == Some(made_for) {
            generate::refused(true);
            return Ok(false);
        }
        let pictures = match self.pictures(of, each) {
            Ok(pictures) => pictures,
            Err(why) => {
                generate::give_up(by, why);
                return Ok(false);
            }
        };
        let reset = inputs.said.reset || earlier.is_none();
        let bright_white = self.chain.as_ref().filter(|_| of.bright).map(|c| c.white);
        // (The library begins, and makes its first picture, on the engine's queue: that is how it has been run beside it before. NVIDIA's header asks for no more
        // than a queue that is not for copies alone.)
        let begun = self.generated.feature.as_ref().is_some_and(|f| f.of == made_for);
        let beside = self.generated.goes_beside(&self.device, by) && begun;
        let n = self.air.open(&self.device)?;
        let list = self.air.all[n].list.clone();
        if fg_times::wanted() && self.generated.copying.is_none() {
            self.generated.copying = fg_times::Part::new("a frame's copies and icons", &self.device, &self.queue).ok();
        }
        let begun = self.generated.copying.as_mut().and_then(|part| part.begins(&list));
        // SAFETY: an open list of ours; the engine's picture is at home and kept with the list.
        let worked = unsafe { super::super::neural::over(&self.device, &list, &of.picture.resource, bright_white, &mut self.air.all[n].keeps) };
        // (Neural rendering's has the format of the engine's, or a kin the card copies.)
        let copies: Vec<_> = std::iter::once((worked.as_ref().map_or(&of.picture.resource, |w| &w.0), &pictures.real)).chain(of.over.map(|o| &o.0.resource).zip(pictures.over.as_ref())).collect();
        let into: Vec<_> = copies.iter().map(|&(_, to)| to).collect();
        // SAFETY: an open list of ours; the engine's pictures are at home, as are ours, and all are kept with the list.
        unsafe {
            generate::turn(&list, &into, Lie::Home, Lie::CopiedInto);
            copies.iter().for_each(|(from, to)| copy(&list, from, to));
            if let Some(over) = pictures.over.as_ref().filter(|_| world_icons::marks::asked()) {
                world_icons::marks::record(&self.device, &list, over, self.fit(of), &view);
            }
            generate::turn(&list, &into, Lie::CopiedInto, Lie::Home);
        }
        let moved = self.icons(&list, of, &pictures, &view, earlier.as_ref(), reset, inputs.said.inverted).then_some(each);
        let mut keeps = warp::Keeps::new();
        let turned = warp::Picture { texture: &pictures.real, size: of.size, format: of.format };
        let field = if by == Generator::Dlss {
            self.warp.before_generated(&self.device, &list, turned, &inputs, &view, reset, &mut keeps)
        } else {
            self.warp.stands_aside();
            None
        };
        if let Some(part) = &mut self.generated.copying {
            part.ends(&list, begun, self.air.n + 1, self.air.done());
        }
        // The list the pictures are made in: this one, or one for the queue beside.
        let g = &mut self.generated;
        let (m, pass) = match g.beside.as_mut().filter(|_| beside) {
            Some(b) => {
                let m = b.air.open(&self.device)?;
                (Some(m), b.air.all[m].list.clone())
            }
            None => (None, list.clone()),
        };
        if fg_times::wanted() && g.making.as_ref().is_none_or(|(at, _)| *at != beside) {
            let queue = g.beside.as_ref().filter(|_| beside).map_or(&self.queue, |b| &b.queue);
            g.making = fg_times::Part::new(if beside { "the pictures between, on a queue beside" } else { "the pictures between" }, &self.device, queue).ok().map(|part| (beside, part));
        }
        let begun = g.making.as_mut().and_then(|(_, part)| part.begins(&pass));
        let feature = match self.generated.feature.clone().filter(|f| f.of == made_for) {
            Some(feature) => Ok(feature),
            None => Feature::new(&self.device, &pass, made_for).map(Arc::new),
        };
        let done = feature.as_ref().map_err(String::clone).and_then(|feature| {
            let field = field.as_ref().map(|f| &f.texture);
            let reads: Vec<_> = [&pictures.real, &inputs.copies.depth, &inputs.copies.vectors].into_iter().chain(field).collect();
            let writes: Vec<_> = pictures.generated.iter().collect();
            let before = earlier.as_ref();
            let earlier = before.unwrap_or(&view);
            let (picture, into, inputs, view) = (&pictures.real, &pictures.generated[..], &inputs, &view);
            // SAFETY: as above; the feature is kept with the list too.
            unsafe {
                match &feature.library {
                    Library::Dlss(feature) => {
                        generate::turn(&pass, &reads, Lie::Home, Lie::Read);
                        generate::turn(&pass, &writes, Lie::Home, Lie::Written);
                        let done = dlssg::Work { feature, picture, into, inputs, view, earlier, reset, bright, field }.record(&pass);
                        generate::turn(&pass, &writes, Lie::Written, Lie::Home);
                        generate::turn(&pass, &reads, Lie::Read, Lie::Home);
                        done
                    }
                    Library::Fsr(feature) => {
                        let swap_chain = self.chain.as_ref().map_or(std::ptr::null_mut(), |c| c.swap.as_raw());
                        feature.record(&pass, &fsrg::Work { swap_chain, picture, into, inputs, view, earlier: before, milliseconds, reset, bright })
                    }
                    Library::Mvfg(context) => context.record(&pass, &mvfg::Work { picture, into, inputs, reset }),
                }
            }
        });
        let maker = self.generated.beside.as_ref().filter(|_| beside).map_or(&self.air, |b| &b.air);
        if let Some((_, part)) = &mut self.generated.making {
            part.ends(&pass, begun, maker.n + 1, maker.done());
        }
        let flight = &mut self.air.all[n];
        flight.pictures.extend(std::iter::once(of.picture).chain(of.over.map(|o| &o.0)).cloned());
        flight.keeps.push(Box::new((pictures.clone(), inputs.copies.clone(), feature.clone().ok())));
        flight.keeps.append(&mut keeps);
        if let Some(front) = &self.front {
            // (The pictures it writes may be those of a frame that is on its way to the window.)
            front.air.before(&self.queue, awaited(waits_for_its_own(), pictures.until.load(Relaxed), front.air.n, front.air.done()))?;
        }
        self.air.fly(n, &self.queue)?;
        let g = &mut self.generated;
        let (fence, made) = match (&mut g.beside, m) {
            // (Behind the copies it reads. The engine's queue goes on at once.)
            (Some(b), Some(m)) => {
                b.air.all[m].keeps.push(Box::new((pictures.clone(), inputs.copies.clone(), feature.clone().ok(), field.clone())));
                self.air.before(&b.queue, self.air.n)?;
                b.air.fly(m, &b.queue)?;
                (&b.air.fence, b.air.n)
            }
            // (Made on the engine's: only the signal is the other queue's, by which frames are counted.)
            (Some(b), None) => {
                self.air.before(&b.queue, self.air.n)?;
                let made = b.air.mark(&b.queue)?;
                (&b.air.fence, made)
            }
            (None, _) => {
                super::super::lead::pictures(&self.air.fence, self.air.n);
                (&self.air.fence, self.air.n)
            }
        };
        super::super::hold::sent(fence, made, inputs.said.render);
        g.worked = worked;
        match feature {
            Ok(feature) => g.feature = Some(feature),
            Err(_) => g.refused = Some(made_for),
        }
        generate::refused(g.refused == Some(made_for));
        let frame = Arc::new(Frame { pictures, made, canvas: of.canvas, bright: of.bright, over_bright: of.over.is_some_and(|o| o.2), moved, panes: of.panes.to_vec() });
        if let Err(why) = done {
            ends_if_gone(&self.device, &format!("a generated frame: {why}"));
            if beside {
                // (It may be the queue: on the engine's own it is tried anew, and nothing is held against the library yet.)
                tracing::warn!("frame generation: {by} makes no pictures on a queue beside ({why}): they are made on the engine's from here on");
                (g.fails, g.feature, g.refused) = (true, None, None);
                generate::refused(false);
                self.turn(frame, 0);
                return Ok(true);
            }
            if field.is_some() {
                // (It may be what DLSS does not take: the next goes without.)
                self.warp.refuses(of.size);
            }
            g.failures += 1;
            if by == Generator::Dlss && dlssg::never(&why) {
                // (Where the player left it open who does it, AMD's goes on from the next frame.)
                generate::give_up(by, why.clone());
            } else if g.failures == ENOUGH {
                let help = if by == Generator::Dlss { " (`Get-NVIDIA-DLSS.cmd` fetches NVIDIA's newest nvngx_dlssg.dll: without it the driver takes an older one of its own)" } else { "" };
                generate::give_up(by, format!("{ENOUGH} failures one after the other, the last: {why}{help}"));
            }
            note(&mut self.whys, format!("a generated frame: {why}"));
            self.turn(frame, 0);
            return Ok(true);
        }
        g.failures = 0;
        g.earlier = Some(view);
        if reset {
            // (Between this and what was before there is nothing to be made: the engine's own is shown.)
            self.turn(frame, 0);
            return Ok(true);
        }
        if g.made == 0 {
            tracing::info!("frame generation: the first pictures are made: {}x by {by}, {:?}, interface {}", each + 1, made_for.of, if of.over.is_some() { "beside it" } else { "none or in the picture" });
        }
        g.made += u64::from(each);
        self.turn(frame, each);
        Ok(true)
    }

    /// How much of the picture's width the interface takes.
    fn fit(&self, of: &Engines) -> f32 {
        let own = of.over.map_or(of.canvas.picture, |(t, ..)| [t.title.width as u32, t.title.height]);
        (self.pass.wanted)().places(of.canvas.picture, own)[0]
    }

    /// Records which icons of the interface hang on the world, if the player wants to know. Whether [`Pictures::moves`] says it for this frame.
    #[allow(clippy::too_many_arguments)]
    fn icons(&mut self, list: &ID3D12GraphicsCommandList7, of: &Engines, pictures: &Pictures, view: &View, earlier: Option<&View>, reset: bool, inverted: bool) -> bool {
        let fit = self.fit(of);
        let icons = &mut self.generated.icons;
        let there = pictures.over.as_ref().zip(pictures.of.3).filter(|_| world_icons::on() && icons.ready(&self.device));
        let Some((over, (_, format))) = there else {
            icons.anew();
            return false;
        };
        if pictures.moves.get().is_none() {
            match world_icons::moves(&self.device) {
                Ok(moves) => _ = pictures.moves.set(moves),
                Err(why) => note(&mut self.whys, why),
            }
        }
        let Some(moves) = pictures.moves.get() else { return false };
        let to_earlier = generate::single(&view.to(earlier.unwrap_or(view)));
        let look = Look { over, format, fit, to_earlier, inverted, reset };
        // SAFETY: an open list of ours; the pictures are kept with it, and the icons' own stay as long as the window.
        unsafe { icons.record(&self.device, list, &look, moves) }
    }

    /// The frame waits for its time with so many generated pictures.
    fn turn(&mut self, frame: Arc<Frame>, each: u32) {
        // (Reflex counts the engine's frames: this is where one is handed over.)
        let marked = reflex::present_begin();
        super::super::lead::whole(marked);
        let made = frame.made;
        self.generated.pace.made_beside(self.generated.beside.is_some());
        self.generated.pace.plan(frame, each, made);
        reflex::present_end(marked);
        self.generated.wake.notify_one();
    }

    fn pictures(&mut self, of: &Engines, each: u32) -> Result<Arc<Pictures>, String> {
        let over = of.over.map(|(t, format, _)| ([t.title.width as u32, t.title.height], *format));
        let key = (of.size, of.format, each, over);
        let g = &mut self.generated;
        g.pictures.retain(|p| p.of == key);
        // (Of the frames that wait each has its own. What the card still has of one that waits no more is over before it writes there: [`Self::generates`].)
        let waits = |p: &Arc<Pictures>| g.pace.waiting().any(|frame| Arc::ptr_eq(&frame.pictures, p));
        if let Some(pictures) = g.pictures.iter().find(|p| !waits(p)) {
            return Ok(pictures.clone());
        }
        let texture = |size, format, flags| generate::texture(&self.device, &generate::plain(size, format, flags));
        let made = Arc::new(Pictures {
            real: texture(of.size, of.format, D3D12_RESOURCE_FLAG_NONE)?,
            generated: (0..each).map(|_| texture(of.size, of.format, D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS)).collect::<Result<_, _>>()?,
            over: over.map(|(size, format)| texture(size, format, D3D12_RESOURCE_FLAG_NONE)).transpose()?,
            moves: OnceLock::new(),
            until: AtomicU64::new(0),
            of: key,
        });
        self.generated.pictures.push(made.clone());
        Ok(made)
    }

    /// Draws what is shown next, if that is known and not done.
    fn draws_ahead(&mut self) -> bool {
        let Some((frame, one)) = self.generated.pace.ahead() else { return false };
        // (What was drawn may be of a frame that was left out since.)
        if self.generated.drawn.as_ref().is_some_and(|(of, which, _)| Arc::ptr_eq(of, &frame) && *which == one) {
            return false;
        }
        // (It is tried again when its time comes, and whoever does that says why it fails.)
        let Ok(until) = self.draw(&frame, one) else { return false };
        self.generated.drawn = Some((frame, one, until));
        true
    }

    /// One of a frame's pictures goes to the window.
    fn put(&mut self, frame: &Arc<Frame>, one: One) -> Result<(), String> {
        let until = self.lies_ready(frame, one)?;
        self.chain.as_ref().ok_or("there is no window")?.present(true)?;
        self.went(until, one);
        Ok(())
    }

    /// It lies in the window's next buffer, if not before then now. The signal behind the list that draws it.
    fn lies_ready(&mut self, frame: &Arc<Frame>, one: One) -> Result<u64, String> {
        match self.generated.drawn.take() {
            Some((of, which, until)) if Arc::ptr_eq(&of, frame) && which == one => Ok(until),
            _ => self.draw(frame, one),
        }
    }

    /// It went to the window.
    fn went(&mut self, until: u64, one: One) {
        if let Some(Some(even)) = &mut self.generated.even {
            even.given(until);
        }
        frames::given(one != One::Real);
    }

    /// One of a frame's pictures goes into the window's next buffer, with what lies over it. The signal behind the list that does it.
    fn draw(&mut self, frame: &Frame, one: One) -> Result<u64, String> {
        let chain = self.chain.as_ref().ok_or("there is no window")?;
        let front = self.front.as_mut().ok_or("the window has no queue of its own")?;
        // SAFETY: a plain query.
        let (buffer, view) = chain.targets.get(unsafe { chain.swap.GetCurrentBackBufferIndex() } as usize).ok_or("the window has no buffers for now")?;
        let pictures = &frame.pictures;
        let texture = match one {
            One::Generated(i) => &pictures.generated[i],
            One::Real => &pictures.real,
        };
        let n = front.air.open(&self.device)?;
        let list = front.air.all[n].list.clone();
        if fg_times::wanted() && self.generated.showing.is_none() {
            self.generated.showing = fg_times::Part::new("one picture's way into the window", &self.device, &front.queue).ok();
        }
        let begun = self.generated.showing.as_mut().and_then(|part| part.begins(&list));
        let over = pictures.over.as_ref().zip(pictures.of.3).map(|(t, (_, format))| Part { texture: t, format, bright: frame.over_bright });
        let moved = match one {
            One::Generated(i) => frame.moved.zip(pictures.moves.get()).map(|(each, moves)| Moved { moves, way_back: world_icons::way_back(i, each) }),
            One::Real => None,
        };
        let laid = Laid { under: Part { texture, format: pictures.of.1, bright: frame.bright }, over, moved, white: chain.white };
        // SAFETY: an open list of ours; the buffer, our pictures (kept with the list) and the panels' sheets live until it has run.
        unsafe {
            barrier(&list, buffer, Use::Shown, Use::Target);
            self.pass.draw(&self.device, &list, n as u32, *view, frame.canvas, pictures.of.0, chain.format, &laid, true)?;
            for pane in &frame.panes {
                let sheet = Sheet::of(&mut self.sheets, &self.device, pane, front.air.fence.GetCompletedValue());
                if let Err(why) = sheet.and_then(|at| self.pass.lay(&self.device, &list, chain.format, pane, at, chain.white)) {
                    note(&mut self.whys, format!("a panel: {why}"));
                }
            }
            if let One::Generated(i) = one {
                // (Nothing, unless a test run writes them down.)
                world_icons::seen::made(&self.device, &list, pictures.over.as_ref(), buffer, i);
            }
            barrier(&list, buffer, Use::Target, Use::Shown);
        }
        let (until, done) = (front.air.n + 1, front.air.done());
        if let Some(part) = &mut self.generated.showing {
            part.ends(&list, begun, until, done);
        }
        let even = self.generated.even.get_or_insert_with(|| Even::new(&self.device, &front.queue).inspect_err(|e| tracing::warn!("frame generation: no times of its pictures: {e}")).ok());
        if let Some(even) = even {
            even.mark(&list, until, done);
        }
        front.air.all[n].keeps.push(Box::new(pictures.clone()));
        // (What makes them may not have run yet.)
        self.generated.beside.as_ref().map_or(&self.air, |b| &b.air).before(&front.queue, frame.made)?;
        front.air.fly(n, &front.queue)?;
        pictures.until.store(front.air.n, Relaxed);
        self.sheets.iter_mut().filter(|s| s.until == u64::MAX).for_each(|s| s.until = front.air.n);
        Ok(front.air.n)
    }
}

#[cfg(test)]
#[test]
fn the_engines_queue_waits_for_no_more_than_the_pictures_it_writes() {
    // As ever: for all the window's queue was given, or nothing where it was given nothing.
    assert_eq!([awaited(false, 3, 9, 9), awaited(false, 0, 0, 0)], [9, 0]);
    // For these pictures alone; not where the card is through with them, or nobody ever read them.
    assert_eq!([awaited(true, 7, 9, 6), awaited(true, 7, 9, 7), awaited(true, 0, 9, 2)], [7, 0, 0]);
    // Never for a signal nobody gave yet.
    assert_eq!(awaited(true, 12, 9, 6), 9);
}
