//! Pipelines the driver's compiler crashes on (`docs/PC_RENDER.md`, "Pipelines before play").
//!
//! Such a crash ends the process that compiles, not one pipeline. So that process says in the memory it shares with whoever started it what each of its
//! threads has in hand ([`InHand`]): that memory is still there when the process is not, and costs no write to a disk. Started again, it first makes what
//! was in hand then, one at a time. What it crashes on alone, too, goes on a list on disk ([`Broken`]) and is not compiled any more.
//!
//! With AMD's driver under Windows ([`super::filling::amds_compiler`]) there are three more on it. What the driver refuses at once: it would be asked again by
//! every start ([`Broken::add_refused`]). What it never comes back from: whoever compiles ends itself over that as over a crash ([`Broken::never_ends`]). And
//! what was in hand when the game died in play, which has nobody who looks on: that is in a file which is still there when the process is not
//! ([`Broken::in_play`]). The next start leaves it out for now, and the step before the play after that makes it alone. An end in good order, by whomever,
//! blames nobody ([`nothing_in_hand`]).
//!
//! Nothing is left out "for now" for ever: what fails again when it is tried is on the list for good ([`Broken::was_tried`]).
//!
//! The names on the list are those of [`super::compiled`]: another description or another code of a program is another pipeline. And the list is for one
//! card, driver and build of Direct3D, as what is kept is; with another one it begins anew.
use std::collections::{HashMap, HashSet};
use std::fmt::Display;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering::{Acquire, Relaxed, Release};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicU64};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::Duration;

use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::Memory::{CreateFileMappingW, FILE_MAP_READ, FILE_MAP_WRITE, MEMORY_MAPPED_VIEW_ADDRESS, MapViewOfFile, PAGE_READWRITE, UnmapViewOfFile};
use xiaohu_native_core::Awake;

use super::compiled::{self, HEAD, NAMELESS, Name};

/// The list, in the folder of what is kept. (`apps/start`'s `native/prepare.rs` reads it, too.)
pub(super) const FILE: &str = "broken.txt";
const TITLE: &str = "pipelines this driver's compiler crashes on, for ";
/// Before the programs of one that is left out for now only ([`Broken::add_for_now`]). (`apps/start` looks for the same word.)
const FOR_NOW: &str = "for now: ";
/// Before the programs of one the driver would not make, with its word for that and the build of ours that asked ([`build`]).
const REFUSED: &str = "refused ";
/// Before those of one the driver never came back from.
const ENDLESS: &str = "endless: ";
/// Before those of one that was in hand when the game died.
const IN_PLAY: &str = "in play: ";
/// What is in hand in play ([`Broken::in_play`]).
pub(super) const HAND: &str = "in-hand.bin";
/// So many of the list the log names one by one.
const TOLD: usize = 40;

// ---- The list ----------------------------------------------------------------------------------------------------------------------------

/// See the module.
pub(crate) struct Broken {
    path: PathBuf,
    /// For which card and driver the list is, and the first line, which says so.
    head: [u8; HEAD],
    title: String,
    /// By name, with the programs, for people.
    all: Mutex<HashMap<Name, String>>,
    /// Those left out for now are tried again: they count as if they were not on the list.
    tries: bool,
    /// What the driver compiles now, the one it began with first in front.
    now: Mutex<Vec<(Name, String, Awake)>>,
    /// The same where the next start finds it.
    play: Option<&'static View>,
}

/// Which build of ours this is, by its file. (What the driver refuses may be a fault of ours that the next one does not have. A name says nothing of that.)
fn build() -> u32 {
    static IS: OnceLock<u32> = OnceLock::new();
    *IS.get_or_init(|| {
        let ours = std::env::current_exe().ok().and_then(|exe| std::fs::metadata(exe.parent()?.join("xiaohu_native.dll")).ok());
        let time = ours.as_ref().and_then(|m| m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |t| t.as_nanos());
        compiled::name(compiled::name(NAMELESS, &ours.map_or(0, |m| m.len()).to_le_bytes()), &time.to_le_bytes()) as u32
    })
}

/// How the text of one that was refused ends, by the build that asked.
fn of_build(build: u32) -> String {
    format!(" (build {build:08x})")
}

