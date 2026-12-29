//! What compiling takes of the PC's memory, and an end to it before the PC stands still (`docs/PC_RENDER.md`, "Pipelines before play").
//!
//! A driver's compiler can take memory over a single program until there is none left. Windows then puts away what everybody else has, and nothing on
//! the PC answers any more, for minutes. Nobody can stop a compiler but by ending its process. So the process that compiles looks at itself, and ends as
//! one that crashed does when most of the PC's memory is its own and little is left. Whoever started it goes on from there ([`super::broken`]): what was
//! in hand is made alone, and what does it again alone is left out from then on.
//!
//! In play the same can come from a pipeline that was not made before. How much memory the game itself has says nothing there, so what counts is one
//! program the driver has been at for far longer than any takes, and how much has come since it began ([`guard`]). That pipeline is then left out from
//! the next start on, and the game begins again by itself.
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{OnceLock, Weak};
use std::time::Duration;

use windows::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX};
use windows::Win32::System::Threading::{GetCurrentProcess, GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_HIGHEST};
use super::broken::Broken;
use super::compiled::Name;
use crate::system::{gone, ram};

/// Windows' own error for a process that finds no memory: one of those for which another process goes on.
const NO_MEMORY: u32 = 0xc000_0017;
const LOOK: Duration = Duration::from_millis(100);
/// With less than this to give (memory and page file), Windows soon refuses it to everybody.
const PROMISE: u64 = 2 << 30;
/// This much is a compiler that finds no end, however much the PC has: 4,000 of the engine's pipelines on 14 threads take 1.2 GB at the most.
const ENDLESS: u64 = 16 << 30;

/// In play: how often to look, how long a program takes that the driver is never done with (the longest of 1,043 that players' draws waited for was
/// there after 3.3 s), and how much has to have come meanwhile.
const LOOK_IN_PLAY: Duration = Duration::from_secs(1);
const NEVER_DONE: Duration = Duration::from_secs(60);
const MUCH: u64 = 4 << 30;

/// Before play: with so much free one thread more compiles for every [`EACH`] beyond it (4,000 pipelines on 14 threads take 1.2 GB, all of them 3.2).
const LEFT: u64 = 5 << 29;
const EACH: u64 = 256 << 20;
/// AMD's compiler takes 400 to 600 MB a thread.
const EACH_OF_AMDS: u64 = 600 << 20;

/// Whether the driver's compiler is AMD's own, the one there is under Windows. It takes more memory than NVIDIA's and is known to crash under load.
pub(super) fn amds_compiler() -> bool {
    super::card::radeon().is_some() && !crate::panels::on_wine()
}

/// How many threads compile before play where the player said nothing, of `most` that could. With AMD's compiler 8 at the most, 6 on a PC with 16 GB and 4
/// with less than 12: that many made all of a cold cache on an RX 9000 card without a crash, and more were not seen to. (As our classic engine has it.)
pub(super) fn threads(most: usize) -> usize {
    if amds_compiler() { most.min(of_amds(ram::all())) } else { most }
}

/// The same in play, where the game wants the memory and the processor too.
pub(super) fn threads_in_play(most: usize) -> usize {
    if amds_compiler() { most.min(of_amds_in_play(ram::all())) } else { most }
}

fn of_amds_in_play(all: u64) -> usize {
    if of_amds(all) < 8 { 4 } else { 6 }
}

fn of_amds(all: u64) -> usize {
    const GIB: u64 = 1 << 30;
    match all {
        // (Windows does not say.)
        0 => 6,
        all if all < 12 * GIB => 4,
        all if all <= 16 * GIB + GIB / 2 => 6,
        _ => 8,
    }
}

/// So many threads stand still for want of memory.
static WAIT: AtomicU32 = AtomicU32::new(0);

/// A thread stands still for that from now on, or goes on.
pub(super) fn stands_still(is: bool) {
    if is { WAIT.fetch_add(1, Relaxed) } else { WAIT.fetch_sub(1, Relaxed) };
}

/// How the PC's memory stands, in a few words.
pub(super) fn line() -> String {
    Memory::now().map_or_else(
        || "Windows does not say how much memory there is".to_owned(),
        |now| {
            let [own, free, all, promise] = [now.own, now.free, now.all, now.promise].map(|bytes| bytes >> 20);
            format!("own {own} MiB, {free} of {all} free, Windows can give {promise}, {} threads wait for memory", WAIT.load(Relaxed))
        },
    )
}

/// `XIAOHU_NATIVE_MEMORY_WORKERS=0`: all threads that were asked for compile before play, whatever memory the PC has left.
fn minds_threads() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| ram::on("XIAOHU_NATIVE_MEMORY_WORKERS"))
}

