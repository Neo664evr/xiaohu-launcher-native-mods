//! AMD's compiler crashes on a pipeline while the game runs, and the game goes on (`docs/PC_RENDER.md`, "Pipelines before play").
//!
//! AMD's driver under Windows reads or writes next to address nought in its compiler (`amdxc64.dll`) over some programs, on some cards and with some
//! versions. Before play that ends a process of ours that only compiles (`broken.rs`); in play it would end the game. It is one of our own threads that is
//! in there then, so nobody else needs it: it is stopped where it is, for good, and never goes back into the driver, whose own books may be half written at
//! that place. Another thread sees to what it had in hand ([`sees_to`]): the pipeline goes on the list of those left out for now, is made from the other
//! form of its program where the pack has one, and else fails, so that no draw waits for it; and a new thread compiles in the place of the one that was
//! lost.
//!
//! What the lost one had locked in the driver stays locked. If another thread does not come back from the driver after that, or too many are lost, the saves
//! are written, the player is told, and the game ends ([`Watch::gives_up`]). It does not begin again by itself: what crashes at every start would have it go round for ever. All of this
//! is as in our classic engine; for AMD's own driver alone.
use std::cell::Cell;
use std::sync::atomic::Ordering::{AcqRel, Acquire, Relaxed, Release};
use std::sync::atomic::{AtomicBool, AtomicUsize};
use std::sync::{Arc, Mutex, Weak, mpsc};
use std::time::Duration;

use windows_sys::Win32::Foundation::{EXCEPTION_ACCESS_VIOLATION, HANDLE};
use windows_sys::Win32::System::Diagnostics::Debug::{AddVectoredExceptionHandler, EXCEPTION_POINTERS};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::{CreateEventW, INFINITE, SetEvent, Sleep, WaitForSingleObject};
use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MB_SETFOREGROUND, MB_TOPMOST, MessageBoxW};
use xiaohu_native_core::Awake;

use super::super::card;
use super::{Broken, Made, NOW, Name, Shared, lock};

/// More threads than ever compile, those in the place of others too.
const PLACES: usize = 32;
/// So many threads may be lost. (Each has some of the driver's memory and may have a lock of its.)
const MOST: usize = 4;
/// A thread has been at one pipeline for so long since another was lost: it waits for what that one had locked. (The longest of 1,043 that players' draws
/// waited for was there after 3.3 s.)
const STANDS: Duration = Duration::from_secs(120);
const LOOK: Duration = Duration::from_secs(5);
/// So long the player has to read why the game ends; then it does.
const READ: Duration = Duration::from_secs(60);
/// So long the saves have before that. (They have more at the end itself: this is for a drive that does not answer.)
const SAVES: Duration = Duration::from_secs(10);
/// So long writing `broken.txt` may take at the end: a drive or lock that does not answer must not keep the game from ending.
const LIST: Duration = Duration::from_secs(2);
/// Below this lies what is reached through an address of nought.
const FIRST_PAGES: usize = 0x1_0000;
/// Where the compiler writes for RX 6000 cards when a table it looks something up in is not there.
const FAR_NOUGHT: usize = 0x2000_000c;

// ---- What the threads have in hand -------------------------------------------------------------------------------------------------------

struct Place {
    /// The thread is at a pipeline.
    at_work: AtomicBool,
    /// How many it has begun with.
    turn: AtomicUsize,
    /// It crashed, and nobody has seen to that yet.
    crashed: AtomicBool,
    /// Whether it wrote, where, and at which place in the driver.
    fault: [AtomicUsize; 3],
    hand: Mutex<Option<Hand>>,
}

struct Hand {
    made: Arc<Made>,
    /// Nobody waits for it (`Queues::at_ahead`).
    ahead: bool,
    /// What it is kept under. (Known when the driver gets it.)
    name: Option<Name>,
}

impl Place {
    const fn new() -> Place {
        Place { at_work: AtomicBool::new(false), turn: AtomicUsize::new(0), crashed: AtomicBool::new(false), fault: [const { AtomicUsize::new(0) }; 3], hand: Mutex::new(None) }
    }
}

