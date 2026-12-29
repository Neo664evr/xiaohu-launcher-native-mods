//! What is done to give a frame less of the processor's work, part by part, and how one run tells what each is worth.
//!
//! Every part has a switch of its own (`1`, `0`). Without a word it goes by itself where it says so: everywhere, where the game has few processors
//! ([`few`]), or nowhere until somebody has measured it.
//!
//! Most of them can be held off and let go again while the game runs: whoever does such a thing asks [`Part::works`] first, and is right in either form.
//! `XIAOHU_NATIVE_PC_PARTS=<part>[,<part>...][:<frames>]` has up to eleven of them do so in one run, for so many frames at a time (60). That puts them in
//! place too, whatever they do by themselves. No two go together: the turns are the rows of a Plackett-Burman table for twelve runs, each followed by its
//! opposite, so every part is on for half of the frames, and what the game does meanwhile falls on both halves alike. The log says how much shorter the frames
//! are with each, and how sure that is. `nothing` is a part that does nothing: what comes out for it is what the run cannot tell.
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::Duration;

/// When a part is there without a word of the player's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum When {
    Always,
    /// (Nobody just now: what was meant for them waits for a run that shows it.)
    #[allow(dead_code)]
    WithFew,
    Never,
}

/// So many processors or fewer are few: six cores with two threads each.
const FEW: usize = 12;

/// Whether the game has few fast processors, by the PC or by what it is held to. (Beside slow cores the frame's threads are as short of the fast ones. How many
/// threads there are goes by all of them.)
pub(crate) fn few() -> bool {
    static FEWER: OnceLock<bool> = OnceLock::new();
    *FEWER.get_or_init(|| xiaohu_native_core::processors::fast() <= FEW)
}

pub(crate) struct Part {
    word: &'static str,
    switch: &'static str,
    when: When,
    there: AtomicBool,
    held: AtomicBool,
    asked: OnceLock<bool>,
}

impl Part {
    const fn new(word: &'static str, switch: &'static str, when: When) -> Part {
        Part { word, switch, when, there: AtomicBool::new(false), held: AtomicBool::new(false), asked: OnceLock::new() }
    }

    /// Whether it is to be put in place: asked once, by whoever does that.
    pub(crate) fn wanted(&self) -> bool {
        let by_itself = || match self.when {
            When::Always => true,
            When::WithFew => few(),
            When::Never => false,
        };
        let said = std::env::var_os(self.switch).is_some().then(|| xiaohu_native_core::switch::on(self.switch));
        said.unwrap_or_else(|| takes_turns(self.word) || by_itself())
    }

    /// It is in place, and says so.
    pub(crate) fn is_there(&self, what: &str) {
        self.there.store(true, Relaxed);
        tracing::info!("the engine: {what} ({}=0: not)", self.switch);
    }

    /// It is left out: the engine's code is not what it should be, or something else is missing.
    pub(crate) fn is_not(&self, why: &str) {
        tracing::warn!("the engine: without what {} stands for: {why}", self.switch);
    }

    /// Whether it does what it is for just now. (Only for one that is in place.)
    #[inline]
    pub(crate) fn works(&self) -> bool {
        !self.held.load(Relaxed)
    }

    /// Whether it is on just now, for one that is no more than a question in code of our own: with nothing to put in place it is there when somebody asks.
    #[inline]
    pub(crate) fn on(&self) -> bool {
        *self.asked.get_or_init(|| {
            let wanted = self.wanted();
            self.there.store(wanted, Relaxed);
            tracing::info!("the engine: {}: {} ({})", self.word, if wanted { "on" } else { "off" }, self.switch);
            wanted
        }) && self.works()
    }

    /// Whether it is held off now and then in this run.
    pub(crate) fn turns(&self) -> bool {
        takes_turns(self.word)
    }

    /// Whether it was put in place.
    #[inline]
    pub(crate) fn is_in_place(&self) -> bool {
        self.there.load(Relaxed)
    }
}

