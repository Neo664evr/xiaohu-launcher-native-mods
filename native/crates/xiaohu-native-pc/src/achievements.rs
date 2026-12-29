//! The game's trophies (its achievements), kept on this PC, with a notice when one is won.
//!
//! The engine counts how far each of them is and keeps that in a table; what it then sends to the console's online library arrives nowhere here. The
//! one function that puts a new count into the table is looked at on its way in, and only read: the trophy's number and its percent. A thread of its own
//! keeps the highest of each in the file Classic has them in ([`kept`]), and tells the player of those won now ([`desk`]).
//!
//! Off, as with Classic, until the player wants it: `XIAOHU_NATIVE_TROPHIES=1` from the launcher, or the menu's row (`XIAOHU_NATIVE_ACHIEVEMENTS`), which
//! has the last word. The notice: `XIAOHU_NATIVE_TROPHY_NOTICE`, `_SIZE`, `_PLACE`, `_VOLUME`. `XIAOHU_NATIVE_TROPHY_SAMPLE=1` shows a few of them and
//! keeps nothing.
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU8, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use xiaohu_native_loader::callhook::{Regs, hook_entry};

use crate::panels;
use desk::Desk;
use kept::{Kept, Notes, Percents};

mod desk;
mod kept;
pub(crate) mod page;
pub(crate) mod pause;
mod pictures;
mod sound;
/// (The classic version's own file: one place for the numbers.)
#[path = "../../../shared/rarity.rs"]
mod rarity;

/// `(which, its place in the table, flags)`: the place holds the trophy's number and its percent. Eight registers are saved first (what the hook moves);
/// then the function reads the percent, the count and the goal.
const COUNTED: usize = 0x220_C530;
const COUNTED_IS: [u8; 28] = [
    0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x28, 0x44, 0x8B, 0x62, 0x14, 0x44, 0x8B, 0x7A, 0x18, 0x44, 0x8B,
    0x72, 0x1C,
];
const MOVED: usize = 12;
/// Where the engine takes the number out of such a place to send it.
const NUMBER_READ: usize = 0x220_C1AB;
const NUMBER_READ_IS: [u8; 5] = [0x45, 0x8B, 0x44, 0xC6, 0x10];
const NUMBER: u64 = 0x10;
const PERCENT: u64 = 0x14;

/// How many there are, by number from 1 on, and what each is worth.
const WORTH: [u32; 54] = [
    5, 20, 20, 20, 20, 50, 10, 25, 15, 15, 25, 25, 100, 40, 20, 40, 15, 20, 10, 10, 15, 15, 15, 30, 20, 15, 10, 15, 30, 30, 5, 20, 20, 20, 10, 10, 10,
    10, 40, 10, 20, 20, 5, 5, 5, 5, 5, 5, 5, 5, 20, 15, 15, 15,
];
/// Of these the game does not say how they are come by.
const SECRET: std::ops::RangeInclusive<usize> = 46..=49;

/// Xiaohu Native's own texts, by language, named as [`xiaohu_native_core::i18n::language_tag`] names them.
const TEXTS: [(&str, &str); 12] = [
    ("en", include_str!("../../../locales/en.json")),
    ("cs", include_str!("../../../locales/cs.json")),
    ("de", include_str!("../../../locales/de.json")),
    ("es", include_str!("../../../locales/es.json")),
    ("fr", include_str!("../../../locales/fr.json")),
    ("it", include_str!("../../../locales/it.json")),
    ("pl", include_str!("../../../locales/pl.json")),
    ("pt-BR", include_str!("../../../locales/pt-BR.json")),
    ("ru", include_str!("../../../locales/ru.json")),
    ("tr", include_str!("../../../locales/tr.json")),
    ("zh-CN", include_str!("../../../locales/zh-CN.json")),
    ("zh-TW", include_str!("../../../locales/zh-TW.json")),
];

/// Whether there is a trophy of this number. (The engine's table has one more, 1000, for all of them.)
fn is_one(number: u32) -> bool {
    (1..=WORTH.len() as u32).contains(&number)
}

fn worth(number: u32) -> u32 {
    if is_one(number) { WORTH[number as usize - 1] } else { 0 }
}

/// How far one is, as the page shows it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Entry {
    percent: u8,
    /// When it was won (seconds since 1970); nought: not yet, or a save had it before anybody looked.
    got: u64,
}

