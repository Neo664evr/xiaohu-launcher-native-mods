//! The title's own compute beside its draws, on a queue of the card of its own, with more recording threads than the title was built with
//! (`XIAOHU_NATIVE_SECOND_QUEUE`; ours, from the translating engine, GPL-3.0-or-later).
//!
//! The title can record some of a frame's dispatches into lists for compute queues, and the renderer has those queues ([`crate::render`],
//! `submit.rs`). But [`super::threads`] gives the title more recording threads, and each would have a second context for such lists: its tables have
//! places for twelve contexts, eight threads and the render thread need seventeen. So the title's switch for all of it was turned off. Here the tables
//! get eighteen places and the switch stays on.
//!
//! Our classic engine has the same (`XIAOHU_SECOND_QUEUE`, by itself on NVIDIA cards from 10 GB on): 1.24 ms less of a frame of 22 on an RTX 4070, turning on the
//! spot, 27 Dec 2026. An older form of it, with waits between the two queues that were that engine's own, had cost the even pace (10 Dec: the
//! slowest hundredth of the frames 28 to 30 ms instead of 24 to 26). Those waits were never here: the queues wait for each other where the title says so.
//! **In this engine nobody has run it yet, so it is off by itself on every card until one run has shown both ways** ([`BY_ITSELF`]).
//!
//! `XIAOHU_NATIVE_PC_PARTS=second_queue` has it take turns in one run ([`taken_over`]).
//!
//! The places and why each is changed are in [`xiaohu_native_game::subrender_async::AsyncSlots`]; the order here:
//!
//! 1. Before anything is written, every byte this relies on is compared with the image ([`checked`]); one differs and async compute
//!    stays off as before.
//! 2. The arrays by context index and by compute id are moved with the recording threads' own (`threads`, step 1: one `move_data`, which
//!    recounts their references over the whole image and refuses on a count the table does not give); a canary follows each one's last
//!    element ([`moved_in`]).
//! 3. [`keep`]: the takers and givers of indices and compute ids become ours (eighteen indices, ids 5 to 13, the lowest free first; none
//!    free stops the process with a line saying so, never -1), the state records get eighteen rows, the compute-id tests take 5 to 13. The
//!    async queue's rows are made nine when the title makes the queue ([`queue_made`]).
//!
//! A state record is longer then, and whoever looks for what lies behind its rows asks [`row_bytes`].

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

use xiaohu_native_game::subrender_async::{AsyncSlots, ByContext, async_slots};

use super::parts::SECOND_QUEUE;

const SWITCH: &str = "XIAOHU_NATIVE_SECOND_QUEUE";

/// Whether it is on by itself on the cards the classic engine was measured with ([`LEAST_MB`]). No until one run of this engine has shown both ways.
const BY_ITSELF: bool = false;

/// A card of 10 GB says some 10,050 MB, one of 8 GB at most 8,200: the least it was measured with.
const LEAST_MB: u64 = 9_500;
const NVIDIA: u32 = 0x10de;

/// Why it is on or off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Why {
    Said(bool),
    /// It takes turns in this run.
    Turns,
    /// By itself: whether it is a card it was measured for.
    Card(bool),
    /// Nobody has measured it in this engine ([`BY_ITSELF`]).
    Unmeasured,
    Wine,
    /// The card was lost in the last run: one thing less to look for.
    Lost,
}

impl Why {
    fn on(self) -> bool {
        matches!(self, Why::Said(true) | Why::Turns | Why::Card(true))
    }
}

/// `said`: the switch; `turns`: whether it is one of the parts that take turns; `by_itself`: [`BY_ITSELF`]; `card`: the maker and the megabytes of the card
/// that will draw.
fn decide(said: Option<&str>, turns: bool, by_itself: bool, card: Option<(u32, u64)>, wine: bool, lost: bool) -> Why {
    match said.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        Some("1" | "on" | "true" | "yes") => Why::Said(true),
        Some("0" | "off" | "false" | "no") => Why::Said(false),
        // (Nothing, `auto`, or no word it knows.)
        _ if turns => Why::Turns,
        _ if !by_itself => Why::Unmeasured,
        _ if wine => Why::Wine,
        _ if lost => Why::Lost,
        _ => Why::Card(card.is_some_and(|(maker, memory)| maker == NVIDIA && memory >= LEAST_MB)),
    }
}

/// Whether it is wanted, asked once at the start, before there is a device.
pub(crate) fn asked() -> bool {
    static ASKED: OnceLock<bool> = OnceLock::new();
    *ASKED.get_or_init(|| {
        let said = std::env::var(SWITCH).ok();
        let why = decide(said.as_deref(), SECOND_QUEUE.turns(), BY_ITSELF, crate::render::first_card(), crate::panels::on_wine(), crate::render::lost_lately());
        tracing::info!("recording threads: the title's compute on a queue of its own: {} ({why:?}; {SWITCH})", if why.on() { "wanted" } else { "no" });
        why.on()
    })
}

/// Whether the title records with it, once the threads are set up.
pub(crate) fn kept() -> bool {
    KEPT.get().is_some()
}