/// Without ray tracing the scene for the rays rests ([`super::ray_scene`]).
pub(crate) static RAY_REST: Part = Part::new("ray_rest", "XIAOHU_NATIVE_PC_RAY_REST", When::Always);
/// With it, what rays can hit is fetched before the engine goes through it ([`super::ray_ahead`]).
pub(crate) static RAY_AHEAD: Part = Part::new("ray_ahead", "XIAOHU_NATIVE_PC_RAY_AHEAD", When::Never);
/// A worker that is not asleep yet is woken without the system ([`super::bedside`]). Meant for few processors; not by itself until a run has shown it.
pub(crate) static WAKES: Part = Part::new("wakes", "XIAOHU_NATIVE_PC_WAKES", When::Never);
/// Two threads the frame waits for keep their processor ([`super::one_shot`]). Meant for few processors; not by itself until a run has shown it.
pub(crate) static KEEP_YIELD: Part = Part::new("keep_yield", "XIAOHU_NATIVE_PC_KEEP_YIELD", When::Never);
/// Who waits for his turn in a queue lets the others run ([`super::queue_turn`]). Not by itself: measured 28 Dec 2026 together with [`LOCK_LOOP`] on 16
/// threads, the two cost 10 of 71 frames a second in the city, and brought frames over 40 ms.
pub(crate) static QUEUE_TURN: Part = Part::new("queue_turn", "XIAOHU_NATIVE_PC_QUEUE_TURN", When::Never);
/// Between two commands of the engine's it is waited for what the engine says, not for everything (`render/waits.rs`). Not by itself until a run on each
/// kind of card has shown the same pictures: the engine is known to forget waits, and one for everything hides whatever else it forgets.
pub(crate) static EXACT_WAITS: Part = Part::new("exact_waits", "XIAOHU_NATIVE_PC_EXACT_WAITS", When::Never);
/// Between two lists on the graphics queue there is one wait, at the end of the first (`render/recorder.rs`, `begin`).
pub(crate) static ONE_WAIT: Part = Part::new("one_wait", "XIAOHU_NATIVE_PC_ONE_WAIT", When::Always);
/// What changes a texture's layout several times before a command is one barrier for each part (`render/layouts.rs`).
pub(crate) static FEWER_CHANGES: Part = Part::new("fewer_changes", "XIAOHU_NATIVE_PC_FEWER_CHANGES", When::Always);
/// What the engine says is not needed any more of a depth texture is not copied to where shaders write it anew (`render/layouts.rs`, `Tracker::anew`).
/// (Not by itself until a run has shown the same pictures: a copy too few is a hole in the depth.)
pub(crate) static DISCARDS: Part = Part::new("discards", "XIAOHU_NATIVE_PC_DISCARDS", When::Never);
/// Rows go back to the title's memory only for textures whose address it has (`render/asked.rs`).
pub(crate) static ROWS_ASKED: Part = Part::new("rows_asked", "XIAOHU_NATIVE_PC_ROWS_ASKED", When::Never);
/// The title's own compute runs beside its draws ([`super::threads_async`]).
pub(crate) static SECOND_QUEUE: Part = Part::new("second_queue", "XIAOHU_NATIVE_SECOND_QUEUE", When::Never);
/// A second thread makes the driver's calls of long recording jobs (`render/scribe.rs`).
pub(crate) static SCRIBE: Part = Part::new("scribe", "XIAOHU_NATIVE_PC_SCRIBE", When::Never);
/// Big buffers go to the card beside the engine's threads (`render/porter.rs`).
pub(crate) static PORTER: Part = Part::new("porter", "XIAOHU_NATIVE_PC_PORTER", When::Never);
static NOTHING: Part = Part::new("nothing", "XIAOHU_NATIVE_PC_NOTHING", When::Never);

/// Who waits for a lock looks before it reaches ([`super::lock_loop`]). (Bytes that a thread may stand in cannot change while the game runs.) Not by itself,
/// for what [`QUEUE_TURN`] says.
pub(crate) static LOCK_LOOP: Part = Part::new("lock_loop", "XIAOHU_NATIVE_PC_LOCK_LOOP", When::Never);

/// The bounds of the particles' emitters lie in the card's memory and come back (`render/rings.rs`). (Chosen when a buffer is made.)
pub(crate) static RINGS: Part = Part::new("rings", "XIAOHU_NATIVE_PC_RINGS", When::Never);

/// Targets and depth textures are made for the value the engine says it clears them to (`render/textures.rs`). (Most are made once.)
pub(crate) static CLEAR_VALUES: Part = Part::new("clear_values", "XIAOHU_NATIVE_PC_CLEAR_VALUES", When::Always);
/// Short addresses nobody asks for any more go to others when few are left (`render/space.rs`). Not by itself until a run with
/// `XIAOHU_NATIVE_PC_SECONDS_LOW=1000000` has shown the same pictures: without it constants are copied when there are none left.
pub(crate) static SECONDS_BACK: Part = Part::new("seconds_back", "XIAOHU_NATIVE_PC_SECONDS_BACK", When::Never);