impl Entry {
    fn won(self) -> bool {
        self.percent == 100
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Progress([Entry; WORTH.len()]);

impl Default for Progress {
    fn default() -> Self {
        Progress([Entry::default(); WORTH.len()])
    }
}

impl Progress {
    fn of(kept: &Kept) -> Progress {
        Progress(std::array::from_fn(|i| {
            let number = i as u32 + 1;
            Entry { percent: kept.percents.get(&number).copied().unwrap_or(0), got: kept.notes.won.get(&number).copied().unwrap_or(0) }
        }))
    }
}

/// The folder of the page's pins and pictures: with Native's other things.
fn folder() -> Option<PathBuf> {
    Some(xiaohu_native_core::config::home()?.join("Achievements"))
}

/// The value of `key` in one of the files of texts, which have one text a line.
fn text_in(all: &str, key: &str) -> Option<String> {
    let name = format!("\"{key}\":");
    let value = all.lines().find_map(|line| line.trim_start().strip_prefix(&name))?;
    let value = value.trim().trim_end_matches(',').strip_prefix('"')?.strip_suffix('"')?;
    let (mut text, mut letters) = (String::new(), value.chars());
    while let Some(c) = letters.next() {
        text.push(match c {
            '\\' => match letters.next()? {
                'n' => '\n',
                't' => '\t',
                'u' => char::from_u32(u32::from_str_radix(&letters.by_ref().take(4).collect::<String>(), 16).ok()?)?,
                other => other,
            },
            c => c,
        });
    }
    Some(text)
}

/// The texts in the player's language: the one named, else that of Windows.
fn texts() -> &'static str {
    static TEXT: OnceLock<&str> = OnceLock::new();
    TEXT.get_or_init(|| {
        let named = std::env::var("XIAOHU_NATIVE_LANGUAGE").ok().filter(|tag| !matches!(tag.trim(), "" | "auto" | "system"));
        let tag = named.unwrap_or_else(|| {
            let mut name = [0; 85];
            // SAFETY: room for a name as long as they get.
            let n = unsafe { windows_sys::Win32::Globalization::GetUserDefaultLocaleName(name.as_mut_ptr(), name.len() as i32) };
            String::from_utf16_lossy(&name[..(n.max(1) - 1) as usize])
        });
        language(&tag)
    })
}

fn language(tag: &str) -> &'static str {
    let known = xiaohu_native_core::i18n::language_tag(tag);
    TEXTS.iter().find(|(name, _)| Some(*name) == known).unwrap_or(&TEXTS[0]).1
}

fn text(key: &str) -> String {
    text_in(texts(), key).or_else(|| text_in(TEXTS[0].1, key)).unwrap_or_else(|| key.to_owned())
}

/// Says on the picture how hard keys press the triggers when one of the player's keys has changed that.
pub(crate) fn tell_of_steps() {
    use xiaohu_native_input::strength;
    strength::on_step(|lt, rt| {
        let line = text("look.strength.note").replace("{0}", &strength::shown(lt)).replace("{1}", &strength::shown(rt));
        panels::notice(text("look.section.key_strength"), line);
    });
}

/// One as a player reads of it.
pub(crate) struct Shown {
    pub(crate) name: String,
    pub(crate) about: String,
    pub(crate) state: String,
}

/// What the thread that keeps them hears.
enum Said {
    /// One of them is at so many percent.
    Count(u32, u8),
    /// The game ends: what is not in the file yet goes there, and then this is answered.
    End(Sender<()>),
}

static ON: OnceLock<Sender<Said>> = OnceLock::new();
/// All of them as the file has them; nothing: they are not kept.
static NOW: Mutex<Option<Kept>> = Mutex::new(None);

/// Whether they are kept in this run.
fn kept() -> bool {
    NOW.lock().unwrap_or_else(PoisonError::into_inner).is_some()
}

fn progress() -> Progress {
    NOW.lock().unwrap_or_else(PoisonError::into_inner).as_ref().map(Progress::of).unwrap_or_default()
}

/// All of them as they are; none if they are not kept.
pub(crate) fn shown() -> Vec<Shown> {
    if !kept() {
        return Vec::new();
    }
    let of = |(i, e): (usize, &Entry)| {
        let about = text(&format!("achievements.{:02}.desc", i + 1));
        Shown {
            name: text(&format!("achievements.{:02}.name", i + 1)),
            about: if SECRET.contains(&(i + 1)) { text("achievements.secret").replace("{0}", &about) } else { about },
            state: match e {
                Entry { percent: 100, .. } => format!("{}, {} G", text("achievements.hub.unlocked_one"), WORTH[i]),
                Entry { percent, .. } => format!("{percent} %, {} G", WORTH[i]),
            },
        }
    };
    progress().0.iter().enumerate().map(of).collect()
}