/// The bytes of a subresource's row in a state record of the title's: eight for each context index.
pub(crate) fn row_bytes() -> usize {
    8 * if kept() { AsyncSlots::INDICES } else { AsyncSlots::INDICES_BUILT }
}

/// So many jobs of a frame at most may stand between the oldest that waits and one a thread takes ahead of its turn ([`super::order`]). The title
/// sends the compute lists in the order of its jobs, with a place for each of 64, and a job waits in its place until the one 64 before it is done: a
/// thread that took one further back would stand there.
pub(super) const NEAR: usize = 48;

/// Written after each moved array's last element and checked by the watch.
const CANARY: u64 = 0xDA27_A5C0_C0DE_A5C0;

/// The build's places, if every byte of them is as the table has it in the image at `base`; else the reason is logged and async compute stays off.
pub(super) fn checked(base: usize) -> Option<&'static AsyncSlots> {
    let Some(a) = async_slots(crate::title::BUILD) else {
        tracing::warn!("async compute: no places for this build ({SWITCH}); it stays off");
        return None;
    };
    // SAFETY: offsets of this build's table inside the mapped image; read only.
    let differ = a.mismatched(|rva, len| Some(unsafe { std::slice::from_raw_parts((base + rva) as *const u8, len) }.to_vec()));
    if !differ.is_empty() {
        tracing::warn!("async compute: {} places differ ({}); nothing changed for it, it stays off", differ.len(), differ.join(", "));
        return None;
    }
    Some(a)
}

/// Each array's elements in the build and with ours: by context index
/// (the first `by_index.len()`), then by compute id.
fn counts(a: &AsyncSlots, i: usize) -> (usize, usize) {
    if i < a.by_index.len() {
        (AsyncSlots::INDICES_BUILT, AsyncSlots::INDICES)
    } else {
        (AsyncSlots::COMPUTE_FIRST + AsyncSlots::COMPUTE_BUILT, AsyncSlots::COMPUTE_FIRST + AsyncSlots::COMPUTE)
    }
}

fn arrays(a: &AsyncSlots) -> impl Iterator<Item = &ByContext> {
    a.by_index.iter().chain(std::iter::once(&a.by_compute))
}

/// The ranges `move_data` takes for these arrays, behind the recording
/// threads' own: each as long as its elements here and a canary.
pub(super) fn moved(a: &AsyncSlots) -> Vec<xiaohu_native_loader::Moved> {
    arrays(a)
        .enumerate()
        .map(|(i, t)| {
            let (built, all) = counts(a, i);
            xiaohu_native_loader::Moved { rva: t.rva as u32, len: (built * t.stride) as u32, room: (all * t.stride + 8) as u32, sites: t.sites, extra: &[], fields: &[] }
        })
        .collect()
}

struct Live {
    slots: &'static AsyncSlots,
    base: usize,
    /// Where each array of [`arrays`] is now.
    homes: Vec<usize>,
    threads: usize,
}

static LIVE: OnceLock<Live> = OnceLock::new();
/// Set once every place is changed: the queue's rows are grown from then on.
static KEPT: OnceLock<()> = OnceLock::new();

/// Where array `i`'s canary is.
fn canary_at(live: &Live, i: usize) -> usize {
    let t = arrays(live.slots).nth(i).expect("an array of the table");
    live.homes[i] + counts(live.slots, i).1 * t.stride
}

/// After `move_data`: the canaries written, and the compute ids the build
/// does not have set to -1 as the title sets its own. `homes` are where the
/// arrays of [`moved`] went, in its order.
pub(super) fn moved_in(a: &'static AsyncSlots, base: usize, homes: Vec<usize>, threads: usize) {
    let live = LIVE.get_or_init(|| Live { slots: a, base, homes, threads });
    for i in 0..live.homes.len() {
        // SAFETY: the canary's place lies in the block of ours `move_data`
        // made `room` long for the array.
        unsafe { (canary_at(live, i) as *mut u64).write_unaligned(CANARY) };
    }
    let (built, all) = counts(a, a.by_index.len());
    let ids = live.homes[a.by_index.len()];
    // SAFETY: elements of our block, as above.
    unsafe { std::ptr::write_bytes((ids + built * 8) as *mut u8, 0xFF, (all - built) * 8) };
}

/// Free context indices (a set bit is free), the most in use at once.
static INDICES: AtomicU32 = AtomicU32::new((1 << AsyncSlots::INDICES) - 1);
static INDICES_PEAK: AtomicU32 = AtomicU32::new(0);
/// Free compute ids, bit `k` for id 5 + k, and the most in use at once.
static COMPUTE_IDS: AtomicU32 = AtomicU32::new((1 << AsyncSlots::COMPUTE) - 1);
static COMPUTE_PEAK: AtomicU32 = AtomicU32::new(0);
/// State records made (bytes, count) and those with more subresources than
/// their 16-bit size holds (written by the size stub).
static RECORDS: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