/// Windows' number for a fault in what somebody said of it: `0x` and eight digits.
fn number(why: &str) -> &str {
    let is = |n: &&str| n.len() == 8 && n.bytes().all(|b| b.is_ascii_hexdigit());
    why.match_indices("0x").find_map(|(at, _)| why.get(at + 2..at + 10).filter(is).and(why.get(at..at + 10))).unwrap_or("without a number")
}

/// The driver compiles a pipeline for as long as this is there.
pub(super) struct Compiling<'a>(&'a Broken, Name);

impl Drop for Compiling<'_> {
    fn drop(&mut self) {
        self.0.over(self.1);
    }
}

impl Broken {
    /// The list of a folder, for the card and driver `head` names ([`super::compiled::card`]). One that is for another is deleted.
    pub(super) fn open(folder: &Path, head: &[u8; HEAD]) -> Broken {
        let title = format!("{TITLE}{}", head.iter().map(|byte| format!("{byte:02x}")).collect::<String>());
        let path = folder.join(FILE);
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        let mut lines = text.lines();
        let all = if lines.next() == Some(&title) {
            // (What another build of ours was refused is asked for once more.)
            let counts = |of: &str| !of.starts_with(REFUSED) || of.ends_with(&of_build(build()));
            lines.filter_map(|line| line.split_once(' ')).filter(|(_, of)| counts(of)).filter_map(|(name, of)| Some((Name::from_str_radix(name, 16).ok()?, of.to_owned()))).collect()
        } else {
            let _ = std::fs::remove_file(&path);
            HashMap::new()
        };
        Broken { path, head: *head, title, all: Mutex::new(all), tries: false, now: Mutex::default(), play: None }
    }

    /// What the game had in hand when it died is left out for now.
    pub(super) fn after_play(self) -> Broken {
        let file = self.path.with_file_name(HAND);
        if file.is_file()
            && let Ok(play) = View::of(&file)
        {
            self.takes(&play);
        }
        self
    }

    /// Writes down what is in hand in a file beside the list, from here on, so that the next start knows it if this process dies. (The file is memory of
    /// ours that Windows writes when it likes, also when we are gone: that costs nothing.) For the game alone.
    pub(super) fn in_play(mut self) -> Broken {
        match View::of(&self.path.with_file_name(HAND)) {
            Ok(play) => {
                self.takes(&play);
                // (For as long as the process lives.)
                let play: &'static View = Box::leak(Box::new(play));
                let _ = IN_THE_GAME.set(play);
                self.play = Some(play);
            }
            Err(why) => tracing::warn!("PC renderer: {HAND}: {why}; if the driver's compiler crashes in play, the next start does not know over what"),
        }
        self
    }

    /// (What another card or driver had in hand says nothing of this one.)
    fn takes(&self, play: &InPlay) {
        let left = play.hand.all_left();
        if !play.is_of(&self.head) {
            play.of.iter().zip(self.head).for_each(|(to, byte)| to.store(byte, Relaxed));
            return;
        }
        let mut found = Vec::new();
        for (name, of) in left {
            if !self.all().contains_key(&name) {
                tracing::warn!("PC renderer: the game died while the driver compiled this pipeline: it is left out for now, and made alone before the next play: {name:032x} {of}");
                found.push((name, format!("{FOR_NOW}{IN_PLAY}{}", of.strip_prefix(IN_PLAY).unwrap_or(&of))));
            }
        }
        if !found.is_empty() {
            let mut all = self.all();
            all.extend(found);
            if let Err(why) = self.write(&all) {
                tracing::warn!("PC renderer: {}: {why}; the start after this one makes them as if nothing had been", self.path.display());
            }
        }
    }