/// `XIAOHU_NATIVE_MEMORY_BLAME=0`: a pipeline the driver does not get through with goes on the list for good also where the PC had no memory left.
pub(super) fn is_fair() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| ram::on("XIAOHU_NATIVE_MEMORY_BLAME"))
}

/// Whether thread number `thread` may begin with a pipeline now, before play.
pub(super) fn has_room(thread: usize) -> bool {
    thread == 0 || !minds_threads() || Memory::now().is_none_or(|now| now.has_room(thread, if amds_compiler() { EACH_OF_AMDS } else { EACH }))
}

/// Whether what the driver refuses now may be for want of memory.
pub(super) fn is_short() -> bool {
    is_fair() && Memory::now().is_some_and(|now| now.is_short())
}

/// Bytes.
#[derive(Clone, Copy, Debug)]
pub(super) struct Memory {
    /// What this process alone has, in the PC's memory or put away.
    pub(super) own: u64,
    /// The PC's, all of it and what is free.
    all: u64,
    free: u64,
    /// What Windows can still give.
    promise: u64,
}

impl Memory {
    pub(super) fn now() -> Option<Memory> {
        let mut own = PROCESS_MEMORY_COUNTERS_EX { cb: size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32, ..Default::default() };
        // SAFETY: a question about this process with a structure that says how large it is.
        unsafe {
            if !K32GetProcessMemoryInfo(GetCurrentProcess(), (&raw mut own).cast::<PROCESS_MEMORY_COUNTERS>(), own.cb).as_bool() {
                return None;
            }
        }
        let pc = ram::now()?;
        Some(Memory { own: own.PrivateUsage as u64, all: pc.all, free: pc.free, promise: pc.promise })
    }

    /// The PC is nearly full, whoever filled it: what the driver refuses or crashes on now says nothing of the pipeline.
    fn is_short(&self) -> bool {
        self.free < self.all / 16 || self.promise < PROMISE
    }

    /// There is too little to be sure that a compiler that crashes had enough: it can take the rest between two looks at it.
    fn is_tight(&self) -> bool {
        self.free.min(self.promise) < LEFT
    }

    /// Whether so many threads may compile at once, where one takes `each`.
    fn has_room(&self, thread: usize, each: u64) -> bool {
        thread == 0 || self.free.min(self.promise) >= LEFT + thread as u64 * each
    }

    /// Whether a pipeline that is made alone, begun when this process had `before`, is not to blame when the process ends now.
    fn is_not_its_fault(&self, before: u64) -> bool {
        (self.is_tight() || self.is_short() || self.is_too_much()) && self.own.saturating_sub(before) < MUCH
    }

    /// This process has far more than it ever needs, or it fills the PC and that is nearly full. (Where others fill it, an end of this one would not
    /// help for long.)
    pub(super) fn is_too_much(&self) -> bool {
        self.own >= ENDLESS || self.own >= self.all / 2 && (self.free < self.all / 8 || self.promise < PROMISE)
    }

    /// So much has come to this process since `before`, over one program, that the PC is nearly full or soon will be.
    fn is_filling(&self, before: u64) -> bool {
        let came = self.own.saturating_sub(before);
        came >= ENDLESS || came >= MUCH && (self.free < self.all / 8 || self.promise < PROMISE)
    }
}

/// What the driver is at in play, and what this process had when it began with that.
#[derive(Default)]
struct Since(Option<(Name, u64)>);

impl Since {
    /// One look: `at` is what the driver has been at for longest ([`Broken::longest`]). Whether that has to end.
    fn looks(&mut self, at: Option<(Name, Duration)>, now: Memory) -> bool {
        let Some((name, long)) = at else {
            self.0 = None;
            return false;
        };
        let before = self.0.filter(|(of, _)| *of == name).map_or(now.own, |(_, before)| before);
        self.0 = Some((name, before));
        long >= NEVER_DONE && now.is_filling(before)
    }
}