/// The lowest free bit of `free` of `width`, taken; `None` with none free.
fn take_lowest(free: &AtomicU32, peak: &AtomicU32, width: u32) -> Option<u32> {
    let mut seen = free.load(Ordering::Relaxed);
    loop {
        if seen == 0 {
            return None;
        }
        let bit = seen & seen.wrapping_neg();
        match free.compare_exchange_weak(seen, seen & !bit, Ordering::AcqRel, Ordering::Relaxed) {
            Ok(_) => {
                peak.fetch_max(width - (seen & !bit).count_ones(), Ordering::Relaxed);
                return Some(bit.trailing_zeros());
            }
            Err(now) => seen = now,
        }
    }
}

/// Bit `bit` of `free` given back, if it lies in `width`.
fn give(free: &AtomicU32, bit: u32, width: u32) {
    if bit < width {
        free.fetch_or(1 << bit, Ordering::AcqRel);
    }
}

/// Stops the process with `what` said: the title would index with -1 or run with its records half changed.
fn fatal(what: std::fmt::Arguments<'_>) -> ! {
    crate::system::broken(&format!("async compute: {what} ({SWITCH}=0 runs without it)"))
}

/// In place of `take_index(ctx)` (through `xiaohu_native_async_index_take`).
extern "C" fn take_index(ctx: usize) {
    let Some(live) = LIVE.get() else { fatal(format_args!("a context index asked for before the arrays moved")) };
    let Some(index) = take_lowest(&INDICES, &INDICES_PEAK, AsyncSlots::INDICES as u32) else {
        fatal(format_args!("all {} context indices are in use", AsyncSlots::INDICES))
    };
    // SAFETY: the title's context, whose index field the title's taker
    // writes.
    unsafe { ((ctx + live.slots.index_at) as *mut u32).write(index) };
}

/// In place of `give_index(ctx)` (through `xiaohu_native_async_index_give`).
extern "C" fn give_index(ctx: usize) {
    let Some(live) = LIVE.get() else { return };
    // SAFETY: as in `take_index`.
    unsafe {
        let at = (ctx + live.slots.index_at) as *mut u32;
        give(&INDICES, at.read(), AsyncSlots::INDICES as u32);
        at.write(0x8080_8080);
    }
}

/// In place of `make_compute(owner) -> context`: the title's own steps, the
/// id from ours. The title's takes an id even when its allocation failed
/// (and then initialises at a null context); this one returns null first.
extern "system" fn make_compute(owner: usize) -> usize {
    let Some(live) = LIVE.get() else { fatal(format_args!("a compute context made before the arrays moved")) };
    let (a, base) = (live.slots, live.base);
    // SAFETY: the title's functions the table names (checked by their
    // calls' bytes), with the arguments its maker gives them; `owner` is the
    // maker's argument, whose +8 the maker reads.
    unsafe {
        let alloc: extern "system" fn(usize, usize) -> usize = std::mem::transmute(base + a.compute_alloc);
        let construct: extern "system" fn(usize, usize) -> usize = std::mem::transmute(base + a.compute_construct);
        let init: extern "system" fn(usize, u8) -> u8 = std::mem::transmute(base + a.compute_init);
        let ctx = alloc(a.compute_size, a.compute_align);
        if ctx == 0 {
            return 0;
        }
        construct(ctx, ((owner + 8) as *const usize).read());
        let Some(bit) = take_lowest(&COMPUTE_IDS, &COMPUTE_PEAK, AsyncSlots::COMPUTE as u32) else {
            fatal(format_args!("all {} compute ids are in use", AsyncSlots::COMPUTE))
        };
        if init(ctx + a.compute_id_at, (AsyncSlots::COMPUTE_FIRST as u32 + bit) as u8) != 0 {
            return ctx;
        }
        // The title's destroy: its destructor gives the id back.
        let destroy: extern "system" fn(usize, u32) -> usize = std::mem::transmute(((ctx as *const usize).read() as *const usize).read());
        destroy(ctx, 1);
        0
    }
}

unsafe extern "C" {
    fn xiaohu_native_async_index_take();
    fn xiaohu_native_async_index_give();
    fn xiaohu_native_async_compute_id_give();
    fn xiaohu_native_async_epoch_load_ebx();
    fn xiaohu_native_async_epoch_store_esi();
    fn xiaohu_native_async_epoch_load_r13();
    fn xiaohu_native_async_epoch_store_ebp();
}