    fn all(&self) -> MutexGuard<'_, HashMap<Name, String>> {
        self.all.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn now(&self) -> MutexGuard<'_, Vec<(Name, String, Awake)>> {
        self.now.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn compiling(&self, name: Name, of: &dyn Display) -> Compiling<'_> {
        super::record::compiles(name, &of.to_string());
        if let Some(play) = self.play.filter(|_| !ENDS.load(Acquire)) {
            play.hand.begins(name, of);
        }
        self.now().push((name, of.to_string(), Awake::now()));
        Compiling(self, name)
    }

    /// The driver is through with it, or nobody waits for that any more. (Said twice it is the same.)
    pub(super) fn over(&self, name: Name) {
        if let Some(play) = self.play {
            play.hand.no_longer(name);
        }
        super::record::compiled(name);
        let mut now = self.now();
        if let Some(at) = now.iter().position(|one| one.0 == name) {
            now.remove(at);
        }
    }

    /// What the driver has been at for the longest time, and how long.
    pub(super) fn longest(&self) -> Option<(Name, String, Duration)> {
        self.now().first().map(|(name, of, since)| (*name, of.clone(), since.elapsed()))
    }

    pub(super) fn has(&self, name: Name) -> bool {
        self.all().get(&name).is_some_and(|of| !(self.tries && of.starts_with(FOR_NOW)))
    }

    /// The pipeline is left out while the game begins again, and tried once more, alone, before the next play: it may not have been to blame.
    pub(super) fn add_for_now(&self, name: Name, of: &str) -> bool {
        self.add(name, &format!("{FOR_NOW}{of}"))
    }

    /// For the process that compiles before play: those left out for now are to be made after all. (Whoever started it knows what it has in hand.)
    pub(super) fn trying(mut self) -> Broken {
        (self.tries, self.play) = (true, None);
        self
    }

    /// The driver says no, with `why`. That counts for this card, driver and build of Direct3D, and for this build of ours.
    pub(super) fn add_refused(&self, name: Name, of: &str, why: &str) -> bool {
        self.add(name, &format!("{REFUSED}{}: {of}{}", number(why), of_build(build())))
    }

    /// It was left out for now already, so this was its second chance.
    pub(super) fn was_tried(&self, name: Name) -> bool {
        self.all().get(&name).is_some_and(|of| of.starts_with(FOR_NOW))
    }

    /// The driver did not come back from it, but while the PC had no memory left: it gets one more chance.
    pub(super) fn endless_for_now(&self, name: Name, of: &str) -> bool {
        self.add_for_now(name, &format!("{ENDLESS}{of}"))
    }

    /// The driver does not come back from it.
    pub(super) fn never_ends(&self, name: Name, of: &str) -> bool {
        self.add(name, &format!("{ENDLESS}{of}"))
    }

    /// Those left out for now, with their programs.
    pub(super) fn for_now(&self) -> Vec<(Name, String)> {
        self.all().iter().filter_map(|(name, of)| Some((*name, of.strip_prefix(FOR_NOW)?.to_owned()))).collect()
    }

    /// One that was left out for now was made, or nobody knows it any more.
    pub(super) fn is_well(&self, name: Name) {
        let mut all = self.all();
        if all.get(&name).is_some_and(|of| of.starts_with(FOR_NOW)) {
            all.remove(&name);
            let _ = self.write(&all);
        }
    }

    /// The pipeline is on the list from now on. (Written whole, beside the old one: there are few.) Whether the next start knows that, too.
    pub(super) fn add(&self, name: Name, of: &str) -> bool {
        super::record::line("broken", super::record::said!("{:032x} {}", name, super::record::listed(of)));
        let mut all = self.all();
        all.insert(name, of.to_owned());
        let written = self.write(&all);
        if let Err(why) = &written {
            tracing::warn!("PC renderer: {}: {why}; the next start tries that pipeline again", self.path.display());
        }
        written.is_ok()
    }

    fn write(&self, all: &HashMap<Name, String>) -> std::io::Result<()> {
        let text = sorted(all).into_iter().fold(format!("{}\n", self.title), |text, line| text + &line + "\n");
        let beside = self.path.with_extension("new");
        std::fs::write(&beside, text).and_then(|()| std::fs::rename(&beside, &self.path))
    }

    /// Names them in the log, if there are any.
    pub(super) fn say(&self) {
        let lines = sorted(&self.all());
        if lines.is_empty() {
            return;
        }
        tracing::warn!("PC renderer: {} pipelines this driver's compiler does not get through with, or refuses, are not compiled ({}); where the program has another form, that runs, and the others are left out:", lines.len(), self.path.display());
        lines.iter().take(TOLD).for_each(|line| tracing::warn!("PC renderer: not compiled: {line}"));
    }
}