/// Looks on for as long as `of` is there. `ends` is called once, when one program fills the PC: with whether the next start will leave it out.
pub(super) fn guard<T: Send + Sync + 'static>(of: Weak<T>, broken: fn(&T) -> Option<&Broken>, ends: fn(bool)) {
    let look = move || {
        let mut since = Since::default();
        loop {
            std::thread::sleep(LOOK_IN_PLAY);
            let Some(all) = of.upgrade() else { return };
            let Some(broken) = broken(&all) else { return };
            let longest = broken.longest();
            let Some(now) = Memory::now() else { continue };
            if !since.looks(longest.as_ref().map(|(name, _, long)| (*name, *long)), now) {
                continue;
            }
            let Some((name, programs, long)) = longest else { continue };
            let [own, all, free] = [now.own, now.all, now.free].map(|bytes| bytes >> 20);
            tracing::error!(
                "PC renderer: the driver's compiler has been at {name:032x} {programs} for {:.0} s and finds no end. This process has {own} MiB of this PC's \
                 {all} by now, {free} are free. The game ends before the PC stands still, and that pipeline is left out when it begins again",
                long.as_secs_f64()
            );
            // (It may have been the rest of the game that grew while a PC without memory took a minute over an ordinary program. So before the next play
            // it is tried once more, alone.)
            return ends(if is_fair() { broken.add_for_now(name, &programs) } else { broken.add(name, &programs) });
        }
    };
    if let Err(why) = std::thread::Builder::new().name("pc-memory".into()).spawn(look) {
        tracing::warn!("PC renderer: nobody looks at what compiling takes of the memory in play: {why}");
    }
}

/// What this process had when it began with the pipeline it makes alone now.
static BEFORE: AtomicU64 = AtomicU64::new(0);

/// A pipeline is made alone from now on.
pub(super) fn begins_alone() {
    BEFORE.store(Memory::now().map_or(0, |now| now.own), Relaxed);
}

/// Whether the pipeline that is made alone now is not to blame when this process ends.
pub(super) fn is_not_its_fault(now: &Memory) -> bool {
    is_fair() && now.is_not_its_fault(BEFORE.load(Relaxed))
}

/// The same as things are at this moment.
pub(super) fn has_it_no_chance() -> bool {
    Memory::now().is_some_and(|now| is_not_its_fault(&now))
}

/// Whether what the driver has crashed on or given up may have been for want of memory: [`Memory::is_tight`].
pub(super) fn is_tight() -> bool {
    is_fair() && Memory::now().is_some_and(|now| now.is_tight())
}

/// Waits until the PC has memory enough for a pipeline that is made alone to be judged by it, for twenty seconds in all of a process's life. `false`: it
/// has none. (With a little it is made all the same, and nobody blames it.)
pub(super) fn waits_for_memory() -> bool {
    const PAUSE: Duration = Duration::from_millis(100);
    static WAITED: AtomicU64 = AtomicU64::new(0);
    while is_tight() {
        if WAITED.fetch_add(PAUSE.as_millis() as u64, Relaxed) >= 20_000 {
            return !is_short();
        }
        std::thread::sleep(PAUSE);
    }
    true
}