// `xiaohu_native_async_index_take` and `xiaohu_native_async_index_give` stand for the title's leaf
// functions: the context in rcx, every register and the flags kept. The
// compute id's give runs in place of `add al, -5; shlx; lock or` with the id
// in al and keeps all but rax and the flags, as they did. The four epoch
// routines run in place of `mov` of an index's epoch: below index 12 the
// instruction itself, else the epoch behind the record's trailer (`rec +
// count * 144 + index * 4 + 0x64`, which is `0x84 + count * 144 + 16 +
// (index - 12) * 4`); they keep every other register and the flags.
std::arch::global_asm!(
    "
    .globl xiaohu_native_async_index_take
xiaohu_native_async_index_take:
    pushfq
    push rbp
    mov rbp, rsp
    push rax
    push rcx
    push rdx
    push r8
    push r9
    push r10
    push r11
    lea rsp, [rsp - 0x80]
    and rsp, -16
    movups [rsp + 0x20], xmm0
    movups [rsp + 0x30], xmm1
    movups [rsp + 0x40], xmm2
    movups [rsp + 0x50], xmm3
    movups [rsp + 0x60], xmm4
    movups [rsp + 0x70], xmm5
    call {take}
    movups xmm0, [rsp + 0x20]
    movups xmm1, [rsp + 0x30]
    movups xmm2, [rsp + 0x40]
    movups xmm3, [rsp + 0x50]
    movups xmm4, [rsp + 0x60]
    movups xmm5, [rsp + 0x70]
    lea rsp, [rbp - 56]
    pop r11
    pop r10
    pop r9
    pop r8
    pop rdx
    pop rcx
    pop rax
    pop rbp
    popfq
    ret

    .globl xiaohu_native_async_index_give
xiaohu_native_async_index_give:
    pushfq
    push rbp
    mov rbp, rsp
    push rax
    push rcx
    push rdx
    push r8
    push r9
    push r10
    push r11
    lea rsp, [rsp - 0x80]
    and rsp, -16
    movups [rsp + 0x20], xmm0
    movups [rsp + 0x30], xmm1
    movups [rsp + 0x40], xmm2
    movups [rsp + 0x50], xmm3
    movups [rsp + 0x60], xmm4
    movups [rsp + 0x70], xmm5
    call {give}
    movups xmm0, [rsp + 0x20]
    movups xmm1, [rsp + 0x30]
    movups xmm2, [rsp + 0x40]
    movups xmm3, [rsp + 0x50]
    movups xmm4, [rsp + 0x60]
    movups xmm5, [rsp + 0x70]
    lea rsp, [rbp - 56]
    pop r11
    pop r10
    pop r9
    pop r8
    pop rdx
    pop rcx
    pop rax
    pop rbp
    popfq
    ret

    .globl xiaohu_native_async_compute_id_give
xiaohu_native_async_compute_id_give:
    movzx eax, al
    sub eax, 5
    cmp eax, 9
    jae 1f
    lock bts dword ptr [rip + {ids}], eax
1:  ret

    .globl xiaohu_native_async_epoch_load_ebx
xiaohu_native_async_epoch_load_ebx:
    pushfq
    cmp ebp, 12
    jae 1f
    mov ebx, [r13 + rbp*4 + 0x50]
    popfq
    ret
1:  push rax
    movzx eax, word ptr [r13 + 0x80]
    imul eax, eax, 144
    add rax, r13
    mov ebx, [rax + rbp*4 + 0x64]
    pop rax
    popfq
    ret

    .globl xiaohu_native_async_epoch_store_esi
xiaohu_native_async_epoch_store_esi:
    pushfq
    cmp ebp, 12
    jae 1f
    mov [r13 + rbp*4 + 0x50], esi
    popfq
    ret
1:  push rax
    movzx eax, word ptr [r13 + 0x80]
    imul eax, eax, 144
    add rax, r13
    mov [rax + rbp*4 + 0x64], esi
    pop rax
    popfq
    ret

    .globl xiaohu_native_async_epoch_load_r13
xiaohu_native_async_epoch_load_r13:
    pushfq
    cmp r15d, 12
    jae 1f
    mov r13d, [r14 + r15*4 + 0x50]
    popfq
    ret
1:  push rax
    movzx eax, word ptr [r14 + 0x80]
    imul eax, eax, 144
    add rax, r14
    mov r13d, [rax + r15*4 + 0x64]
    pop rax
    popfq
    ret

    .globl xiaohu_native_async_epoch_store_ebp
xiaohu_native_async_epoch_store_ebp:
    pushfq
    cmp r15d, 12
    jae 1f
    mov [r14 + r15*4 + 0x50], ebp
    popfq
    ret
1:  push rax
    movzx eax, word ptr [r14 + 0x80]
    imul eax, eax, 144
    add rax, r14
    mov [rax + r15*4 + 0x64], ebp
    pop rax
    popfq
    ret
    ",
    take = sym take_index,
    give = sym give_index,
    ids = sym COMPUTE_IDS,
);

/// In place of the record's size (its first run; the second is jumped
/// over): rbx = `AsyncSlots::record_size(edi)`, the bytes and the count
/// made added to `counters` (`RECORDS`), and one more record over 453
/// subresources counted. rax and the flags are dead there.
fn size_stub(counters: usize) -> Vec<u8> {
    let tail = (AsyncSlots::record_size(0) as u32).to_le_bytes();
    let mut stub = vec![0x69, 0xDF, 0x90, 0x00, 0x00, 0x00]; // imul ebx, edi, 144
    stub.extend([0x81, 0xC3]); // add ebx, head + trailer + epochs
    stub.extend(tail);
    stub.extend([0x48, 0xB8]); // mov rax, counters
    stub.extend((counters as u64).to_le_bytes());
    stub.extend([0xF0, 0x48, 0x01, 0x18]); // lock add [rax], rbx
    stub.extend([0xF0, 0x48, 0xFF, 0x40, 0x08]); // lock inc qword [rax + 8]
    stub.extend([0x81, 0xFF]); // cmp edi, the most a 16-bit size holds
    stub.extend((most_subresources() as u32).to_le_bytes());
    stub.extend([0x76, 0x05]); // jbe +5
    stub.extend([0xF0, 0x48, 0xFF, 0x40, 0x10]); // lock inc qword [rax + 16]
    stub.push(0xC3);
    stub
}