fn sorted(all: &HashMap<Name, String>) -> Vec<String> {
    let mut lines: Vec<String> = all.iter().map(|(name, of)| format!("{name:032x} {of}")).collect();
    lines.sort_unstable();
    lines
}

/// Whether the list of a folder has some that are to be tried again before the next play.
pub(super) fn tries_some(folder: &Path) -> bool {
    std::fs::read_to_string(folder.join(FILE)).is_ok_and(|text| text.lines().skip(1).any(|line| line.split_once(' ').is_some_and(|(_, of)| of.starts_with(FOR_NOW))))
}

// ---- What is in hand ---------------------------------------------------------------------------------------------------------------------

const SLOTS: usize = 128;
const NOTHING: u32 = 0;
/// A thread compiles it, beside others.
const AMONG: u32 = 1;
/// It was in hand when the process crashed: it has to be made alone.
const SUSPECT: u32 = 2;
/// It is made now, and nothing else.
const ALONE: u32 = 3;
/// The same, and the PC has no memory left, which is not its doing: a crash now says nothing of it.
const SHORT: u32 = 4;
/// It ended the process so. The rest of this round goes on without it, and the next start tries it again.
const ASIDE: u32 = 5;

#[repr(C)]
struct Slot {
    state: AtomicU32,
    len: AtomicU32,
    name: [AtomicU64; 2],
    text: [AtomicU8; 96],
}

impl Slot {
    fn name(&self) -> Name {
        let [low, high] = [0, 1].map(|i| Name::from(self.name[i].load(Relaxed)));
        high << 64 | low
    }

    fn text(&self) -> String {
        let bytes: Vec<u8> = self.text.iter().take(self.len.load(Relaxed) as usize).map(|b| b.load(Relaxed)).collect();
        String::from_utf8_lossy(&bytes).into_owned()
    }
}

/// The pipelines in hand, in shared memory. (Noughts at first: none.)
#[repr(C)]
pub(super) struct InHand([Slot; SLOTS]);

/// What the game has in hand, as it stands in [`HAND`]: behind the word for which card and driver.
#[repr(C)]
struct InPlay {
    of: [AtomicU8; HEAD],
    hand: InHand,
}

impl InPlay {
    fn is_of(&self, head: &[u8; HEAD]) -> bool {
        self.of.iter().zip(head).all(|(have, byte)| have.load(Relaxed) == *byte)
    }
}

/// The game's own ([`Broken::in_play`]).
static IN_THE_GAME: OnceLock<&'static View> = OnceLock::new();
/// The game ends: nobody writes down any more what he begins with.
static ENDS: AtomicBool = AtomicBool::new(false);

/// The game ends, and not because it crashed: what the driver is at now is not to blame for that.
pub(crate) fn nothing_in_hand() {
    ENDS.store(true, Release);
    if let Some(play) = IN_THE_GAME.get() {
        play.hand.is_empty_now();
    }
}

/// That file as memory of this process.
struct View(*const InPlay);
// SAFETY: a view of memory that is all atomics.
unsafe impl Send for View {}
// SAFETY: as above.
unsafe impl Sync for View {}

impl View {
    /// (Made if it is not there, and as long as it has to be.)
    fn of(path: &Path) -> Result<View, String> {
        use std::os::windows::io::AsRawHandle;
        let bytes = size_of::<InPlay>();
        let file = std::fs::OpenOptions::new().read(true).write(true).create(true).truncate(false).open(path).map_err(|e| e.to_string())?;
        if file.metadata().map_err(|e| e.to_string())?.len() < bytes as u64 {
            file.set_len(bytes as u64).map_err(|e| e.to_string())?;
        }
        // SAFETY: a view of all of it, which stays though both handles go.
        unsafe {
            let memory = CreateFileMappingW(HANDLE(file.as_raw_handle()), None, PAGE_READWRITE, 0, bytes as u32, None).map_err(|e| e.to_string())?;
            let at = MapViewOfFile(memory, FILE_MAP_READ | FILE_MAP_WRITE, 0, 0, bytes).Value;
            let why = windows::core::Error::from_thread();
            let _ = CloseHandle(memory);
            if at.is_null() { Err(why.to_string()) } else { Ok(View(at.cast())) }
        }
    }
}