/// From now on this process ends when `too_much` says so of its memory.
pub(super) fn watch(too_much: impl Fn(&Memory) -> bool + Send + 'static) {
    let look = move || {
        // SAFETY: this thread. (Its look is short, and has to come through where all others compile.)
        let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST) };
        loop {
            std::thread::sleep(LOOK);
            let Some(now) = Memory::now().filter(|now| too_much(now)) else { continue };
            let [own, all, free, promise] = [now.own, now.all, now.free, now.promise].map(|bytes| bytes >> 20);
            tracing::warn!(
                "PC renderer: the driver's compiler has taken {own} MiB of this PC's {all}, {free} are free and Windows can give {promise}: this process ends \
                 before the PC stands still"
            );
            super::record::ends_here("compiling pipelines took too much memory");
            gone(NO_MEMORY);
        }
    };
    if let Err(why) = std::thread::Builder::new().name("pc-memory".into()).spawn(look) {
        tracing::warn!("PC renderer: nobody looks at what compiling takes of the memory: {why}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_ends_only_where_it_fills_the_pc_itself() {
        const GB: u64 = 1 << 30;
        let too_much = |own, free, promise| Memory { own: own * GB, all: 16 * GB, free: free * GB, promise: promise * GB }.is_too_much();
        assert!(too_much(12, 1, 8) && too_much(8, 1, 8));
        // There is room left, for the PC and in the page file.
        assert!(!too_much(12, 3, 8) && !too_much(9, 2, 2));
        // The page file is as good as full, whatever is free now.
        assert!(too_much(9, 4, 1));
        // Another program has it.
        assert!(!too_much(3, 1, 1) && !too_much(7, 0, 0));
        // A PC with much more is not filled first.
        let large = |own| Memory { own: own * GB, all: 128 * GB, free: 90 * GB, promise: 100 * GB }.is_too_much();
        assert!(large(16) && !large(15));
    }

    #[test]
    fn who_is_made_alone_while_others_fill_the_pc_is_not_to_blame() {
        const GB: u64 = 1 << 30;
        let has = |own, free, promise| Memory { own: own * GB, all: 16 * GB, free: free * GB, promise: promise * GB };
        // Others have it all, or Windows has nothing to give.
        assert!(has(1, 0, 9).is_not_its_fault(0) && has(2, 6, 1).is_not_its_fault(GB));
        // Two gigabytes are gone between two looks: it has the benefit of the doubt.
        assert!(has(1, 2, 9).is_not_its_fault(0) && !has(1, 3, 3).is_not_its_fault(0));
        // There is enough: a crash is the pipeline's.
        assert!(!has(1, 4, 9).is_not_its_fault(0));
        // It took the memory itself.
        assert!(!has(9, 0, 1).is_not_its_fault(GB) && !has(5, 0, 1).is_not_its_fault(GB));
    }

    #[test]
    fn fewer_threads_compile_where_there_is_little() {
        const MB: u64 = 1 << 20;
        let at_work = |free: u64, promise: u64| {
            let has = Memory { own: 0, all: 16 << 30, free: free * MB, promise: promise * MB };
            (0..14).filter(|&n| has.has_room(n, EACH)).count()
        };
        assert_eq!([at_work(9000, 9000), at_work(5888, 9000), at_work(9000, 3584), at_work(2600, 9000), at_work(100, 100)], [14, 14, 5, 1, 1]);
        let of_amds = |free: u64| (0..8).filter(|&n| Memory { own: 0, all: 16 << 30, free: free * MB, promise: free * MB }.has_room(n, EACH_OF_AMDS)).count();
        assert_eq!([of_amds(9000), of_amds(5600), of_amds(2600)], [8, 6, 1]);
    }

    #[test]
    fn amds_compiler_gets_no_more_threads_than_it_was_seen_to_bear() {
        const MB: u64 = 1 << 20;
        // (A PC "with 16 GB" says a little less.)
        assert_eq!([0, 8_000, 11_900, 16_200, 16_384, 32_000, 65_000].map(|mb| of_amds(mb * MB)), [6, 4, 4, 6, 6, 8, 8]);
        assert_eq!([0, 8_000, 16_200, 16_384, 32_000].map(|mb| of_amds_in_play(mb * MB)), [4, 4, 4, 4, 6]);
        // Nobody else's card: as before.
        super::super::card::TEST_RADEON.set(None);
        if super::super::card::radeon().is_none() {
            assert_eq!((threads(14), threads_in_play(8)), (14, 8));
        }
    }

    /// In play: neither a long compile alone nor a game that grows is a reason, and what the game had before does not count.
    #[test]
    fn in_play_only_a_program_without_an_end_that_fills_the_pc_counts() {
        const GB: u64 = 1 << 30;
        let has = |own, free| Memory { own: own * GB, all: 32 * GB, free: free * GB, promise: 20 * GB };
        let at = |name, seconds| Some((name, Duration::from_secs(seconds)));
        let mut since = Since::default();
        assert!(!since.looks(None, has(9, 1)) && !since.looks(at(5, 1), has(10, 20)));
        assert!(!since.looks(at(5, 59), has(25, 1)), "it may still come to an end");
        assert!(!since.looks(at(5, 61), has(13, 1)) && !since.looks(at(5, 61), has(20, 5)));
        assert!(since.looks(at(5, 61), has(14, 3)));
        // Another one has it in front now: what came before that is not its doing.
        assert!(!since.looks(at(6, 61), has(20, 1)) && !since.looks(at(6, 62), has(23, 1)) && since.looks(at(6, 63), has(24, 1)));
        // Nothing is being compiled, and then the first one again.
        assert!(!since.looks(None, has(30, 1)) && !since.looks(at(6, 70), has(30, 1)));
        // On a PC with much more it does not wait until that is full.
        let large = |own| Memory { own: own * GB, all: 128 * GB, free: 90 * GB, promise: 100 * GB };
        let mut since = Since::default();
        assert!(!since.looks(at(7, 1), large(10)) && !since.looks(at(7, 90), large(25)) && since.looks(at(7, 99), large(26)));
    }

    #[test]
    fn it_knows_its_own() {
        let before = Memory::now().unwrap();
        assert!(before.own > 0 && before.free <= before.all && before.all > 0 && before.promise > 0);
        // (Asked for and not touched: that counts, and costs the PC nothing.)
        let more = std::hint::black_box(Vec::<u8>::with_capacity(512 << 20));
        assert!(Memory::now().unwrap().own >= before.own + (256 << 20));
        drop(more);
    }
}