/// The most subresources whose record's size fits the title's 16 bits.
const fn most_subresources() -> usize {
    (u16::MAX as usize - AsyncSlots::record_size(0)) / (AsyncSlots::INDICES * 8)
}

/// `jmp [rip]` and an address: a stub that goes on into a routine of ours,
/// which returns to the title.
fn jump_stub(routine: usize) -> Vec<u8> {
    let mut stub = vec![0xFF, 0x25, 0, 0, 0, 0];
    stub.extend((routine as u64).to_le_bytes());
    stub
}

fn with(site: &xiaohu_native_game::subrender::Site, at: usize, new: &[u8]) -> Vec<u8> {
    let mut bytes = site.old.to_vec();
    bytes[at..at + new.len()].copy_from_slice(new);
    bytes
}

/// Every place changed (all checked by [`checked`] before the arrays
/// moved). An error before the first write: `Err`, and the caller turns
/// async compute off as before. After it: the process stops, the title
/// would run half changed.
pub(super) fn keep(base: usize) -> Result<(), String> {
    let Some(live) = LIVE.get() else { return Err("the arrays did not move".into()) };
    let a = live.slots;
    let mut written = false;
    let mut step = |what: &str, rva: usize, result: Result<(), xiaohu_native_loader::DetourError>| -> Result<(), String> {
        match result {
            Ok(()) => {
                written = true;
                Ok(())
            }
            Err(e) if !written => Err(format!("{what} at title+{rva:#x} not changed: {e}")),
            Err(e) => fatal(format_args!("{what} at title+{rva:#x} not changed after others were: {e}")),
        }
    };
    // SAFETY (every call below): the table is for this exact image, mapped
    // at `base`, and every place's bytes were compared before anything was
    // written; each routine does what the bytes it stands for did, for the
    // indices and ids the title has, and the same for the added ones; no
    // title code runs yet.
    unsafe {
        for (what, site, routine) in [
            ("the context index's taker", &a.index_take, xiaohu_native_async_index_take as *const () as usize),
            ("the context index's giver", &a.index_give, xiaohu_native_async_index_give as *const () as usize),
            ("the compute context's maker", &a.compute_make, make_compute as *const () as usize),
        ] {
            step(what, site.rva, xiaohu_native_loader::replace(base + site.rva, site.old, routine))?;
        }
        let g = &a.compute_give;
        step("the compute id's give", g.rva, xiaohu_native_loader::call_stub(base + g.rva, g.old, &jump_stub(xiaohu_native_async_compute_id_give as *const () as usize)))?;
        let epochs: [unsafe extern "C" fn(); 4] = [xiaohu_native_async_epoch_load_ebx, xiaohu_native_async_epoch_store_esi, xiaohu_native_async_epoch_load_r13, xiaohu_native_async_epoch_store_ebp];
        for (site, routine) in a.record_epochs.iter().zip(epochs) {
            step("a record's epoch", site.rva, xiaohu_native_loader::call_stub(base + site.rva, site.old, &jump_stub(routine as usize)))?;
        }
        let [first, rest] = &a.record_size;
        step("the record's size", first.rva, xiaohu_native_loader::call_stub(base + first.rva, first.old, &size_stub(RECORDS.as_ptr() as usize)))?;
        // `jmp short` over the rest of the old computation.
        let mut over = vec![0x90; rest.old.len()];
        over[..2].copy_from_slice(&[0xEB, (rest.old.len() - 2) as u8]);
        step("the record's size", rest.rva, xiaohu_native_loader::patch(base + rest.rva, rest.old, &over))?;
        // lea rdx, [r8 + r8*8]; shl edx, 4: the body's bytes, 144 a
        // subresource.
        let [lea, shl] = &a.record_fill;
        step("the record's fill", lea.rva, xiaohu_native_loader::patch(base + lea.rva, lea.old, &with(lea, 3, &[0xC0])))?;
        step("the record's fill", shl.rva, xiaohu_native_loader::patch(base + shl.rva, shl.old, &with(shl, 2, &[0x04])))?;
        // lea reg, [reg + reg*8]; shl reg32, 4: the trailer behind 144 a
        // subresource (the SIB's scale bits 01 -> 11).
        for site in &a.record_trailer {
            let new = with(site, 3, &[site.old[3] | 0xC0]);
            step("a record's trailer", site.rva, xiaohu_native_loader::patch(base + site.rva, site.old, &with_last(&new, 0x04)))?;
        }
        // lea ecx, [rax - 14]; cmp ecx, -10: ids 5 to 13.
        for site in &a.compute_ranges {
            step("a compute id's test", site.rva, xiaohu_native_loader::patch(base + site.rva, site.old, &[0x8D, 0x48, 0xF2, 0x83, 0xF9, 0xF6]))?;
        }
    }
    if SECOND_QUEUE.turns() {
        // (All of it is compared, and the jump goes over its first four instructions: it is as long as it may be replaced.)
        // SAFETY: as above, a place in the mapped image. A refusal changes nothing: then it is on all the time.
        let made = unsafe {
            let same = std::slice::from_raw_parts((base + TAKES_OVER) as *const u8, TAKES_OVER_CODE.len()) == TAKES_OVER_CODE;
            if same { xiaohu_native_loader::replace(base + TAKES_OVER, &TAKES_OVER_CODE[..17], taken_over as *const () as usize).map_err(|e| e.to_string()) } else { Err("other code".into()) }
        };
        match made {
            Ok(()) => SECOND_QUEUE.is_there("the title's compute on queues of its own takes turns"),
            Err(e) => SECOND_QUEUE.is_not(&format!("the passes of a frame at title+{TAKES_OVER:#x} not taken over: {e}; it is on all the time")),
        }
    }
    let _ = KEPT.set(());
    tracing::info!(
        "async compute kept on with {} threads: indices {}, compute ids {}-{}, records [{}][n] ({SWITCH})",
        live.threads,
        AsyncSlots::INDICES,
        AsyncSlots::COMPUTE_FIRST,
        AsyncSlots::COMPUTE_FIRST + AsyncSlots::COMPUTE - 1,
        AsyncSlots::INDICES
    );
    watch();
    Ok(())
}