/// What the processor does not know of the console's is done without an exception ([`super::console_only`]).
pub(crate) static CONSOLE_ONLY: Part = Part::new("console_only", "XIAOHU_NATIVE_PC_CONSOLE_ONLY", When::Always);

/// Those that can take turns.
static PARTS: [&Part; 14] = [
    &RAY_REST, &RAY_AHEAD, &WAKES, &KEEP_YIELD, &QUEUE_TURN, &SCRIBE, &PORTER, &EXACT_WAITS, &ONE_WAIT, &FEWER_CHANGES, &DISCARDS, &ROWS_ASKED, &SECOND_QUEUE, &NOTHING,
];

// ---------------------------------------------------------------------------
// The turns.
// ---------------------------------------------------------------------------

/// So many parts can take turns in one run, and so many pairs of a row and its opposite there are.
const MOST: usize = 11;
const PAIRS: usize = 12;
const ROW: [bool; MOST] = {
    let (y, n) = (true, false);
    [y, y, n, y, y, y, n, n, n, y, n]
};
/// The frames at the beginning of a turn that do not count: several are under way at once, each still in the form it began with.
const SETTLES: u32 = 12;
/// Longer is no frame but a menu, a film or a loading screen.
const NO_FRAME: Duration = Duration::from_millis(250);

/// Whether part `part` is on in the first half of pair `pair`: the table's row, moved on by one each time, and a last one with none.
const fn on(pair: usize, part: usize) -> bool {
    pair < PAIRS - 1 && ROW[(part + pair * 5) % MOST]
}

/// What was asked for: the words, and how many frames a turn has.
#[derive(Debug, PartialEq)]
struct Asked<'a> {
    words: Vec<&'a str>,
    frames: u32,
}

fn asked(text: &str) -> Option<Asked<'_>> {
    let (words, frames) = text.split_once(':').map_or((text, Ok(60)), |(words, frames)| (words, frames.trim().parse()));
    let words: Vec<_> = words.split(',').map(str::trim).filter(|word| !word.is_empty()).collect();
    let frames = frames.ok().filter(|n| (2 * SETTLES..=6000).contains(n))?;
    let twice = words.iter().enumerate().any(|(n, word)| words[..n].contains(word));
    (!words.is_empty() && words.len() <= MOST && !twice).then_some(Asked { words, frames })
}