/// # Safety
/// `regs` are the registers the engine's function was called with.
unsafe extern "C" fn counted(regs: *mut Regs) {
    // SAFETY: by contract; the second argument is the achievement's place, whose percent the function itself reads first of all.
    let (number, percent) = unsafe {
        let place = (*regs).rdx;
        (((place + NUMBER) as *const u32).read(), ((place + PERCENT) as *const u32).read())
    };
    // (Files and panels are not for the engine's thread to wait for.)
    if let (Some((number, percent)), Some(on)) = (news(&PASSED_ON, number, percent), ON.get()) {
        let _ = on.send(Said::Count(number, percent));
    }
}

type PassedOn = [AtomicU8; WORTH.len() + 1];
/// The highest percent of each that went on in this run.
static PASSED_ON: PassedOn = [const { AtomicU8::new(0) }; WORTH.len() + 1];

/// A count worth going on: of one of them, and more than the last one. The engine may say the same again and again.
fn news(passed_on: &PassedOn, number: u32, percent: u32) -> Option<(u32, u8)> {
    if !is_one(number) || !(1..=100).contains(&percent) {
        return None;
    }
    let percent = percent as u8;
    (passed_on[number as usize].fetch_max(percent, Relaxed) < percent).then_some((number, percent))
}

/// What could not be written is tried again after this, and not only when the engine counts the next time.
const TRY_AGAIN: Duration = Duration::from_secs(15);
/// How long somebody else may have the file, while the game runs and when it ends.
const LOCKED: [Duration; 2] = [Duration::from_secs(5), Duration::from_millis(250)];

/// The thread that keeps them. `file`: none to keep nothing. `in_the_way`: what has the screen now, if anything has.
fn keep(file: Option<&Path>, heard: &Receiver<Said>, mut desk: Desk, in_the_way: fn() -> Option<&'static str>) {
    let (mut unsaved, mut words) = (Percents::new(), Notes::default());
    // Not before this again, after a write that failed.
    let mut not_before: Option<Instant> = None;
    loop {
        let again = not_before.map(|at| at.saturating_duration_since(Instant::now()));
        let mut said = match desk.next_look().into_iter().chain(again).min() {
            None => match heard.recv() {
                Ok(said) => Some(said),
                Err(_) => return,
            },
            Some(wait) => match heard.recv_timeout(wait) {
                Ok(said) => Some(said),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => return,
            },
        };
        let mut ends = None;
        while let Some(one) = said {
            match one {
                Said::Count(number, percent) => _ = kept::raise(&mut unsaved, number, percent),
                Said::End(done) => ends = Some(done),
            }
            said = heard.try_recv().ok();
        }
        let notes = if ends.is_some() { desk.ends(Instant::now()) } else { desk.look(Instant::now(), in_the_way) };
        words.taken_over |= notes.taken_over;
        words.won.extend(notes.won);
        let Some(file) = file else {
            unsaved.clear();
            words = Notes::default();
            if let Some(done) = ends {
                let _ = done.send(());
                return;
            }
            continue;
        };
        // Whether what is new is in the file now.
        let write = |unsaved: &mut Percents, words: &mut Notes, desk: &mut Desk, waits: Duration| {
            match kept::save(file, unsaved, words, Instant::now() + waits) {
                Ok(saved) => {
                    for (number, percent) in &saved.raised {
                        tracing::info!("trophies: {number} is at {percent} %");
                    }
                    let shown = NOW.lock().unwrap_or_else(PoisonError::into_inner).replace(saved.kept.clone());
                    if shown != Some(saved.kept) {
                        panels::page_changed();
                    }
                    desk.saved(&saved.raised, saved.was_taken_over, Instant::now());
                    unsaved.clear();
                    *words = Notes::default();
                    true
                }
                Err(e) => {
                    tracing::warn!("trophies: not kept in {}: {e}", file.display());
                    false
                }
            }
        };
        let new = |unsaved: &Percents, words: &Notes| !unsaved.is_empty() || *words != Notes::default();
        if let Some(done) = ends {
            if new(&unsaved, &words) {
                write(&mut unsaved, &mut words, &mut desk, LOCKED[1]);
            }
            // When the last ones were won.
            let last = desk.ends(Instant::now());
            words.won.extend(last.won);
            if new(&unsaved, &words) {
                write(&mut unsaved, &mut words, &mut desk, LOCKED[1]);
            }
            let _ = done.send(());
            return;
        }
        if new(&unsaved, &words) && not_before.is_none_or(|at| Instant::now() >= at) {
            not_before = (!write(&mut unsaved, &mut words, &mut desk, LOCKED[0])).then(|| Instant::now() + TRY_AGAIN);
        }
    }
}