fn with_last(bytes: &[u8], last: u8) -> Vec<u8> {
    let mut bytes = bytes.to_vec();
    *bytes.last_mut().expect("an instruction") = last;
    bytes
}

/// The title's function that takes the passes with compute queues over for the frame that is recorded next, once a frame: which may go there
/// ([`ALLOWED`]) becomes which do ([`GO`]), if there is asynchronous compute at all ([`THERE`]).
const TAKES_OVER: usize = 0x262_9530;
/// All of it: `xor eax, eax; cmp byte [THERE], 0; je +6; mov eax, [ALLOWED]; mov [GO], eax; ret`.
const TAKES_OVER_CODE: [u8; 24] =
    [0x31, 0xC0, 0x80, 0x3D, 0x20, 0xA4, 0x31, 0x08, 0x00, 0x74, 0x06, 0x8B, 0x05, 0x9F, 0xFA, 0x08, 0x05, 0x89, 0x05, 0x9D, 0xFA, 0x08, 0x05, 0xC3];
/// A bit for each kind of pass. The threads that record read the second (`+0x522dda0`), all others the first: they prepare the frame after.
const ALLOWED: usize = 0x76B_8FE0;
const GO: usize = 0x76B_8FE4;
/// A byte.
const THERE: usize = 0xA94_3959;

/// The passes that may go there while the part is held off.
static HELD_BACK: AtomicU32 = AtomicU32::new(0);

/// In place of that function, where this takes turns. The turn is made behind the taking over: the frame that is recorded next goes as it was prepared, and
/// the one that is prepared from here on, and recorded behind the next call, goes the other way whole.
extern "system" fn taken_over() {
    let Some(live) = LIVE.get() else { return };
    // SAFETY: three variables of the title's, which it reads and writes as this does, on the same thread at the same time.
    unsafe {
        let (allowed, go) = ((live.base + ALLOWED) as *mut u32, (live.base + GO) as *mut u32);
        let now = allowed.read();
        go.write(if ((live.base + THERE) as *const u8).read() != 0 { now } else { 0 });
        allowed.write(allowed_next(now, &HELD_BACK, SECOND_QUEUE.works()));
    }
}

/// What may go there next, of what may now and what was held back.
fn allowed_next(now: u32, held_back: &AtomicU32, on: bool) -> u32 {
    if on {
        return now | held_back.swap(0, Ordering::Relaxed);
    }
    held_back.fetch_or(now, Ordering::Relaxed);
    0
}

/// After the title's constructor of the async queue (`this`): its rows by
/// compute id made nine, the added ones copies of the build's last (the
/// constructor makes all of them alike).
pub(super) fn queue_made(this: usize) {
    let (Some(live), Some(())) = (LIVE.get(), KEPT.get()) else { return };
    let a = live.slots;
    // SAFETY: the queue the title's constructor just made; its rows' block
    // is the title's, allocated with the title's allocator, which its
    // destructor frees with `queue_free`.
    unsafe {
        let rows = (this + a.queue_rows_at) as *mut usize;
        let first = (this + a.queue_first_at) as *const u8;
        let count = (this + a.queue_count_at) as *mut u32;
        if *first as usize != AsyncSlots::COMPUTE_FIRST || *count as usize != AsyncSlots::COMPUTE_BUILT || rows.read() == 0 {
            fatal(format_args!("the async queue has rows from {} for {}, not 5 for 6", *first, *count));
        }
        let allocate: extern "system" fn(usize) -> usize = std::mem::transmute(live.base + a.queue_allocate);
        let free: extern "system" fn(usize) = std::mem::transmute(live.base + a.queue_free);
        let new = allocate(AsyncSlots::COMPUTE * a.queue_row);
        if new == 0 {
            fatal(format_args!("no memory for the async queue's rows"));
        }
        let old = rows.read();
        std::ptr::copy_nonoverlapping(old as *const u8, new as *mut u8, AsyncSlots::COMPUTE_BUILT * a.queue_row);
        let last = old + (AsyncSlots::COMPUTE_BUILT - 1) * a.queue_row;
        for row in AsyncSlots::COMPUTE_BUILT..AsyncSlots::COMPUTE {
            std::ptr::copy_nonoverlapping(last as *const u8, (new + row * a.queue_row) as *mut u8, a.queue_row);
        }
        rows.write(new);
        count.write(AsyncSlots::COMPUTE as u32);
        free(old);
    }
}