impl std::ops::Deref for View {
    type Target = InPlay;

    fn deref(&self) -> &InPlay {
        // SAFETY: a view as large as that, there as long as this; whatever its bytes are, they are one.
        unsafe { &*self.0 }
    }
}

impl Drop for View {
    fn drop(&mut self) {
        // SAFETY: the view made in `of`, once.
        let _ = unsafe { UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS { Value: self.0.cast_mut().cast() }) };
    }
}

impl InHand {
    /// A thread begins with a pipeline, called `of`. Its place, for [`Self::ends`]; none is left where more threads are at it than there are places.
    pub(super) fn begins(&self, name: Name, of: &dyn Display) -> Option<usize> {
        // (Whoever crashes while it is only half written has not begun with it.)
        const WRITTEN: u32 = u32::MAX;
        let at = self.0.iter().position(|slot| slot.state.compare_exchange(NOTHING, WRITTEN, Acquire, Relaxed).is_ok())?;
        let slot = &self.0[at];
        [name as u64, (name >> 64) as u64].into_iter().zip(&slot.name).for_each(|(half, to)| to.store(half, Relaxed));
        let text = of.to_string();
        let len = text.bytes().zip(&slot.text).map(|(byte, to)| to.store(byte, Relaxed)).count();
        slot.len.store(len as u32, Relaxed);
        slot.state.store(AMONG, Release);
        Some(at)
    }

    /// A suspect is made now, alone.
    pub(super) fn alone(&self, at: usize) {
        self.0[at].state.store(ALONE, Release);
    }

    /// Whether what is made alone now would be to blame if the process ended at this moment. (Said again and again while it is made.)
    pub(super) fn blames(&self, it: bool) {
        let (from, to) = if it { (SHORT, ALONE) } else { (ALONE, SHORT) };
        for slot in &self.0 {
            let _ = slot.state.compare_exchange(from, to, Release, Relaxed);
        }
    }

    /// Those that would be left aside if the process ended now, with their programs.
    pub(super) fn not_blamed(&self) -> Vec<(Name, String)> {
        self.0.iter().filter(|slot| slot.state.load(Acquire) == SHORT).map(|slot| (slot.name(), slot.text())).collect()
    }

    /// This round goes on without a suspect: there is no memory to try it with.
    pub(super) fn put_aside(&self, at: usize) {
        self.0[at].state.store(ASIDE, Release);
    }

    /// Those this round goes on without.
    pub(super) fn aside(&self) -> HashSet<Name> {
        self.0.iter().filter(|slot| slot.state.load(Acquire) == ASIDE).map(Slot::name).collect()
    }

    pub(super) fn ends(&self, at: usize) {
        self.0[at].state.store(NOTHING, Release);
    }

    /// The same by its name: one place of those that have it.
    fn no_longer(&self, name: Name) {
        if let Some(at) = self.0.iter().position(|slot| slot.state.load(Acquire) == AMONG && slot.name() == name) {
            self.ends(at);
        }
    }

    /// All that was in hand, each once, and nothing is any more.
    fn all_left(&self) -> HashMap<Name, String> {
        self.0.iter().filter(|slot| slot.state.swap(NOTHING, Acquire) == AMONG).map(|slot| (slot.name(), slot.text())).collect()
    }

    fn is_empty_now(&self) {
        self.0.iter().for_each(|slot| slot.state.store(NOTHING, Release));
    }

    /// What the driver is at now: the places and names, and whether that one is made alone.
    pub(super) fn at_work(&self) -> Vec<(usize, Name, bool)> {
        let is = |(at, slot): (usize, &Slot)| {
            let state = slot.state.load(Acquire);
            matches!(state, AMONG | ALONE | SHORT).then(|| (at, slot.name(), state != AMONG))
        };
        self.0.iter().enumerate().filter_map(is).collect()
    }