/// What has the screen now, so that no notice goes there.
fn in_the_way() -> Option<&'static str> {
    if panels::open() {
        Some("our menu")
    } else if !crate::render::frames::world_drawn() {
        Some("the game loads")
    } else if crate::script_watch::cutscene_plays() {
        Some("a cutscene")
    } else {
        xiaohu_native_input::in_the_way()
    }
}

/// Before the process ends: what was won goes to disk, for as long as that may take.
pub(crate) fn settle(at_most: Duration) {
    if let Some(on) = ON.get() {
        let (done, ready) = channel();
        if on.send(Said::End(done)).is_ok() {
            let _ = ready.recv_timeout(at_most);
        }
    }
}

/// A switch somebody has set; nothing: nobody has.
fn asked(name: &str) -> Option<bool> {
    std::env::var_os(name).filter(|v| !v.to_string_lossy().trim().is_empty()).map(|_| xiaohu_native_core::switch::on(name))
}

/// The launcher wants them kept. (The menu's row has the last word.)
pub(crate) fn wanted_outside() -> bool {
    asked("XIAOHU_NATIVE_TROPHIES") == Some(true)
}

/// Begins to listen, if the player wants that. Without it the game runs as well. `data`: the player's folder, with `settings.ini`.
///
/// # Safety
/// The program of this build ([`crate::title::BUILD`]) is mapped at `base` and nothing of it runs yet.
pub(crate) unsafe fn install(base: usize, data: &Path) {
    let begin = |file: Option<PathBuf>, desk: Desk| {
        let (say, says) = channel();
        let keeps = move || keep(file.as_deref(), &says, desk, in_the_way);
        std::thread::Builder::new().name("pc-trophies".into()).spawn(keeps).map(|_| _ = ON.set(say)).map_err(|e| e.to_string())
    };
    if asked("XIAOHU_NATIVE_TROPHY_SAMPLE") == Some(true) {
        return match begin(None, Desk::sample()) {
            Ok(()) => tracing::info!("trophies: a few notices are shown as a sample (XIAOHU_NATIVE_TROPHY_SAMPLE); nothing is kept"),
            Err(why) => tracing::warn!("trophies: no sample: {why}"),
        };
    }
    if !asked("XIAOHU_NATIVE_ACHIEVEMENTS").unwrap_or_else(wanted_outside) {
        return tracing::info!("trophies: none are kept (XIAOHU_NATIVE_TROPHIES=1 or the menu's row)");
    }
    let file = data.join(kept::FILE);
    let listen = || -> Result<(), String> {
        // SAFETY: by contract; both places lie in that build's code.
        let known = unsafe {
            *((base + COUNTED) as *const [u8; COUNTED_IS.len()]) == COUNTED_IS && *((base + NUMBER_READ) as *const [u8; NUMBER_READ_IS.len()]) == NUMBER_READ_IS
        };
        if !known {
            return Err("the game's code is not as it is known".into());
        }
        // (A file that makes no sense is put aside at the first write, and one that cannot be read now is looked at again then.)
        let now = Kept::read(&file).inspect_err(|e| tracing::warn!("trophies: {}: {e}", file.display())).unwrap_or_default();
        begin(Some(file.clone()), Desk::new(now.notes.taken_over))?;
        // SAFETY: by contract; what is moved are whole instructions that name no place, as was compared just now.
        unsafe { hook_entry(base + COUNTED, &COUNTED_IS[..MOVED], counted) }.map_err(|e| e.to_string())?;
        *NOW.lock().unwrap_or_else(PoisonError::into_inner) = Some(now);
        Ok(())
    };
    match listen() {
        Ok(()) => tracing::info!("trophies: kept in {}", file.display()),
        Err(why) => tracing::warn!("trophies: none are kept: {why}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_higher_count_of_one_of_them_goes_on() {
        let passed: PassedOn = [const { AtomicU8::new(0) }; WORTH.len() + 1];
        assert_eq!(news(&passed, 18, 5), Some((18, 5)));
        assert_eq!(news(&passed, 18, 5), None, "said again");
        assert_eq!(news(&passed, 18, 3), None, "another save, less far");
        assert_eq!(news(&passed, 18, 100), Some((18, 100)));
        for (number, percent) in [(0, 100), (55, 100), (1000, 100), (u32::MAX, 100), (7, 0), (7, 101), (7, u32::MAX)] {
            assert_eq!(news(&passed, number, percent), None, "{number} {percent}");
        }
    }

    #[test]
    fn what_is_moved_are_whole_instructions() {
        // Eight pushes: four with a prefix, four without; then room on the stack.
        assert!(COUNTED_IS[..8].chunks(2).all(|push| push[0] == 0x41 && (0x54..=0x57).contains(&push[1])));
        assert!(COUNTED_IS[8..MOVED].iter().all(|push| (0x50..=0x57).contains(push)));
        assert_eq!(COUNTED_IS[MOVED..MOVED + 4], [0x48, 0x83, 0xEC, 0x28]);
        // The engine reads both numbers from where the hook does.
        assert_eq!((u64::from(COUNTED_IS[19]), u64::from(NUMBER_READ_IS[4])), (PERCENT, NUMBER));
    }

    /// The whole way with a file of its own: what a save had, what is won, and the end.
    #[test]
    fn what_the_game_counts_is_in_the_file_when_it_ends() {
        let data = std::env::temp_dir().join(format!("xiaohu-native-trophies-end-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        let file = data.join(kept::FILE);
        let plays = |counts: &[(u32, u8)], taken_over: bool| {
            let (say, says) = channel();
            let its = file.clone();
            let thread = std::thread::spawn(move || keep(Some(&its), &says, Desk::new(taken_over), || Some("a test")));
            for &(number, percent) in counts {
                say.send(Said::Count(number, percent)).unwrap();
            }
            let (done, ready) = channel();
            say.send(Said::End(done)).unwrap();
            ready.recv_timeout(Duration::from_secs(20)).unwrap();
            thread.join().unwrap();
            Kept::read(&file).unwrap()
        };
        let first = plays(&[(1, 100), (18, 40)], false);
        assert_eq!((first.percents, first.notes), (Percents::from([(1, 100), (18, 40)]), Notes::default()), "a save's, without a time");
        let words = Notes { taken_over: true, ..Default::default() };
        kept::save(&file, &Percents::new(), &words, Instant::now() + Duration::from_secs(5)).unwrap();
        let second = plays(&[(18, 100), (20, 5)], true);
        assert_eq!(second.percents, Percents::from([(1, 100), (18, 100), (20, 5)]));
        assert!(second.notes.taken_over && second.notes.won.keys().eq(&[18]));
        let shown = Progress::of(&second);
        assert!(shown.0[0].won() && shown.0[0].got == 0 && shown.0[17].won() && shown.0[17].got > 0 && !shown.0[19].won());
        std::fs::remove_dir_all(&data).unwrap();
    }

    #[test]
    fn every_one_has_its_texts_in_every_language() {
        assert_eq!(WORTH.iter().sum::<u32>(), 1000);
        for (tag, all) in TEXTS {
            for key in (1..=WORTH.len()).flat_map(|n| [format!("achievements.{n:02}.name"), format!("achievements.{n:02}.desc")]) {
                assert!(text_in(all, &key).is_some_and(|t| !t.is_empty()), "{tag}: {key}");
            }
            for key in ["achievements.unlocked", "achievements.unlocked.line", "achievements.title", "achievements.hub.unlocked_one", "achievements.secret"] {
                assert!(text_in(all, key).is_some(), "{tag}: {key}");
            }
            for key in ["rare", "share", "sort", "rarest", "common"] {
                assert!(text_in(all, &format!("achievements.hub.{key}")).is_some(), "{tag}: {key}");
            }
        }
        assert!(language("pt-BR") == TEXTS[7].1 && language("xx") == TEXTS[0].1);
        // Every language F1 offers has its texts here, too.
        for (tag, _) in xiaohu_native_core::i18n::languages() {
            assert!(TEXTS.iter().any(|(name, all)| *name == tag && language(tag) == *all), "{tag}");
        }
        for (asked, tag) in [("tr-TR", "tr"), ("zh_CN.UTF-8", "zh-CN"), ("zh-Hans-CN", "zh-CN"), ("zh-HK", "zh-TW"), ("zh-Hant-TW", "zh-TW"), ("de-AT", "de")] {
            assert!(TEXTS.iter().any(|(name, all)| *name == tag && language(asked) == *all), "{asked}");
        }
        assert_eq!(text_in(r#"  "a": "x \"y\" \u00e9\\","#, "a").as_deref(), Some(r#"x "y" é\"#));
    }

    #[test]
    fn number_and_percent_are_read_from_the_place() {
        let place: [u32; 10] = [0, 0, 0, 0, 12, 40, 0, 0, 0, 0];
        let (say, says) = channel();
        ON.set(say).unwrap();
        // SAFETY: plain numbers.
        let mut regs: Regs = unsafe { std::mem::zeroed() };
        regs.rdx = place.as_ptr() as u64;
        // SAFETY: a place as the engine has them.
        unsafe { counted(&mut regs) };
        assert!(matches!(says.try_recv(), Ok(Said::Count(12, 40))));
    }
}