/// A line every 5 s: indices and compute ids in use and at most, the
/// canaries, the records made and those past 16 bits.
fn watch() {
    let spawned = std::thread::Builder::new().name("pc-second-queue".into()).spawn(|| {
        let Some(live) = LIVE.get() else { return };
        loop {
            std::thread::sleep(std::time::Duration::from_secs(5));
            let indices = AsyncSlots::INDICES as u32 - INDICES.load(Ordering::Relaxed).count_ones();
            let ids = AsyncSlots::COMPUTE as u32 - COMPUTE_IDS.load(Ordering::Relaxed).count_ones();
            // SAFETY: the canaries' places in our block, as written.
            let broken: Vec<String> = (0..live.homes.len())
                .filter(|&i| unsafe { (canary_at(live, i) as *const u64).read_unaligned() } != CANARY)
                .map(|i| format!("title+{:#x}", arrays(live.slots).nth(i).map_or(0, |t| t.rva)))
                .collect();
            let line = format!(
                "async compute: indices {indices} in use (at most {}), compute ids {ids} in use (at most {}), canaries {}, records {} made ({} KiB), {} past {} subresources",
                INDICES_PEAK.load(Ordering::Relaxed),
                COMPUTE_PEAK.load(Ordering::Relaxed),
                if broken.is_empty() { "intact".to_owned() } else { format!("BROKEN at {}", broken.join(", ")) },
                RECORDS[1].load(Ordering::Relaxed),
                RECORDS[0].load(Ordering::Relaxed) / 1024,
                RECORDS[2].load(Ordering::Relaxed),
                most_subresources()
            );
            if broken.is_empty() && RECORDS[2].load(Ordering::Relaxed) == 0 {
                tracing::info!("{line}");
            } else {
                tracing::warn!("{line}");
            }
        }
    });
    if let Err(e) = spawned {
        tracing::warn!("async compute: no watch thread: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// On where somebody asks for it or it takes turns; by itself, once it may be, on the cards it was measured for alone.
    #[test]
    fn it_is_on_where_it_is_asked_for_or_was_measured() {
        let big = Some((NVIDIA, 11_994));
        assert_eq!([None, Some("auto"), Some("")].map(|said| decide(said, false, false, big, false, false)), [Why::Unmeasured; 3]);
        for (turns, by_itself) in [(false, false), (true, false), (false, true), (true, true)] {
            let of = |said| decide(Some(said), turns, by_itself, None, true, true).on();
            assert!(of(" On ") && of("1") && !of("0") && !of("off"));
        }
        assert_eq!([None, Some("auto")].map(|said| decide(said, true, false, None, true, true)), [Why::Turns; 2]);
        // By itself.
        let of = |card, wine, lost| decide(None, false, true, card, wine, lost);
        assert_eq!([of(big, false, false), of(Some((NVIDIA, 10_053)), false, false)], [Why::Card(true); 2]);
        for card in [Some((NVIDIA, 8_188)), Some((0x1002, 16_384)), Some((0x8086, 16_384)), None] {
            assert!(!of(card, false, false).on(), "{card:?}");
        }
        assert!(!of(big, true, false).on() && !of(big, false, true).on());
        assert!(Why::Turns.on() && !Why::Unmeasured.on());
    }

    /// What may go to a compute queue goes and comes back whole, and what the title allows meanwhile is not lost.
    #[test]
    fn passes_that_were_held_back_come_back() {
        let held = AtomicU32::new(0);
        assert_eq!(allowed_next(0xDE4F, &held, true), 0xDE4F);
        assert_eq!(allowed_next(0xDE4F, &held, false), 0);
        assert_eq!(allowed_next(0, &held, false), 0);
        assert_eq!(allowed_next(0x20, &held, false), 0);
        assert_eq!(allowed_next(0, &held, true), 0xDE6F);
        assert_eq!(allowed_next(0xDE6F, &held, true), 0xDE6F);
    }

    /// The variables that function names are the ones used here.
    #[test]
    fn the_code_names_these_places() {
        let word = |at: usize| i32::from_le_bytes(TAKES_OVER_CODE[at..at + 4].try_into().unwrap()) as isize;
        let of = |at: usize, end: usize| (TAKES_OVER + end) as isize + word(at);
        assert_eq!([of(4, 9), of(13, 17), of(19, 23)], [THERE, ALLOWED, GO].map(|v| v as isize));
    }

    /// Without it a row of a state record is the title's own.
    #[test]
    fn a_state_record_is_the_titles_without_it() {
        assert_eq!((kept(), row_bytes()), (false, 0x60));
        assert_eq!(8 * AsyncSlots::INDICES, 0x90);
    }

    /// The lowest free bit first, a given bit free again, none left is
    /// `None` (the caller stops the process), the peak kept.
    #[test]
    fn indices_are_taken_lowest_first_and_given_back() {
        let (free, peak) = (AtomicU32::new((1 << 18) - 1), AtomicU32::new(0));
        let taken: Vec<u32> = (0..18).map(|_| take_lowest(&free, &peak, 18).unwrap()).collect();
        assert_eq!(taken, (0..18).collect::<Vec<_>>());
        assert_eq!(take_lowest(&free, &peak, 18), None);
        assert_eq!(peak.load(Ordering::Relaxed), 18);
        give(&free, 7, 18);
        give(&free, 3, 18);
        // Out of range (the title's 0x80808080, an id below 5): ignored.
        give(&free, 0x80, 18);
        assert_eq!(take_lowest(&free, &peak, 18), Some(3));
        assert_eq!(take_lowest(&free, &peak, 18), Some(7));
        assert_eq!(take_lowest(&free, &peak, 18), None);
    }

    /// The size stub fits a stub's room and holds the record's size and the
    /// counters' address where its instructions take them.
    #[test]
    fn the_size_stub_is_the_records_size() {
        let stub = size_stub(0x1122_3344_5566_7788);
        assert!(stub.len() <= 48, "{}", stub.len());
        assert_eq!(stub[..2], [0x69, 0xDF]);
        assert_eq!(u32::from_le_bytes(stub[2..6].try_into().unwrap()), 144);
        assert_eq!(u32::from_le_bytes(stub[8..12].try_into().unwrap()) as usize, AsyncSlots::record_size(0));
        assert_eq!(u64::from_le_bytes(stub[14..22].try_into().unwrap()), 0x1122_3344_5566_7788);
        assert_eq!(u32::from_le_bytes(stub[33..37].try_into().unwrap()), 453);
        assert_eq!(most_subresources(), 453);
        assert_eq!(*stub.last().unwrap(), 0xC3);
        // The jump over the rest: `jmp short +21` lands on `mov rdx, rbx`.
        assert_eq!(async_slots(crate::title::BUILD).map(|a| a.record_size[1].old.len()), Some(23));
    }

    /// A record of `count` subresources as it is laid out here, with
    /// index `index`'s epoch set to a mark through the place's routine,
    /// then read back through the other: the build's epochs at +0x50, the
    /// added ones behind the trailer.
    #[test]
    fn the_epoch_routines_read_and_write_where_the_layout_says() {
        for count in [1usize, 2, 7] {
            for index in [0usize, 11, 12, 17] {
                let mut record = vec![0u32; AsyncSlots::record_size(count) / 4 + 1];
                let rec = record.as_mut_ptr() as usize;
                // SAFETY: the count's field of our record.
                unsafe { ((rec + 0x80) as *mut u16).write(count as u16) };
                let mark = 0x5EED_0000 + index as u32;
                let (mut read_a, mut read_b): (u64, u64);
                // SAFETY: the routines touch the record at the epoch's
                // place and nothing else; rbx and rbp are saved around them.
                unsafe {
                    std::arch::asm!(
                        "push rbx",
                        "push rbp",
                        "mov rbp, {i}",
                        "mov esi, {m:e}",
                        "call {store_a}",
                        "call {load_a}",
                        "mov {ra}, rbx",
                        "pop rbp",
                        "pop rbx",
                        i = in(reg) index,
                        m = in(reg) mark,
                        ra = lateout(reg) read_a,
                        store_a = sym xiaohu_native_async_epoch_store_esi,
                        load_a = sym xiaohu_native_async_epoch_load_ebx,
                        in("r13") rec,
                        out("rsi") _,
                    );
                    let at = AsyncSlots::epoch_at(count, index);
                    assert_eq!(((rec + at) as *const u32).read(), mark, "count {count}, index {index}");
                    ((rec + at) as *mut u32).write(mark ^ 0xFFFF);
                    std::arch::asm!(
                        "push rbp",
                        "mov ebp, {m:e}",
                        "call {store_b}",
                        "pop rbp",
                        "call {load_b}",
                        m = in(reg) mark ^ 0xFFFF,
                        store_b = sym xiaohu_native_async_epoch_store_ebp,
                        load_b = sym xiaohu_native_async_epoch_load_r13,
                        in("r14") rec,
                        in("r15") index,
                        lateout("r13") read_b,
                    );
                }
                assert_eq!(read_a as u32, mark);
                assert_eq!(read_b as u32, mark ^ 0xFFFF);
                // Nothing else of the record written.
                let at = AsyncSlots::epoch_at(count, index) / 4;
                assert!(record.iter().enumerate().all(|(k, &w)| k == at || k == 0x80 / 4 || w == 0));
            }
        }
    }
}