    /// For a process that begins: what the one before it had in hand when it crashed. First what it crashed on alone (`found` gets that before it is
    /// forgotten here), then the suspects, with their places.
    pub(super) fn left(&self, found: &mut dyn FnMut(Name, &str)) -> HashMap<Name, usize> {
        let mut suspects = HashMap::new();
        for (at, slot) in self.0.iter().enumerate() {
            match slot.state.load(Acquire) {
                NOTHING | ASIDE => {}
                SHORT => slot.state.store(ASIDE, Release),
                ALONE => {
                    found(slot.name(), &slot.text());
                    self.ends(at);
                }
                AMONG | SUSPECT => {
                    slot.state.store(SUSPECT, Release);
                    if let Some(twice) = suspects.insert(slot.name(), at) {
                        self.ends(twice);
                    }
                }
                _ => self.ends(at),
            }
        }
        suspects
    }

    pub(super) fn called(&self, at: usize) -> String {
        self.0[at].text()
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::render::compiled::tests::folder;

    /// Programs' hashes with a comma between them: a process with this crashes when it makes a pipeline of one. Behind one with `?` it does so only as
    /// long as the file [`ONCE`] names is not there, which it makes. Of one with `!` it takes memory instead, until somebody ends it.
    pub(in crate::render) const CRASHES: &str = "XIAOHU_NATIVE_TEST_CRASHES";
    pub(in crate::render) const ONCE: &str = "XIAOHU_NATIVE_TEST_CRASHED";
    /// So many bytes it takes at a time, ten times a second for four seconds.
    pub(in crate::render) const TAKEN: usize = 256 << 20;

    /// Does as a driver whose compiler crashes on a pipeline called `of`.
    pub(in crate::render) fn crash_on_purpose(of: &dyn Display) {
        use windows::Win32::System::Diagnostics::Debug::{SEM_NOGPFAULTERRORBOX, SetErrorMode};
        let Ok(all) = std::env::var(CRASHES) else { return };
        let of = of.to_string();
        if all.split(',').any(|hash| hash.strip_suffix('!').is_some_and(|hash| of.contains(hash))) {
            // (Asked for and not touched.)
            let mut taken = Vec::new();
            for _ in 0..40 {
                taken.push(std::hint::black_box(Vec::<u8>::with_capacity(TAKEN)));
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            return;
        }
        let first = || std::fs::File::create_new(std::env::var(ONCE).expect("a file")).is_ok();
        let crashes = all.split(',').any(|hash| of.contains(hash.trim_end_matches('?')) && (!hash.ends_with('?') || first()));
        if crashes {
            // (So that the others have begun with something, too.)
            std::thread::sleep(std::time::Duration::from_millis(100));
            // SAFETY: none: this is to crash as a driver does. (Without Windows' own report of it.)
            unsafe {
                SetErrorMode(SEM_NOGPFAULTERRORBOX);
                std::ptr::without_provenance_mut::<u32>(8).write_volatile(1);
            }
        }
    }

    #[test]
    fn what_the_driver_is_at_for_longest_is_known() {
        let at = folder("compiling");
        let list = Broken::open(&at, &[1; HEAD]);
        assert!(list.longest().is_none());
        let first = list.compiling(5, &"compute 5");
        std::thread::sleep(Duration::from_millis(60));
        let second = list.compiling(6, &"compute 6");
        let (name, of, since) = list.longest().unwrap();
        assert!((name, &*of) == (5, "compute 5") && since >= Duration::from_millis(20));
        drop(first);
        assert!(list.longest().is_some_and(|(name, _, since)| name == 6 && since < Duration::from_secs(5)));
        drop(second);
        assert!(list.longest().is_none());
        // Where nothing can be written, the next start would not know.
        assert!(!list.add(5, "compute 5"));
        let _ = std::fs::remove_dir_all(&at);
    }

    #[test]
    fn the_list_is_for_one_card_and_driver() {
        let at = folder("broken");
        std::fs::create_dir_all(&at).unwrap();
        let open = |driver| Broken::open(&at, &[driver; HEAD]);
        let list = open(1);
        assert!(!list.has(5) && !at.join(FILE).exists());
        list.add(5, "compute 0000000000000007");
        list.add(Name::MAX, "mesh 0000000000000001 with pixel 0000000000000002");
        assert!(list.has(5) && list.has(Name::MAX) && !list.has(6));
        let list = open(1);
        assert_eq!(sorted(&list.all()), [
            "00000000000000000000000000000005 compute 0000000000000007",
            "ffffffffffffffffffffffffffffffff mesh 0000000000000001 with pixel 0000000000000002",
        ]);
        // Another driver: everything is tried again, and the old list does not come back.
        assert!(!open(2).has(5) && !open(1).has(5));
        std::fs::write(at.join(FILE), "something else\n00000000000000000000000000000005 x\n").unwrap();
        assert!(!open(1).has(5));
        let _ = std::fs::remove_dir_all(&at);
    }

    #[test]
    fn what_was_in_hand_when_the_game_died_is_tried_alone_before_the_next_play() {
        let at = folder("in-play");
        std::fs::create_dir_all(&at).unwrap();
        let open = || Broken::open(&at, &[1; HEAD]);
        let list = open().in_play();
        assert!(!list.has(5) && !at.join(FILE).exists());
        let [first, second, third] = [(5, "compute 5"), (6, "compute 6"), (7, "compute 7")].map(|(name, of)| list.compiling(name, &of));
        drop(second);
        // (Whoever catches a crash says so himself, and the thread it was on never comes back.)
        list.over(7);
        list.over(7);
        // The process dies: nobody drops anything.
        std::mem::forget((first, third));
        let next = open().in_play();
        assert!(next.has(5) && !next.has(6) && !next.has(7) && tries_some(&at));
        assert_eq!(next.for_now(), [(5, "in play: compute 5".to_owned())]);
        // The step before the next play has it after all, and the start behind that finds nothing in hand.
        assert!(!open().trying().has(5));
        open().trying().is_well(5);
        assert!(!open().in_play().has(5) && !tries_some(&at));
        // The step before play learns it, too, and does not write there itself.
        std::mem::forget(open().in_play().compiling(8, &"compute 8"));
        let step = open().after_play().trying();
        assert!(step.was_tried(8) && !step.has(8) && step.play.is_none());
        std::mem::forget(step.compiling(9, &"compute 9"));
        assert!(!open().after_play().has(9));
        let _ = std::fs::remove_dir_all(&at);
    }

    #[test]
    fn what_another_driver_had_in_hand_and_an_end_in_good_order_blame_nobody() {
        let at = folder("in-hand");
        std::fs::create_dir_all(&at).unwrap();
        let open = |driver| Broken::open(&at, &[driver; HEAD]);
        std::mem::forget(open(1).in_play().compiling(5, &"compute 5"));
        // Another driver since. (And the one before does not have it either when it comes back: that was another day.)
        assert!(!open(2).in_play().has(5) && !tries_some(&at) && !open(1).in_play().has(5));
        // The player closes the game while the driver is at something.
        let list = open(1).in_play();
        std::mem::forget(list.compiling(6, &"compute 6"));
        list.play.unwrap().hand.is_empty_now();
        assert!(!open(1).in_play().has(6) && !tries_some(&at));
        // Without the file nobody makes one before play.
        let none = folder("in-hand-none");
        std::fs::create_dir_all(&none).unwrap();
        let _ = Broken::open(&none, &[1; HEAD]).after_play();
        assert!(!none.join(HAND).exists());
        for at in [at, none] {
            let _ = std::fs::remove_dir_all(&at);
        }
    }

    #[test]
    fn what_is_refused_is_on_the_list_for_this_build_of_ours() {
        let at = folder("refused");
        std::fs::create_dir_all(&at).unwrap();
        let open = || Broken::open(&at, &[1; HEAD]);
        let list = open();
        assert!(list.add_refused(5, "compute 5", "the driver refuses it: 0x80070057, wrong") && list.never_ends(6, "compute 6"));
        assert!(open().has(5) && open().has(6) && !tries_some(&at));
        let text = std::fs::read_to_string(at.join(FILE)).unwrap();
        assert!(text.contains(&format!(" refused 0x80070057: compute 5{}\n", of_build(build()))) && text.contains(" endless: compute 6\n"), "{text}");
        std::fs::write(at.join(FILE), text.replace(&of_build(build()), &of_build(!build()))).unwrap();
        assert!(!open().has(5) && open().has(6));
        assert_eq!(["", "0x12", "x 0x887A0005", "0xnothing at all 0x80004005."].map(number), ["without a number", "without a number", "0x887A0005", "0x80004005"]);
        let _ = std::fs::remove_dir_all(&at);
    }

    #[test]
    fn what_is_left_out_for_now_is_tried_before_the_next_play() {
        let at = folder("for-now");
        std::fs::create_dir_all(&at).unwrap();
        let open = || Broken::open(&at, &[1; HEAD]);
        let list = open();
        assert!(!tries_some(&at) && list.add_for_now(5, "compute 5") && list.add(6, "compute 6"));
        assert!(open().has(5) && open().has(6) && tries_some(&at));
        let trying = open().trying();
        assert!(!trying.has(5) && trying.has(6));
        assert_eq!(trying.for_now(), [(5, "compute 5".to_owned())]);
        // It goes well; the other one is not asked about.
        trying.is_well(5);
        trying.is_well(6);
        assert!(!open().has(5) && open().has(6) && !tries_some(&at));
        // It is the one, after all.
        let trying = open().trying();
        assert!(trying.add_for_now(7, "compute 7") && trying.add(7, "compute 7"));
        assert!(trying.has(7) && open().has(7) && !tries_some(&at));
        let _ = std::fs::remove_dir_all(&at);
    }

    #[test]
    fn what_was_in_hand_is_made_alone_and_what_crashes_then_is_found() {
        // SAFETY: atomics, for which noughts will do.
        let hand: Box<InHand> = unsafe { Box::new(std::mem::zeroed()) };
        let left = |found: &mut Vec<(Name, String)>| hand.left(&mut |name, of| found.push((name, of.to_owned())));
        let mut found = Vec::new();
        assert!(left(&mut found).is_empty());
        let big = Name::MAX - 5;
        let places = [(1, "one"), (big, "two"), (3, "three")].map(|(name, of)| hand.begins(name, &of).unwrap());
        hand.ends(places[0]);
        // It crashed with two in hand.
        let suspects = left(&mut found);
        assert_eq!((suspects.len(), suspects[&big], suspects[&3], hand.called(places[1])), (2, places[1], places[2], "two".into()));
        // The first goes well, the other crashes again.
        hand.alone(places[1]);
        hand.ends(places[1]);
        hand.alone(places[2]);
        assert!(found.is_empty() && left(&mut found).is_empty());
        assert_eq!(found, [(3, "three".to_owned())]);
        assert!(left(&mut found).is_empty() && found.len() == 1);
        // It crashes before it comes to a suspect: that stays one.
        hand.begins(9, &"x".repeat(200)).unwrap();
        assert_eq!((left(&mut found).len(), left(&mut found).len(), hand.called(0)), (1, 1, "x".repeat(96)));
        // The PC had no memory left when the process ended over one that was made alone: it is no suspect any more, nobody blames it, and it stays aside.
        hand.ends(0);
        let at = hand.begins(11, &"eleven").unwrap();
        hand.alone(at);
        hand.blames(false);
        assert!(left(&mut found).is_empty() && found.len() == 1 && hand.aside() == HashSet::from([11]));
        assert!(left(&mut found).is_empty() && found.len() == 1 && hand.aside().len() == 1);
        hand.ends(at);
        // One that is not tried at all.
        let at = hand.begins(13, &"thirteen").unwrap();
        hand.put_aside(at);
        assert!(hand.not_blamed().is_empty() && left(&mut found).is_empty() && found.len() == 1 && hand.aside() == HashSet::from([13]));
        hand.ends(at);
        // The process after it sees that there is none, though the one that ended had not: nobody blames it either.
        let at = hand.begins(14, &"fourteen").unwrap();
        hand.alone(at);
        hand.blames(false);
        assert_eq!(hand.not_blamed(), [(14, "fourteen".to_owned())]);
        assert!(left(&mut found).is_empty() && found.len() == 1 && hand.aside() == HashSet::from([14]));
        hand.ends(at);
        // It had enough again before the crash.
        let at = hand.begins(12, &"twelve").unwrap();
        hand.alone(at);
        hand.blames(false);
        hand.blames(true);
        assert!(left(&mut found).is_empty() && found.pop().unwrap().0 == 12 && hand.aside().is_empty());
        hand.begins(9, &"nine").unwrap();
        // More threads than places.
        (1..SLOTS).for_each(|n| assert!(hand.begins(n as Name, &"").is_some()));
        assert!(hand.begins(500, &"").is_none());
    }
}