static ALL: [Place; PLACES] = [const { Place::new() }; PLACES];
/// How many of them are somebody's.
static TAKEN: AtomicUsize = AtomicUsize::new(0);
/// The driver's compiler in memory: from, to. (To is nought as long as nobody watches.)
static DRIVER: [AtomicUsize; 2] = [const { AtomicUsize::new(0) }; 2];
/// Somebody crashed.
static EVENT: AtomicUsize = AtomicUsize::new(0);
static LOST: AtomicUsize = AtomicUsize::new(0);

thread_local! {
    /// This thread's place. (Nothing is made or freed for it, so a handler may look.)
    static MINE: Cell<usize> = const { Cell::new(usize::MAX) };
}

/// The place of this thread, if there is one left.
fn mine() -> Option<&'static Place> {
    if MINE.get() == usize::MAX {
        MINE.set(TAKEN.fetch_add(1, Relaxed));
    }
    ALL.get(MINE.get())
}

/// This thread is at a pipeline for as long as this is there.
pub(super) struct AtIt(Option<&'static Place>);

impl AtIt {
    pub(super) fn with(made: &Arc<Made>, ahead: bool) -> AtIt {
        // (With no place left it is as if nobody watched.)
        let place = if DRIVER[1].load(Acquire) == 0 { None } else { mine() };
        if let Some(place) = place {
            *lock(&place.hand) = Some(Hand { made: made.clone(), ahead, name: None });
            place.turn.fetch_add(1, Release);
            place.at_work.store(true, Release);
        }
        AtIt(place)
    }
}

impl Drop for AtIt {
    fn drop(&mut self) {
        if let Some(place) = self.0 {
            place.at_work.store(false, Release);
            *lock(&place.hand) = None;
        }
    }
}

/// The driver gets a pipeline from this thread now, and it is kept under this name.
pub(super) fn hands(name: Name) {
    if let Some(place) = ALL.get(MINE.get())
        && let Some(hand) = lock(&place.hand).as_mut()
    {
        hand.name = Some(name);
    }
}

/// Whether a thread stands in the driver for good: nobody may wait for the end of one.
pub(super) fn lost_some() -> bool {
    LOST.load(Acquire) != 0
}

// ---- The crash ---------------------------------------------------------------------------------------------------------------------------

/// Whether this is the crash all of this is for: `writes` (0 or 1; more is something else, as code that may not run) at `at`, by code at `rip`.
fn is_the_drivers(code: i32, writes: usize, at: usize, rip: usize, [from, to]: [usize; 2]) -> bool {
    code == EXCEPTION_ACCESS_VIOLATION && (from..to).contains(&rip) && (writes <= 1 && at < FIRST_PAGES || writes == 1 && at == FAR_NOUGHT)
}

/// Stops the thread that crashed, if it is one of ours at work and this is such a crash. (It may have any lock of the driver's or of the heap's: nothing is
/// taken, made or written down here.)
unsafe extern "system" fn handler(info: *mut EXCEPTION_POINTERS) -> i32 {
    /// Whoever comes next looks at it.
    const NOT_OURS: i32 = 0;
    let Ok(Some(place)) = MINE.try_with(|mine| ALL.get(mine.get())) else { return NOT_OURS };
    // SAFETY: Windows hands in what it dispatches.
    let (record, context) = unsafe { (&*(*info).ExceptionRecord, &*(*info).ContextRecord) };
    let to = DRIVER[1].load(Acquire);
    let from = DRIVER[0].load(Acquire);
    let (writes, at, rip) = (record.ExceptionInformation[0], record.ExceptionInformation[1], context.Rip as usize);
    if record.NumberParameters < 2 || !is_the_drivers(record.ExceptionCode, writes, at, rip, [from, to]) || !place.at_work.swap(false, AcqRel) {
        return NOT_OURS;
    }
    place.fault.iter().zip([writes, at, rip - from]).for_each(|(to, what)| to.store(what, Relaxed));
    LOST.fetch_add(1, AcqRel);
    place.crashed.store(true, Release);
    // SAFETY: an event of ours that stays.
    unsafe { SetEvent(EVENT.load(Acquire) as HANDLE) };
    loop {
        // SAFETY: this thread sleeps, for good.
        unsafe { Sleep(INFINITE) };
    }
}

// ---- Who sees to it ----------------------------------------------------------------------------------------------------------------------

/// `XIAOHU_NATIVE_RADEON_COMPILER_GUARD=0`: such a crash ends the game.
fn is_wanted() -> bool {
    card::radeon().is_some() && !crate::panels::on_wine() && crate::system::ram::on("XIAOHU_NATIVE_RADEON_COMPILER_GUARD")
}

/// Watches over `of`'s threads from now on, where that is wanted.
pub(super) fn watch(of: &Arc<Shared>) {
    if !is_wanted() {
        return;
    }
    // SAFETY: a name that ends; the driver stays as long as there is a device of it.
    let base = unsafe { GetModuleHandleW(windows_sys::core::w!("amdxc64.dll")) } as usize;
    if base == 0 {
        tracing::warn!("PC renderer: AMD's compiler (amdxc64.dll) is not there, so a crash in it would end the game");
        return;
    }
    let weak = Arc::downgrade(of);
    let watches = || std::thread::Builder::new().name("pipelines watch".into()).spawn(move || Watch::new().watches(&weak)).map_err(|e| e.to_string());
    // (The event first: whoever watches waits for it. And the handler last: with nobody to see to it a stopped thread would leave draws waiting.)
    match has_event().and_then(|()| watches()).and_then(|_| begins([base, base + crate::scripthook::image_size(base)])) {
        Ok(()) => tracing::info!("PC renderer: a crash in AMD's compiler costs a pipeline and not the game (XIAOHU_NATIVE_RADEON_COMPILER_GUARD=0: it ends the game)"),
        Err(why) => tracing::warn!("PC renderer: a crash in AMD's compiler would end the game: {why}"),
    }
}

fn has_event() -> Result<(), String> {
    // SAFETY: a plain event, which one wait takes back.
    let event = unsafe { CreateEventW(std::ptr::null(), 0, 0, std::ptr::null()) };
    if event.is_null() {
        return Err(format!("no event: {}", std::io::Error::last_os_error()));
    }
    EVENT.store(event as usize, Release);
    Ok(())
}

/// From now on such a crash in code from `from` to `to` stops the thread.
fn begins([from, to]: [usize; 2]) -> Result<(), String> {
    // SAFETY: the handler is there for as long as the process.
    if unsafe { AddVectoredExceptionHandler(1, Some(handler)) }.is_null() {
        return Err("Windows takes no handler".to_owned());
    }
    DRIVER[0].store(from, Release);
    DRIVER[1].store(to, Release);
    Ok(())
}

/// Waits until somebody crashes, for so long at the most.
fn waits(time: Option<Duration>) {
    // SAFETY: the event stays.
    unsafe { WaitForSingleObject(EVENT.load(Acquire) as HANDLE, time.map_or(INFINITE, |t| t.as_millis() as u32)) };
}

struct Watch {
    /// For each place at which of its pipelines it was at the last look, and how long it has been at that one since somebody was lost.
    stood: [(usize, Duration); PLACES],
    /// All that was lost is on the list.
    listed: bool,
}

impl Watch {
    fn new() -> Watch {
        Watch { stood: [(0, Duration::ZERO); PLACES], listed: true }
    }

    fn watches(mut self, of: &Weak<Shared>) {
        loop {
            let began = Awake::now();
            waits(lost_some().then_some(LOOK));
            let Some(all) = of.upgrade() else { return };
            self.sees_to_all(&all);
            if let Some(why) = self.ends(LOST.load(Acquire), &ALL, began.elapsed()) {
                return self.gives_up(&all, &why);
            }
        }
    }

    fn sees_to_all(&mut self, all: &Arc<Shared>) {
        for place in ALL.iter().filter(|place| place.crashed.swap(false, AcqRel)) {
            self.listed &= sees_to(all, place);
        }
    }

    /// One look, that came after `waited`: why the game cannot go on with this driver, if so. Each thread's own time counts: what the others make
    /// meanwhile, from disk or not, says nothing of one that waits for what a lost one had locked.
    fn ends(&mut self, lost: usize, places: &[Place], waited: Duration) -> Option<String> {
        let mut longest = Duration::ZERO;
        for (place, (turn, stood)) in places.iter().zip(&mut self.stood) {
            let now = place.turn.load(Acquire);
            if lost == 0 || !place.at_work.load(Acquire) || now != *turn {
                (*turn, *stood) = (now, Duration::ZERO);
            } else {
                // (After a longer wait than was asked for the whole process stood, and the compiler with it.)
                *stood += waited.min(LOOK);
            }
            longest = longest.max(*stood);
        }
        if lost > MOST {
            return Some(format!("AMD's compiler crashed {lost} times"));
        }
        (longest >= STANDS).then(|| format!("since AMD's compiler crashed a pipeline has been in hand for {} s", longest.as_secs()))
    }

    /// The game cannot go on with this driver as it is now. What the game handed in to be saved is written first; then the player is told, and it ends as
    /// when they leave it. (The message is another thread's: nobody may see it behind a game that fills the screen. Until it is read, the game runs, and
    /// who crashes meanwhile is seen to as before.)
    fn gives_up(mut self, all: &Arc<Shared>, why: &str) {
        tracing::error!("PC renderer: {why}; the player is told, and the game ends");
        let saved = crate::system::saves_settle(SAVES);
        self.listed &= in_hand_within(all, LIST);
        let text = message(self.listed, saved);
        let (read, is_read) = mpsc::channel();
        let shows = move || {
            let wide = |text: &str| text.encode_utf16().chain([0]).collect::<Vec<u16>>();
            let (text, name) = (wide(&text), wide(crate::panels::brand::NAME));
            // SAFETY: a plain call, with texts that have an end.
            unsafe { MessageBoxW(std::ptr::null_mut(), text.as_ptr(), name.as_ptr(), MB_OK | MB_ICONERROR | MB_TOPMOST | MB_SETFOREGROUND) };
            let _ = read.send(());
        };
        if std::thread::Builder::new().name("pipelines tell".into()).spawn(shows).is_ok() {
            let began = Awake::now();
            while began.elapsed() < READ && is_read.try_recv() == Err(mpsc::TryRecvError::Empty) {
                waits(Some(Duration::from_millis(250)));
                self.sees_to_all(all);
            }
        }
        let _ = in_hand_within(all, LIST);
        crate::system::end_here(why);
    }
}

/// `listed`: the next start leaves out what the compiler crashed on. `saved`: nothing waits to be written any more.
fn message(listed: bool, saved: bool) -> String {
    let save = if saved { "What the game has saved is on disk." } else { "The last save is still being written; the one before it is whole." };
    let next = if listed { "What the driver crashed on is left out the next time you start the game." } else { "It may happen again the next time you start the game." };
    format!("AMD's graphics driver crashed while it prepared shaders, so the game has to end. {save} {next}")
}

/// Runs `work` on a thread of its own and waits at most `time` for its answer: a drive or lock that does not answer must not keep the end.
fn within(time: Duration, work: impl FnOnce() -> bool + Send + 'static) -> bool {
    let (done, is_done) = mpsc::channel();
    let run = move || {
        let _ = done.send(work());
    };
    std::thread::Builder::new().name("pipelines list".into()).spawn(run).is_ok() && is_done.recv_timeout(time) == Ok(true)
}

/// What the others still have in hand goes on the list, with a limit of time.
fn in_hand_within(all: &Arc<Shared>, time: Duration) -> bool {
    let all = Arc::clone(all);
    within(time, move || in_hand(all.broken.get(), &ALL))
}

/// What the others still have in hand goes on the list, too: an end in good order blames nobody, and it may be one of these the driver is never done with.
/// (Before the next play each is tried alone, and whoever only waited is well again then.) Whether the next start leaves all of them out.
fn in_hand(broken: Option<&Broken>, places: &[Place]) -> bool {
    let Some(broken) = broken else { return false };
    let mut listed = true;
    for place in places.iter().filter(|place| place.at_work.load(Acquire)) {
        let hand = lock(&place.hand).as_ref().and_then(|hand| Some((hand.name?, hand.made.clone())));
        if let Some((name, made)) = hand.filter(|(name, _)| !broken.has(*name)) {
            let of = made.recipe.as_ref().map(|recipe| recipe.programs.to_string()).unwrap_or_default();
            tracing::warn!("PC renderer: still in hand: {name:032x} {of}");
            listed &= broken.add_for_now(name, &format!("in play: {of}"));
        }
    }
    listed
}

/// The thread of this place is lost: what it had in hand is seen to, and another one compiles in its stead. Whether the next start leaves that one out.
fn sees_to(all: &Arc<Shared>, place: &Place) -> bool {
    let Some(Hand { made, ahead, name }) = lock(&place.hand).take() else { return true };
    let of = made.recipe.as_ref().map(|recipe| recipe.programs.to_string()).unwrap_or_default();
    let [writes, at, code] = [0, 1, 2].map(|i: usize| place.fault[i].load(Relaxed));
    let did = if writes == 1 { "wrote to" } else { "read from" };
    let crashed = format!("AMD's compiler crashed on {:032x} {of} (0xc0000005 at amdxc64.dll+{code:#x}, {did} {at:#x})", name.unwrap_or_default());
    tracing::error!("PC renderer: {crashed}. That thread is stopped, and the game goes on");
    let of_ours = super::super::record::listed(&of);
    super::super::record::line("crash", super::super::record::said!("AMD's compiler crashed on {:032x} {} (0xc0000005 at {:#x} of its own, {} {:#x})", name.unwrap_or_default(), of_ours, code, did, at));
    let broken = all.broken.get();
    // (Before the next play it is tried once more, alone: that says for sure whether it is this one.)
    let listed = match (broken, name) {
        (Some(broken), Some(name)) => {
            let listed = broken.add_for_now(name, &format!("in play: {of}"));
            broken.over(name);
            listed
        }
        _ => false,
    };
    if ahead {
        lock(&all.queues).at_ahead -= 1;
    }
    // Now that it is on the list the pack may have another form of the program, which is made in its place. (If it was that one that crashed, it would come
    // out under the same name again: that was all there is.)
    let other = made.recipe.as_ref().and_then(|recipe| recipe.code(&all.pack, broken).ok()).is_some_and(|(_, _, other, is)| is && Some(other) != name);
    if other {
        made.asked.store(NOW, Release);
        lock(&all.queues).now.push_front(made);
    } else {
        all.failed.fetch_add(1, AcqRel);
        made.finish(Err(format!("{of}: AMD's compiler crashed on it")));
    }
    let (next, lost) = (all.clone(), LOST.load(Acquire));
    if let Err(why) = std::thread::Builder::new().name(format!("pipelines again {lost}")).spawn(move || next.make_all()) {
        tracing::warn!("PC renderer: no thread for pipelines in the place of the one that was lost: {why}");
    }
    all.work.notify_all();
    listed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_compilers_own_noughts_are_the_drivers() {
        let there = [0x7000_0000, 0x7100_0000];
        let is = |writes, at, rip| is_the_drivers(EXCEPTION_ACCESS_VIOLATION, writes, at, rip, there);
        for (writes, at) in [(0, 0), (1, 0), (0, 0x18), (1, 0xffff), (1, FAR_NOUGHT)] {
            assert!(is(writes, at, 0x7000_0000) && is(writes, at, 0x70ff_ffff), "{writes} at {at:#x}");
            assert!(!is(writes, at, 0x6fff_ffff) && !is(writes, at, 0x7100_0000), "not in the driver");
        }
        // Code that may not run, another place, a read where only writes go astray, and another fault.
        for (writes, at) in [(8, 0), (0, 0x1_0000), (1, 0x1234_5678), (0, FAR_NOUGHT), (2, FAR_NOUGHT)] {
            assert!(!is(writes, at, 0x7000_0000), "{writes} at {at:#x}");
        }
        assert!(!is_the_drivers(0x8000_0003_u32 as i32, 0, 0, 0x7000_0000, there));
        // As long as nobody watches there is no driver.
        assert!(!is_the_drivers(EXCEPTION_ACCESS_VIOLATION, 0, 0, 0, [0, 0]));
    }

    #[test]
    fn a_thread_that_stands_in_the_driver_is_not_waited_for_for_ever() {
        let places = [const { Place::new() }; 3];
        let begins = |place: &Place| {
            place.turn.fetch_add(1, Release);
            place.at_work.store(true, Release);
        };
        let looks = STANDS.as_secs().div_ceil(LOOK.as_secs());
        let mut watch = Watch::new();
        begins(&places[0]);
        // As long as nobody was lost it may take what it takes.
        assert!((0..2 * looks).all(|_| watch.ends(0, &places, LOOK).is_none()));
        // Then its own time counts, though another makes one after the other (from disk, say), and the third does nothing. A look that came late is one look.
        for look in 0..looks - 1 {
            begins(&places[1]);
            assert!(watch.ends(1, &places, if look % 2 == 0 { LOOK } else { 100 * LOOK }).is_none(), "look {look}");
        }
        begins(&places[1]);
        assert!(watch.ends(1, &places, LOOK).is_some_and(|why| why.contains("120 s")));
        // It comes back and has the next in hand: nothing stands.
        begins(&places[0]);
        assert!(watch.ends(1, &places, LOOK).is_none() && watch.ends(1, &places, LOOK).is_none());
        // Too many were lost, whatever the others do.
        assert!(watch.ends(MOST, &places, LOOK).is_none() && watch.ends(MOST + 1, &places, LOOK).is_some());
    }

    /// Whatever the game ends for, what the others have in hand is on the list for the next start.
    #[test]
    fn what_is_in_hand_at_the_end_is_left_out_at_the_next_start() {
        let at = super::super::compiled::tests::folder("parked");
        std::fs::create_dir_all(&at).unwrap();
        let open = || Broken::open(&at, &[1; super::super::compiled::HEAD]);
        let plan = Arc::new(super::super::rootsig::build(&[(super::super::Stage::Quad, &*super::super::QUAD_MASK_BINDINGS)], false).unwrap().plan);
        let has = |name| {
            let place = Place::new();
            let made = Arc::new(Made::new(plan.clone(), None, super::super::Rectangles::No, None, 0));
            *lock(&place.hand) = Some(Hand { made, ahead: false, name });
            place.at_work.store(true, Release);
            place
        };
        let places = [has(Some(5)), has(None), has(Some(6)), has(Some(7)), Place::new()];
        // (Done meanwhile.)
        places[3].at_work.store(false, Release);
        let list = open();
        assert!(in_hand(Some(&list), &places) && !in_hand(None, &places));
        let next = open();
        assert_eq!([5, 6, 7, 0].map(|name| next.has(name)), [true, true, false, false]);
        assert_eq!(next.for_now().len(), 2, "tried once more before the next play");
        // Asked again, only who came since is added.
        *lock(&places[4].hand) = lock(&places[3].hand).take();
        places[4].at_work.store(true, Release);
        assert!(in_hand(Some(&list), &places) && open().for_now().len() == 3);
        let _ = std::fs::remove_dir_all(&at);
    }

    #[test]
    fn the_player_hears_of_the_saves_and_whether_it_can_happen_again() {
        assert!(message(true, true).contains("is on disk") && message(true, true).contains("left out"));
        assert!(message(false, false).contains("still being written") && message(false, false).contains("again"));
    }

    #[test]
    fn listing_what_is_in_hand_does_not_wait_for_ever() {
        assert!(within(Duration::from_secs(5), || true));
        assert!(!within(Duration::from_secs(5), || false));
        let held = Arc::new(Mutex::new(()));
        let mine = held.lock().unwrap();
        let theirs = Arc::clone(&held);
        let began = std::time::Instant::now();
        assert!(!within(Duration::from_millis(50), move || {
            drop(theirs.lock());
            true
        }));
        assert!(began.elapsed() < Duration::from_secs(2));
        drop(mine);
    }

    /// The crash itself, in a thread of this program, with this program for the driver.
    #[test]
    fn a_thread_that_crashes_is_stopped_and_somebody_hears_of_it() {
        // SAFETY: this program's own image.
        let base = unsafe { GetModuleHandleW(std::ptr::null()) } as usize;
        has_event().unwrap();
        begins([base, base + crate::scripthook::image_size(base)]).unwrap();
        let (tell, told) = std::sync::mpsc::channel();
        let crashes = std::thread::spawn(move || {
            let place = mine().expect("a place");
            place.at_work.store(true, Release);
            tell.send(MINE.get()).unwrap();
            // SAFETY: none: nothing is there, which is what this is about. The thread never comes back from it.
            unsafe { std::hint::black_box(0x40 as *mut u32).write_volatile(1) };
        });
        let place = &ALL[told.recv().unwrap()];
        waits(Some(Duration::from_secs(20)));
        let was = (place.crashed.swap(false, AcqRel), place.at_work.load(Acquire), lost_some());
        // (Nobody else in this process is to be taken for one of these.)
        DRIVER[1].store(0, Release);
        LOST.store(0, Release);
        assert_eq!(was, (true, false, true));
        assert_eq!([0, 1].map(|i: usize| place.fault[i].load(Relaxed)), [1, 0x40]);
        assert!(!crashes.is_finished(), "it is stopped, not ended");
    }
}