/// Those that take turns, and how long each of these is.
fn those() -> &'static (Vec<&'static Part>, u32) {
    static THOSE: OnceLock<(Vec<&'static Part>, u32)> = OnceLock::new();
    THOSE.get_or_init(|| {
        let Ok(text) = std::env::var("XIAOHU_NATIVE_PC_PARTS") else { return (Vec::new(), 0) };
        let find = |word: &&str| PARTS.into_iter().find(|part| part.word == *word);
        match asked(&text).and_then(|a| Some((a.words.iter().map(find).collect::<Option<Vec<_>>>()?, a.frames))) {
            Some(those) => those,
            None => {
                let all: Vec<_> = PARTS.iter().map(|part| part.word).collect();
                tracing::warn!("the engine: XIAOHU_NATIVE_PC_PARTS={text} says nothing: up to {MOST} of {all:?}, with commas between them, and perhaps :<frames>");
                (Vec::new(), 0)
            }
        }
    })
}

fn takes_turns(word: &str) -> bool {
    those().0.iter().any(|part| part.word == word)
}

/// How many frames took so many tenths of a millisecond, with a part and without it.
type Times = [[u32; 2048]; 2];

struct Turns {
    /// The frame, counted from the first one of the world's.
    frame: u32,
    /// Of the turn under way: how many frames count, and how long they took (milliseconds).
    count: u32,
    sum: f64,
    /// Of the pair under way, the first half's mean; none: it had no frame that counts.
    first: Option<f64>,
    /// For each pair of the round under way, by how much its first half was longer than its second.
    pairs: [Option<f64>; PAIRS],
    /// Of all whole rounds: for each part by how many milliseconds the frames were longer with it, added up, and the same squared.
    rounds: u32,
    longer: [[f64; 2]; MOST],
    times: Vec<Times>,
}

/// A frame's place: the pair, whether it is its second half, and which frame of the turn.
fn place(frame: u32, frames: u32) -> (usize, bool, u32) {
    let turn = frame / frames;
    (turn as usize / 2 % PAIRS, turn % 2 == 1, frame % frames)
}

impl Turns {
    fn new(parts: usize) -> Turns {
        Turns { frame: 0, count: 0, sum: 0.0, first: None, pairs: [None; PAIRS], rounds: 0, longer: [[0.0; 2]; MOST], times: vec![[[0; 2048]; 2]; parts] }
    }

    /// Whether part `part` is on in the frame that is under way.
    fn on(&self, part: usize, frames: u32) -> bool {
        let (pair, second, _) = place(self.frame, frames);
        on(pair, part) != second
    }

    /// A frame was shown that took so long, in turns of `frames`.
    fn one(&mut self, took: Duration, frames: u32) {
        let (pair, second, at) = place(self.frame, frames);
        if at >= SETTLES && took < NO_FRAME {
            let ms = took.as_secs_f64() * 1000.0;
            self.count += 1;
            self.sum += ms;
            for part in 0..self.times.len() {
                let on = self.on(part, frames);
                self.times[part][usize::from(on)][((ms * 10.0) as usize).min(2047)] += 1;
            }
        }
        if at + 1 == frames {
            // (A turn that was half a menu says nothing.)
            let mean = (self.count >= (frames - SETTLES) / 2).then(|| self.sum / f64::from(self.count));
            (self.count, self.sum) = (0, 0.0);
            if second {
                self.pairs[pair] = self.first.zip(mean).map(|(first, second)| first - second);
                if pair + 1 == PAIRS {
                    self.round();
                }
            } else {
                self.first = mean;
            }
        }
        self.frame += 1;
    }

    /// All pairs are through: what they say of each part. (Every part is on in the first half of six of the twelve and in the second of the others, and
    /// of each two parts the pairs agree on six: so the others drop out of a part's sum, and so does what a second half is longer for.)
    fn round(&mut self) {
        let pairs = std::mem::replace(&mut self.pairs, [None; PAIRS]);
        if pairs.iter().any(Option::is_none) {
            return;
        }
        self.rounds += 1;
        for part in 0..self.times.len() {
            let longer = pairs.iter().enumerate().map(|(pair, first)| if on(pair, part) { first.unwrap_or(0.0) } else { -first.unwrap_or(0.0) }).sum::<f64>() / PAIRS as f64;
            self.longer[part][0] += longer;
            self.longer[part][1] += longer * longer;
        }
    }

    /// By how much the frames are longer with a part (milliseconds), and how far off that may be, as the rounds differ.
    fn says(&self, part: usize) -> Option<(f64, f64)> {
        let (n, [sum, squares]) = (f64::from(self.rounds), self.longer[part]);
        let mean = sum / n;
        (self.rounds >= 2).then(|| (mean, 2.0 * ((squares / n - mean * mean).max(0.0) / (n - 1.0)).sqrt()))
    }
}

/// So many of a thousand frames took no longer (milliseconds).
fn no_longer(times: &[u32; 2048], of_thousand: u64) -> f64 {
    let all: u64 = times.iter().map(|&n| u64::from(n)).sum();
    let wanted = (all * of_thousand).div_ceil(1000);
    let mut seen = 0;
    let at = times.iter().position(|&n| {
        seen += u64::from(n);
        seen >= wanted
    });
    at.unwrap_or(0) as f64 / 10.0
}

static TURNS: Mutex<Option<Turns>> = Mutex::new(None);

/// A frame of the world's was shown, so long after the one before it. (One thread shows them.)
pub(crate) fn frame(took: Duration) {
    let (parts, frames) = those();
    if parts.is_empty() {
        return;
    }
    let mut turns = TURNS.lock().unwrap_or_else(PoisonError::into_inner);
    let turns = turns.get_or_insert_with(|| {
        let words: Vec<_> = parts.iter().map(|part| if part.there.load(Relaxed) || part.word == NOTHING.word { part.word.to_string() } else { format!("{} (NOT in place)", part.word) }).collect();
        tracing::info!("parts: these take turns of {frames} frames from here on: {}", words.join(", "));
        Turns::new(parts.len())
    });
    turns.one(took, *frames);
    for (n, part) in parts.iter().enumerate() {
        part.held.store(!turns.on(n, *frames), Relaxed);
    }
}

/// What each is worth so far, for the log.
pub(crate) fn lines() -> Vec<String> {
    let (parts, _) = those();
    let turns = TURNS.lock().unwrap_or_else(PoisonError::into_inner);
    let Some(turns) = turns.as_ref() else { return Vec::new() };
    let line = |(n, part): (usize, &&'static Part)| {
        let (longer, error) = turns.says(n)?;
        let [without, with] = &turns.times[n];
        Some(format!(
            "parts: {}: frames {:.2} ms {} with it, give or take {error:.2} ({} rounds); half within {:.1} with it and {:.1} without, 99 of 100 within {:.1} and {:.1}, 999 of 1000 \
             within {:.1} and {:.1}",
            part.word,
            longer.abs(),
            if longer < 0.0 { "shorter" } else { "longer" },
            turns.rounds,
            no_longer(with, 500),
            no_longer(without, 500),
            no_longer(with, 990),
            no_longer(without, 990),
            no_longer(with, 999),
            no_longer(without, 999),
        ))
    };
    parts.iter().enumerate().filter_map(line).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_can_be_asked_for() {
        let of = |words: &[&'static str], frames| Some(Asked { words: words.to_vec(), frames });
        assert_eq!(asked("a"), of(&["a"], 60));
        assert_eq!(asked(" a, b:120"), of(&["a", "b"], 120));
        for not in ["", ":60", "a:", "a:5", "a,a", "a:x", "a,b,c,d,e,f,g,h,i,j,k,l"] {
            assert_eq!(asked(not), None, "{not}");
        }
    }

    #[test]
    fn every_part_has_a_word_and_a_switch_of_its_own() {
        for (n, part) in PARTS.iter().enumerate() {
            assert!(part.switch.starts_with("XIAOHU_NATIVE_") && !part.word.contains([',', ':', ' ']), "{}", part.word);
            assert!(PARTS[..n].iter().all(|other| other.word != part.word && other.switch != part.switch), "{}", part.word);
            assert!(part.works(), "nobody held it off");
        }
    }

    #[test]
    fn what_no_run_has_shown_is_not_there_by_itself() {
        for part in [&WAKES, &KEEP_YIELD, &EXACT_WAITS, &DISCARDS, &ROWS_ASKED, &RINGS, &SECONDS_BACK] {
            assert!(matches!(part.when, When::Never), "{}", part.word);
        }
    }

    /// Measured, and dearer than what they are for.
    #[test]
    fn what_cost_frames_is_not_there_by_itself() {
        for part in [&QUEUE_TURN, &LOCK_LOOP] {
            assert!(matches!(part.when, When::Never), "{}", part.word);
        }
    }

    #[test]
    fn no_two_parts_go_together() {
        for a in 0..MOST {
            assert_eq!((0..PAIRS).filter(|&pair| on(pair, a)).count(), 6, "{a}");
            for b in 0..a {
                assert_eq!((0..PAIRS).filter(|&pair| on(pair, a) == on(pair, b)).count(), 6, "{a} and {b}");
            }
        }
    }

    /// Three parts of which two change something, a game that gets slower all the time, and a menu now and then.
    #[test]
    fn each_parts_share_is_found_in_one_run() {
        const FRAMES: u32 = 40;
        let mut turns = Turns::new(3);
        let mut noise = 7u32;
        for n in 0..FRAMES * 24 * 20 {
            noise = noise.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let on = [0, 1, 2].map(|part| turns.on(part, FRAMES));
            let ms = 20.0 + f64::from(n) * 1e-4 + f64::from(noise >> 16) / 65536.0 - if on[0] { 1.5 } else { 0.0 } + if on[2] { 0.4 } else { 0.0 };
            let took = if n % 5_000 == 4_999 { Duration::from_secs(9) } else { Duration::from_secs_f64(ms / 1000.0) };
            turns.one(took, FRAMES);
        }
        assert_eq!(turns.rounds, 20);
        for (part, is) in [-1.5, 0.0, 0.4].into_iter().enumerate() {
            let (longer, error) = turns.says(part).unwrap();
            assert!((longer - is).abs() < 0.06 && error < 0.06, "{part}: {longer} give or take {error}, and it is {is}");
        }
        // As many frames with it as without.
        for [without, with] in &turns.times {
            let [without, with] = [without, with].map(|times| times.iter().sum::<u32>());
            assert!(without.abs_diff(with) < 20, "{without} {with}");
        }
    }

    #[test]
    fn a_round_with_a_long_menu_in_it_says_nothing() {
        const FRAMES: u32 = 30;
        let mut turns = Turns::new(1);
        for n in 0..FRAMES * 24 * 3 {
            let menu = (100..160).contains(&n);
            turns.one(Duration::from_millis(if menu { 400 } else { 20 }), FRAMES);
        }
        assert_eq!(turns.rounds, 2);
        assert_eq!(no_longer(&turns.times[0][0], 990), 20.0);
    }
}
