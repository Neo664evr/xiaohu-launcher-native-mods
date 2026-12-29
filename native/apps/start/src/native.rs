//! The game as a Windows program of its own: made of the player's own copy of the game, and started.
//!
//! All of it lies in the folder `native` beside `xiaohu-native.exe`:
//!
//! - `xiaohu_native.dll` and `xiaohu-native-maker.exe` come with the package and lie there from the start ([`parts`]); Microsoft's
//!   `D3D12\D3D12Core.dll` is put there from the package's own;
//! - `render.pack` is made there once from the game's files ([`making`]);
//! - `render.raw.pack` is made there for players who want raw reflections (`rr_raw`), beside the other, which stays as it is ([`raw`]);
//! - `render.more.pack` is made there of programs the game asked for that its own files do not have, as mods bring them ([`more`]);
//! - `render.pipelines`, the list of the engine's pipelines, is no part of the game's files: only the game having run says it. It is joined of what the
//!   engine created here and what Classic wrote down ([`making::list`], `XIAOHU_NATIVE_LISTS`). Without any, only what needs no list is made before
//!   play ([`prepare`]), and the rest once the first session is over;
//! - `nxiaohu.exe` in that folder, the game's program, is made by the maker at every start that finds another version of it. It is the player's
//!   own game file and is in no package;
//! - what this card's driver makes of the pipelines goes into the cache folder before the first play ([`prepare`]).
//!
//! Nothing of this can be put there while an earlier game has not ended. Where any of it cannot be, the game does not start, and the reason is said.

mod card;
mod files;
mod label;
mod making;
mod parts;
mod prepare;
mod programs;

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use xiaohu_native_core::Awake;

use crate::Console;
use crate::steps::{self, Course};

/// The build of the game this is for: the BLAKE3 of its executable (the engine's `title::BUILD`).
const BUILD: &str = "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93";
/// Its file.
const GAME: &str = "game_scarlett_master.exe";
/// The game's number, which its folder in the data folder has for a name (the engine's `title::ID`).
const TITLE: &str = "7952987A";
/// The program made. (NVIDIA's driver counts every name that begins with an x to an entry of its own, for "x*metrolog.exe", which nobody may change: the
/// room for the game's programs stayed at 512 MiB there, with which the driver has been seen to end the game. This name is in no entry, so it can have one.)
const PROGRAM: &str = "nxiaohu.exe";
/// What the program's log says once all of ours is in place, and how long a start may take to get there.
const BEGINS: &str = "everything is in place; the game begins";
const START: Duration = Duration::from_secs(90);
/// Where the program's log is, in its folder, if it could not be made where we want it (`crates/xiaohu-native-core/src/logging.rs`).
const LOG_BESIDE: &str = "logs/native.log";
/// How long converting what mods brought may take. (It is seconds.)
const PATIENCE_FOR_MODS: Duration = Duration::from_secs(180);
/// Behind it, or without a log, the program is watched for so long.
const WATCHED: Duration = Duration::from_secs(10);

/// Everything a start goes by.
struct Place {
    game: PathBuf,
    /// The folder `native`, and the game's program in it.
    folder: PathBuf,
    program: PathBuf,
    config: xiaohu_native_core::Config,
    settings: PathBuf,
    /// The first part of the names of this start's logs.
    logs: Option<PathBuf>,
}

impl Place {
    fn of(game: &Path) -> Result<Place> {
        let beside = std::env::current_exe().ok().and_then(|exe| Some(exe.parent()?.to_owned())).context("this program's folder")?;
        let folder = beside.join("native");
        let config = xiaohu_native_core::Config::load()?;
        // (It runs in that folder, where the way to the game from here leads elsewhere.)
        let game = std::path::absolute(game).unwrap_or_else(|_| game.to_owned());
        let settings = config.data_subdir(TITLE)?.join("settings.ini");
        // (`host::setting` asks it where that file says nothing.)
        xiaohu_native_core::classic::begin();
        Ok(Place { game, program: folder.join(PROGRAM), folder, settings, config, logs: crate::host::home().and_then(|home| crate::host::logs(&home)) })
    }

    fn log(&self, what: &str) -> Option<PathBuf> {
        let first = self.logs.as_ref()?;
        Some(first.with_file_name(format!("{}-{what}.log", first.file_name()?.to_string_lossy())))
    }

    /// The switches of ours that every process of the game's program has.
    fn around(&self, run: &mut Command, made_for: &str) -> Result<()> {
        run.current_dir(&self.folder)
            .env("XIAOHU_NATIVE_GAME_DIR", self.game.parent().context("the game's folder")?)
            .env("XIAOHU_NATIVE_DATA_DIR", &self.config.data_dir)
            .env("XIAOHU_NATIVE_CACHE_DIR", &self.config.cache_dir);
        // (The settings' benchmark starts the game again with a copy of the saves: the player's keys and logs stay where they are.)
        if let Some(home) = crate::host::home() {
            run.env("XIAOHU_NATIVE_HOME", home);
        }
        // (Classic's settings, which it only reads: from where they are for this program.)
        let (ini, lines) = xiaohu_native_core::classic::found();
        for (name, file) in [(xiaohu_native_core::classic::INI, ini), (xiaohu_native_core::classic::LINES, lines)] {
            if let Some(file) = file {
                run.env(name, std::path::absolute(&file).unwrap_or(file));
            }
        }
        // (It may start itself again with raw reflections turned on, and has them made by us then.)
        if let Some(by) = std::env::current_exe().ok().and_then(|own| raw_by(&own, &self.game, made_for)) {
            run.env(RAW_BY, by);
        }
        Ok(())
    }

    /// The lists of pipelines there are, ours first.
    fn lists(&self) -> Vec<PathBuf> {
        let mut all = crate::pipeline_list::lists_in(&self.config.cache_dir.join("pipelines"));
        let others = std::env::var_os("XIAOHU_NATIVE_LISTS").unwrap_or_default();
        for folder in folders(&others).into_iter().filter(|folder| folder.is_absolute()) {
            all.extend(crate::pipeline_list::lists_in(&folder).into_iter().filter(|list| list.is_file()));
        }
        all
    }
}

/// The folders in a variable, a `;` between them. (One alone may have that sign in its own name: a user's may.)
fn folders(said: &std::ffi::OsStr) -> Vec<PathBuf> {
    if Path::new(said).is_dir() { vec![said.into()] } else { std::env::split_paths(said).collect() }
}

/// Held by the start that makes things ready, until the game has begun.
const STARTS: &str = "starting.lock";

/// Two starts at once would write the same files over each other. `None`: such a file cannot be here, and nobody is kept from anything for that.
fn only_start(folder: &Path, wait: Duration) -> Result<Option<std::fs::File>> {
    use std::os::windows::fs::OpenOptionsExt;
    const SHARING_VIOLATION: i32 = 32;
    let open = || std::fs::OpenOptions::new().write(true).create(true).truncate(false).share_mode(0).open(folder.join(STARTS));
    match xiaohu_native_core::patience::Patience::of(wait).with(open) {
        Ok(file) => Ok(Some(file)),
        Err(e) if e.raw_os_error() == Some(SHARING_VIOLATION) => bail!("Native is being made ready or started already, in another window: wait until that is done, or close it"),
        Err(_) => Ok(None),
    }
}

/// What came of making everything ready.
struct Ready {
    /// The game's build and the kind of card everything is made for.
    made_for: String,
    job: prepare::Job,
    /// Why not every pipeline was made, for the game's log. Empty: what needs no list is.
    later: Option<String>,
}

/// Makes what is missing and starts nothing.
pub(crate) fn setup(game: &Path) -> Result<()> {
    let place = Place::of(game)?;
    if in_the_way(&place.program)? {
        bail!("the game is still running; close it first");
    }
    let _alone = only_start(&place.folder, Duration::from_secs(5))?;
    prepare::stop_later(&place.folder);
    prepare::forget_look(&place.folder);
    let ready = ready(&place)?;
    if let Some(why) = &ready.later {
        ready.job.looked(why);
    }
    println!("{}", steps::DONE);
    Ok(())
}

/// Makes what is missing and starts the game. Two games would write over each other's saves, so where one runs already nothing is done.
pub(crate) fn run(game: &Path, console: Option<Console>) -> Result<()> {
    let place = Place::of(game)?;
    // (Closed a moment ago, it is still there for a little.)
    if in_the_way(&place.program)? {
        println!("native         the game is running already");
        return Ok(());
    }
    let _alone = only_start(&place.folder, Duration::from_secs(5))?;
    // (What goes on behind the last game would take the card and the processor from this one.)
    prepare::stop_later(&place.folder);
    let ready = ready(&place)?;
    let mut run = Command::new(&place.program);
    place.around(&mut run, &ready.made_for)?;
    if let Some(console) = console {
        run.env("XIAOHU_NATIVE_CONSOLE", console.name());
    }
    if let Some(why) = &ready.later
        && std::env::var_os("XIAOHU_NATIVE_PC_RENDER_PREPARE").is_none()
    {
        // (It would open a window of its own for it. The game's log says why.)
        let why = if why.is_empty() { "what needs no list was made" } else { why.as_str() };
        run.env("XIAOHU_NATIVE_PC_RENDER_PREPARE", format!("later: {}", why.replace('\0', " ")));
    }
    let log = place.log("game");
    if let Some(log) = &log {
        run.env("XIAOHU_NATIVE_LOG_FILE", log);
        println!("log            {}", log.display());
    }
    // (Not our pipes: they end with this process.)
    run.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    // (What an earlier one left there is not this one's.)
    let _ = std::fs::remove_file(place.folder.join(LOG_BESIDE));
    let running = run.spawn().with_context(|| format!("starting {}", place.program.display()))?;
    println!("native         {}", place.program.display());
    watch(running, log.as_deref(), &place.folder)?;
    if ready.later.is_some() {
        let mut other = ready.job.command("native-later")?;
        place.around(&mut other, &ready.made_for)?;
        if let Some(chosen) = card::chosen(&place.settings) {
            other.env(card::CHOSEN_BY, chosen);
        }
        match prepare::alone(&mut other).spawn() {
            Ok(_) => println!("native         pipelines go on being made after the game is closed"),
            Err(e) => println!("native         the pipelines are left to the next start: {e}"),
        }
    }
    Ok(())
}

/// Makes everything that is missing, in the order it needs one another.
fn ready(place: &Place) -> Result<Ready> {
    crate::host::keep_awake();
    let Place { game, folder, program, config, .. } = place;
    let build = blake3::hash(&std::fs::read(game).with_context(|| format!("reading {}", game.display()))?).to_hex();
    if build.as_str() != BUILD {
        bail!("this is another version of the game than Native is for (its BLAKE3 is {build}). Look at the game's folder in the launcher, or play with Classic");
    }
    files::say(game);
    let written = parts::there(folder)?;
    if !written.is_empty() {
        println!("native         {}", written.join("; "));
    }
    let system = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into())).join("System32");
    let put = parts::cpp_runtime(folder, game.parent().context("the game's folder")?, &system)?;
    if !put.is_empty() {
        println!("native         Windows lacks {}: the game's own go beside its program", put.join(", "));
    }
    let threads = threads(std::env::var("XIAOHU_NATIVE_PRELOAD_JOBS").ok().or_else(|| crate::host::setting(&place.settings, "preload_workers")).as_deref());
    let cvv = is_on(std::env::var("XIAOHU_NATIVE_CVV").ok().as_deref(), crate::host::setting(&place.settings, "nvapi_cvv").as_deref());
    let chosen = card::chosen(&place.settings);
    let card = card::ask(cvv, chosen.as_deref())?;
    println!("native         {card}");
    if let Some(why) = card::not_yet(&card, xiaohu_native_core::cards::any()) {
        bail!(why);
    }
    if let Some(why) = card::without_resizable_bar(&card, cvv) {
        println!("native         no Resizable BAR ({why}): what the processor writes goes to the card by copies, which is slower");
    }
    // (Its programs are made for one kind of card, and again when another is put in.)
    let made_for = format!("{build} {}", card::kind(&card));
    let job = prepare::Job { program: program.clone(), threads, log: place.log("pipelines"), card, cache: config.cache_dir.clone() };
    list(folder, game, &place.lists());

    making::of_this_archive(game, folder);
    let missing = making::missing(folder, &made_for, &making::STEPS);
    let mut course = Course { now: 1, of: usize::from(!missing.is_empty()) + usize::from(!job.is_done()) };
    if make(game, folder, &made_for, &course)? {
        course.now += 1;
    }
    if wants_raw(&place.settings, |var| std::env::var(var).ok()) && making::wants_raw(folder, &made_for) {
        // (The game goes without them.)
        raw(game, folder, &made_for).unwrap_or_else(|why| {
            println!("native         no raw reflections: {why:#}");
            // (One for another card or game would be taken for them.)
            making::forget_raw(folder);
        });
    }
    // (Nor does it need these.)
    more(game, folder, &made_for, &config.cache_dir.join("pipelines/pc/programs-wanted.bin"))
        .unwrap_or_else(|why| println!("native         programs of mods are left out: {why:#}"));
    let made = Command::new(folder.join(parts::MAKER)).arg("pc-program").args([game, program]).arg(crate::build_name()).output().context("making the game's Windows program")?;
    if !made.status.success() {
        bail!("the game's Windows program was not made: {}. Look whether the disk is full or a virus scanner took it, then try again, or play with Classic", String::from_utf8_lossy(&made.stderr).trim());
    }
    let later = pipelines(place, &made_for, &job, &mut course)?;
    Ok(Ready { made_for, job, later })
}

/// Whether the caller asked not to compile before this start (`XIAOHU_NATIVE_PC_RENDER_PREPARE=0` or `later: ...`).
fn skip_prepare(asked: Option<&str>) -> Option<String> {
    let asked = asked?.trim();
    if asked == "0" {
        return Some("not before this start".to_owned());
    }
    asked.strip_prefix("later:").map(|why| {
        let why = why.trim();
        if why.is_empty() { "left to a later start".to_owned() } else { why.to_owned() }
    })
}

/// Has the pipelines made that are missing. `None`: none is; else why some are left to a later time.
fn pipelines(place: &Place, made_for: &str, job: &prepare::Job, course: &mut Course) -> Result<Option<String>> {
    if job.is_done() {
        return Ok(None);
    }
    if let Some(why) = skip_prepare(std::env::var("XIAOHU_NATIVE_PC_RENDER_PREPARE").ok().as_deref()) {
        println!("native         pipelines are left to a later start: {why}");
        return Ok(Some(why));
    }
    if let Some(why) = job.just_looked() {
        println!("native         the setup before this start made what it could; the rest is made when the game is closed");
        return Ok(Some(why));
    }
    // (Before a first session without a list only what needs none is made.)
    let first = !job.has_list();
    if first {
        println!("native         no list of the game's pipelines yet: those of compute are made before play, the rest when the game is closed; this first session may stutter");
    }
    if let Some(why) = job.no_room() {
        println!("native         pipelines are not made before play: {why}");
        return Ok(Some(why));
    }
    // (Twice where the first time finds that the programs came to harm on the disk: they are made again in between.)
    let mut skipped = String::new();
    let mut last_why = String::new();
    for again in [true, false] {
        let mut other = job.command("native-prepare")?;
        place.around(&mut other, made_for)?;
        // (For the card the game will draw with. The game itself reads that in its settings.)
        if let Some(chosen) = card::chosen(&place.settings) {
            other.env(card::CHOSEN_BY, chosen);
        }
        let (ended, failed) = course.through(&mut other)?;
        if ended.success() {
            return Ok(first.then(String::new));
        }
        let why = failed.unwrap_or_else(|| ended.to_string());
        println!("native         not every pipeline was made before play: {why}");
        skipped = format!("not all were made: {why}");
        last_why = why;
        if !again || making::missing(&place.folder, made_for, &making::STEPS).is_empty() {
            break;
        }
        println!("native         the file of the game's programs came to harm on the disk since it was made");
        course.of += 1;
        make(&place.game, &place.folder, made_for, course)?;
        course.now += 1;
    }
    // Never start the game silently with nothing compiled: return the failure so the launcher can ask the player.
    if !job.has_compiled() {
        bail!("{last_why}");
    }
    Ok(Some(skipped))
}

/// The preload's workers as the program that compiles takes them, for which 1 is all of the processor's threads but two.
fn threads(asked: Option<&str>) -> usize {
    match asked.and_then(|n| n.trim().parse::<usize>().ok()) {
        None | Some(0) => 1,
        Some(n) => n.max(2),
    }
}

/// A switch as the native program reads it: the environment, then what is kept; off if neither says anything.
fn is_on(asked: Option<&str>, kept: Option<&str>) -> bool {
    let chosen = |text: Option<&str>| match text?.trim().to_ascii_lowercase().as_str() {
        "on" | "1" | "true" | "yes" => Some(true),
        "off" | "0" | "false" | "no" => Some(false),
        _ => None,
    };
    chosen(asked).or_else(|| chosen(kept)).unwrap_or(false)
}

/// Waits until the game has begun. `Err`: it ended before.
fn watch(mut game: std::process::Child, log: Option<&Path>, folder: &Path) -> Result<()> {
    // (A PC that slept in between has not been waiting for it.)
    let started = Awake::now();
    let mut begun = log.is_none().then_some(started);
    while begun.map_or(started.elapsed() < START, |begun| begun.elapsed() < WATCHED) {
        if let Some(ended) = game.try_wait()? {
            if ended.success() {
                return Ok(());
            }
            let said = said(log, folder);
            let why = said.as_ref().and_then(|(_, text)| cannot(text)).unwrap_or_else(|| in_words(ended.code()).map_or_else(|| ended.to_string(), str::to_owned));
            let its = match said {
                None if wrong_library(ended.code()) => strange_libraries(folder),
                Some((at, _)) => format!(" (its log: {})", at.display()),
                None if log.is_some() => match label::says(&folder.join(PROGRAM)) {
                    Some(why) => format!(" ({why})"),
                    None => " (it left no log: a virus scanner may have ended it before it began, or it may write nowhere. Look into the scanner's quarantine and try again)".to_owned(),
                },
                None => String::new(),
            };
            bail!("the game ended while starting: {why}{its}");
        }
        if begun.is_none() && said(log, folder).is_some_and(|(_, text)| text.contains(BEGINS)) {
            begun = Some(Awake::now());
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    Ok(())
}

/// What an exit code of the game's stands for, where the number alone helps nobody: the one it ends with once the card is lost.
fn in_words(code: Option<i32>) -> Option<&'static str> {
    const REMOVED: i32 = 0x887A_0005_u32 as i32;
    (code == Some(REMOVED)).then_some("the graphics card or its driver stopped answering. Restart the PC, then start the game again")
}

/// Windows could not put the program together: a library lacks what is asked of it, is missing, or is no 64-bit one.
fn wrong_library(code: Option<i32>) -> bool {
    const CODES: [u32; 3] = [0xC000_0139, 0xC000_0135, 0xC000_007B];
    code.is_some_and(|code| CODES.contains(&(code as u32)))
}

/// The libraries in the program's folder that are none of ours: Windows takes them in place of its own.
fn strange_libraries(folder: &Path) -> String {
    const OURS: [&str; 1] = ["xiaohu_native.dll"];
    let files = std::fs::read_dir(folder).into_iter().flatten().flatten().filter_map(|file| file.file_name().into_string().ok());
    let mut names: Vec<_> = files.filter(|name| name.to_ascii_lowercase().ends_with(".dll") && !OURS.iter().any(|ours| name.eq_ignore_ascii_case(ours))).collect();
    names.sort_unstable();
    if names.is_empty() {
        return " (Windows found a library it needs missing or damaged: install Microsoft's Visual C++ Redistributable for x64 again)".to_owned();
    }
    format!(" (Windows could not use a library it found. These are not ours: {}. Move them out of {} and start again)", names.join(", "), folder.display())
}

/// What the program has said so far, and where: in the log it was given, else in the one beside it.
fn said(log: Option<&Path>, folder: &Path) -> Option<(PathBuf, String)> {
    [log?.to_owned(), folder.join(LOG_BESIDE)].into_iter().find_map(|at| {
        let text = std::fs::read(&at).ok().filter(|text| !text.is_empty())?;
        Some((at, String::from_utf8_lossy(&text).into_owned()))
    })
}

/// Why the program's log says that the game cannot start, or where and why it ended.
fn cannot(log: &str) -> Option<String> {
    let why = |line: &str| ["the game cannot start: ", "the game ends here: "].iter().find_map(|mark| Some(line.split_once(mark)?.1.trim().to_owned()));
    log.lines().rev().find_map(why)
}

/// Has the list of pipelines made from those of earlier runs. (That it cannot be is no reason for anything: the program does without.)
fn list(folder: &Path, game: &Path, from: &[PathBuf]) {
    match making::list(folder, game, from) {
        Ok(None) => {}
        Ok(Some(what)) => println!("native         made {}: {what}", making::LIST),
        Err(why) => println!("native         no list of pipelines: {why:#}"),
    }
}

/// Has the files made that are missing or of another version, in a process of its own (what the converter is told of the card counts for all of a
/// process). Whether there were any.
fn make(game: &Path, folder: &Path, build: &str, course: &Course) -> Result<bool> {
    let missing = making::missing(folder, build, &making::STEPS);
    if missing.is_empty() {
        return Ok(false);
    }
    making::can(folder, build, &missing)?;
    println!("native         made from the game's files now: {}", missing.iter().map(|step| step.file).collect::<Vec<_>>().join(", "));
    let mut other = Command::new(std::env::current_exe()?);
    let (ended, failed) = course.through(other.arg("native-make").args([game, folder]).arg(build))?;
    if !ended.success() {
        bail!("the files were not made: {}", failed.unwrap_or_else(|| ended.to_string()));
    }
    Ok(true)
}

/// Whether the native program will take the raw forms of the programs behind the reflections: Ray Reconstruction and raw reflections are both on, by the
/// environment or in the settings. (Its menu keeps them there.)
fn wants_raw(settings: &Path, asked: impl Fn(&str) -> Option<String>) -> bool {
    let kept = |key: &str| crate::host::setting(settings, key);
    [("ray_reconstruction", "XIAOHU_NATIVE_RR"), ("rr_raw", "XIAOHU_NATIVE_RR_RAW")].iter().all(|(key, var)| is_on(asked(var).as_deref(), kept(key).as_deref()))
}

/// How the native program has the raw forms made if it finds them missing (`render/rr/made.rs` there): this program, the game's and what they are made
/// for, with a sign between them that no path has.
const RAW_BY: &str = "XIAOHU_NATIVE_RAW_BY";

fn raw_by(own: &Path, game: &Path, build: &str) -> Option<String> {
    Some([own.to_str()?, game.to_str()?, build].join("|"))
}

/// Has the raw forms of the programs behind the reflections made.
fn raw(game: &Path, folder: &Path, build: &str) -> Result<()> {
    println!("native         made from the game's files now: the programs for raw reflections");
    unseen("native-raw", game, folder, build)
}

/// Has the programs converted that the game asked for in vain in earlier runs, if there are new ones: its own files do not have them, so mods brought
/// them. `wanted`: where the native program wrote them down.
fn more(game: &Path, folder: &Path, build: &str, wanted: &Path) -> Result<()> {
    let new = programs::gather(folder, wanted)?;
    if !making::wants_more(folder, build, new > 0) {
        return Ok(());
    }
    println!("native         programs the game's own files do not have are converted now ({new} new): mods bring such");
    unseen("native-more", game, folder, build).inspect_err(|_| making::no_more(folder, build))
}

/// Has a few programs made in a process of its own: what the converter is told of the card counts for all of a process. (Some seconds, without a window.)
fn unseen(what: &str, game: &Path, folder: &Path, build: &str) -> Result<()> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let mut other = Command::new(std::env::current_exe()?);
    let ended = other.arg(what).args([game, folder]).arg(build).stdin(Stdio::null()).creation_flags(CREATE_NO_WINDOW).output()?;
    let said = String::from_utf8_lossy(&ended.stdout);
    said.lines().filter(|line| line.starts_with("native ")).for_each(|line| println!("{line}"));
    if !ended.status.success() {
        bail!("{}", said.lines().find_map(|line| line.strip_prefix(steps::FAILED)).unwrap_or("its process ended early"));
    }
    Ok(())
}

/// Whether the program is running: Windows lets nobody write a file that is.
fn runs(program: &Path) -> bool {
    const SHARING_VIOLATION: i32 = 32;
    std::fs::OpenOptions::new().write(true).open(program).is_err_and(|e| e.raw_os_error() == Some(SHARING_VIOLATION))
}

/// How long a game that was closed may take to be gone.
const CLOSING: Duration = Duration::from_secs(8);

/// How long something that is no game may hold its file: a virus scanner looks through a new program of a hundred megabytes.
const LOOKED_THROUGH: Duration = Duration::from_secs(90);

/// Whether the game runs, after a little patience. `Err`: something else holds the file of its program and does not let go of it.
fn in_the_way(program: &Path) -> Result<bool> {
    if !runs(program) || gone(program, CLOSING) {
        return Ok(false);
    }
    if crate::host::runs_as_a_process(program) {
        return Ok(true);
    }
    println!("native         another program holds {}, most often a virus scanner: waiting for it", program.display());
    if gone(program, LOOKED_THROUGH) {
        return Ok(false);
    }
    bail!("another program holds {}, most often a virus scanner; allow this folder in it, or start again in a few minutes", program.display())
}

/// Whether the program is not running, or no longer after `most`.
fn gone(program: &Path, most: Duration) -> bool {
    let since = Instant::now();
    while runs(program) {
        if since.elapsed() >= most {
            return false;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    true
}

/// What a start has done in a process of its own (`xiaohu-native native-...`, not for players): its exit code. `None`: this process is something else.
pub(crate) fn helper() -> Option<i32> {
    let mut given = std::env::args_os().skip(1);
    let what = given.next()?;
    let what = what.to_str().filter(|what| what.starts_with("native-"))?.to_owned();
    let given: Vec<PathBuf> = given.map(PathBuf::from).collect();
    xiaohu_native_core::logging::init();
    let came = match (&*what, &given[..]) {
        ("native-card", []) => {
            card::say_where_it_crashes();
            crate::agility::choose();
            card::windows_own_libraries();
            // (As the native program does before its device, or a card would be sent away here that has them there.)
            crate::agility::ask_for_upload_heaps();
            println!("{}", card::look());
            Ok(0)
        }
        ("native-make", [game, folder, build]) => making::all(game, folder, &build.to_string_lossy(), &making::STEPS).map(|()| 0),
        ("native-raw", [game, folder, build]) => making::raw(game, folder, &build.to_string_lossy()).map(|()| 0),
        ("native-more", [game, folder, build]) => {
            // (What a mod brings may be anything: the game does not wait for ever for it.)
            std::thread::spawn(|| {
                std::thread::sleep(PATIENCE_FOR_MODS);
                println!("{}not done within {} s", steps::FAILED, PATIENCE_FOR_MODS.as_secs());
                std::process::exit(1);
            });
            making::more(game, folder, &build.to_string_lossy()).map(|()| 0)
        }
        ("native-prepare", job) => prepare::Job::read(job).and_then(|job| job.before_play()),
        ("native-later", job) => prepare::Job::read(job).and_then(|job| job.behind_the_game()),
        _ => return None,
    };
    Some(came.unwrap_or_else(|why| {
        println!("{}{why:#}", steps::FAILED);
        1
    }))
}

/// (A virus scanner has a file open that is a moment old, and one of a gigabyte for a while.)
fn renamed(from: &Path, to: &Path) -> std::io::Result<()> {
    xiaohu_native_core::patience::Patience::of(Duration::from_secs(60)).with(|| std::fs::rename(from, to))
}

/// Whole or not at all: under another name first, then in the place of what is there.
fn put(to: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut part = to.as_os_str().to_owned();
    part.push(format!(".{}.part", std::process::id()));
    // (On the disk before it has its name: else a power cut leaves a file of noughts.)
    let written = std::fs::File::create(&part).and_then(|mut file| {
        std::io::Write::write_all(&mut file, bytes)?;
        file.sync_all()
    });
    written.and_then(|()| renamed(Path::new(&part), to)).inspect_err(|_| {
        let _ = std::fs::remove_file(&part);
    })
}

/// The bytes free for this user on the disk of a folder that is there.
fn free(folder: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    let wide: Vec<u16> = folder.as_os_str().encode_wide().chain([0]).collect();
    let mut bytes = 0;
    // SAFETY: a path with its end, and a number to write to; the other two are not asked for.
    let known = unsafe {
        windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(wide.as_ptr(), &mut bytes, std::ptr::null_mut(), std::ptr::null_mut())
    };
    (known != 0).then_some(bytes)
}

fn gigabytes(bytes: u64) -> String {
    format!("{:.1} GB", bytes as f64 / 1e9)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder of a test's own, gone with it.
    pub(super) struct Scratch(pub(super) PathBuf);

    impl Scratch {
        pub(super) fn new(name: &str) -> Scratch {
            let at = std::env::temp_dir().join(format!("xiaohu-native-start-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&at);
            std::fs::create_dir_all(&at).unwrap();
            Scratch(at)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_game_that_is_closing_is_waited_for() {
        use std::os::windows::fs::OpenOptionsExt;
        let at = Scratch::new("gone");
        let program = at.0.join("xiaohu-native.exe");
        assert!(gone(&program, Duration::ZERO), "there is none yet");
        std::fs::write(&program, b"MZ").unwrap();
        assert!(gone(&program, Duration::ZERO));
        // Held as Windows holds the file of a program that runs: nobody may write it.
        let held = || std::fs::OpenOptions::new().read(true).share_mode(1).open(&program).unwrap();
        let running = held();
        assert!(!gone(&program, Duration::from_millis(250)));
        drop(running);
        let closing = held();
        let ends = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            drop(closing);
        });
        assert!(gone(&program, Duration::from_secs(20)));
        ends.join().unwrap();
    }

    #[test]
    fn one_start_at_a_time() {
        let at = Scratch::new("only");
        let first = only_start(&at.0, Duration::ZERO).unwrap();
        assert!(first.is_some() && only_start(&at.0, Duration::ZERO).unwrap_err().to_string().contains("already"));
        drop(first);
        assert!(only_start(&at.0, Duration::ZERO).unwrap().is_some());
        assert!(only_start(&at.0.join("none"), Duration::ZERO).unwrap().is_none());
    }

    #[test]
    fn a_folder_may_have_the_sign_between_folders_in_its_name() {
        let at = Scratch::new("folders");
        let odd = at.0.join("a;b");
        std::fs::create_dir_all(&odd).unwrap();
        assert_eq!(folders(odd.as_os_str()), [odd]);
        assert_eq!(folders(std::ffi::OsStr::new(r"C:\one;C:\two")), [PathBuf::from(r"C:\one"), PathBuf::from(r"C:\two")]);
    }

    #[test]
    fn the_native_program_is_told_who_makes_the_raw_forms() {
        assert_eq!(raw_by(Path::new(r"C:\a b\xiaohu-native.exe"), Path::new(r"D:\g\game.exe"), "0f nvidia-32").as_deref(), Some(r"C:\a b\xiaohu-native.exe|D:\g\game.exe|0f nvidia-32"));
    }

    /// Where the menu keeps them, and not where earlier versions did.
    #[test]
    fn raw_reflections_are_wanted_as_the_native_menu_keeps_them() {
        let at = Scratch::new("wants-raw");
        let settings = at.0.join("settings.ini");
        let wants = |text: &str, set: &'static [(&str, &str)]| {
            std::fs::write(&settings, text).unwrap();
            wants_raw(&settings, |var| set.iter().find(|(name, _)| *name == var).map(|(_, value)| (*value).to_owned()))
        };
        assert!(wants("[picture]\nray_reconstruction = on\nrr_raw = on\n", &[]));
        assert!(!wants("ray_reconstruction = on\nrr_raw = off\n", &[]) && !wants("ray_reconstruction = off\nrr_raw = on\n", &[]));
        assert!(!wants("ray_reconstruction = default\nrr_raw = on\n", &[]) && !wants("rr_raw = on\n", &[]));
        assert!(wants("rr_raw = on\n", &[("XIAOHU_NATIVE_RR", "1")]) && !wants("ray_reconstruction = on\nrr_raw = on\n", &[("XIAOHU_NATIVE_RR_RAW", "0")]));
        assert!(!wants("", &[]));
    }

    #[test]
    fn one_worker_is_not_taken_for_all_of_them() {
        assert_eq!([None, Some(""), Some("0"), Some("1"), Some("8")].map(threads), [1, 1, 1, 2, 8]);
    }

    #[test]
    fn a_program_runs_only_while_it_does() {
        let at = Scratch::new("runs");
        let program = at.0.join("wait.exe");
        assert!(!runs(&program));
        let system = PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("System32/ping.exe");
        std::fs::copy(system, &program).unwrap();
        assert!(!runs(&program));
        let mut child = Command::new(&program).args(["-n", "30", "127.0.0.1"]).stdout(Stdio::null()).spawn().unwrap();
        assert!(runs(&program));
        child.kill().unwrap();
        child.wait().unwrap();
    }

    #[test]
    fn a_game_that_ends_while_starting_says_why() {
        let at = Scratch::new("watch");
        let log = at.0.join("game.log");
        std::fs::write(&log, "INFO one\nERROR xiaohu_native_pc::start: the game cannot start: there is no card\nINFO gone\n").unwrap();
        let ends = |code: &str| Command::new("cmd").args(["/c", "exit", code]).spawn().unwrap();
        let why = watch(ends("1"), Some(&log), &at.0).unwrap_err().to_string();
        assert!(why.starts_with("the game ended while starting: there is no card (its log: "), "{why}");
        watch(ends("0"), Some(&log), &at.0).unwrap();
        std::fs::write(&log, "INFO one\nERROR xiaohu_native_pc::system::ending: the game ends here: a crash at xiaohu-native.exe+0x12\nINFO gone\n").unwrap();
        let why = watch(ends("1"), Some(&log), &at.0).unwrap_err().to_string();
        assert!(why.starts_with("the game ended while starting: a crash at xiaohu-native.exe+0x12 (its log: "), "{why}");
        assert!(watch(ends("3"), None, &at.0).unwrap_err().to_string().contains('3'));
        // The card was lost: in words, not as a number.
        std::fs::write(&log, "INFO one\nERROR xiaohu_native_pc::system::ending: host GPU device removed: a present\n").unwrap();
        let why = watch(ends(&(0x887A_0005_u32 as i32).to_string()), Some(&log), &at.0).unwrap_err().to_string();
        assert!(why.contains("Restart the PC") && why.contains("its log: ") && !why.contains("0x887"), "{why}");
        assert_eq!([None, Some(1), Some(0)].map(in_words), [None; 3]);
        // Without that log: the one beside the program, or that there is none.
        let none = at.0.join("none.log");
        // Another program's library is in the way: it is named, ours are not.
        let wrong = || ends(&(0xC000_0139_u32 as i32).to_string());
        let why = watch(wrong(), Some(&none), &at.0).unwrap_err().to_string();
        assert!(why.contains("Visual C++"), "{why}");
        for name in ["xiaohu_native.dll", "winmm.dll", "DXGI.DLL", "notes.txt"] {
            std::fs::write(at.0.join(name), "").unwrap();
        }
        let why = watch(wrong(), Some(&none), &at.0).unwrap_err().to_string();
        assert!(why.contains("not ours: DXGI.DLL, winmm.dll. Move them out of "), "{why}");
        let why = watch(ends("1"), Some(&none), &at.0).unwrap_err().to_string();
        assert!(why.contains("it left no log"), "{why}");
        std::fs::create_dir_all(at.0.join("logs")).unwrap();
        std::fs::write(at.0.join(LOG_BESIDE), "WARN one\nERROR xiaohu_native_pc::start: the game cannot start: the disk is full\n").unwrap();
        let why = watch(ends("1"), Some(&none), &at.0).unwrap_err().to_string();
        assert!(why.starts_with("the game ended while starting: the disk is full (its log: ") && why.contains("native.log"), "{why}");
    }

    #[test]
    fn a_start_without_compiling_is_asked_explicitly() {
        assert_eq!(skip_prepare(None), None);
        assert_eq!(skip_prepare(Some("")), None);
        assert_eq!(skip_prepare(Some("1")), None);
        assert_eq!(skip_prepare(Some("0")).as_deref(), Some("not before this start"));
        assert_eq!(skip_prepare(Some("later:")).as_deref(), Some("left to a later start"));
        assert_eq!(
            skip_prepare(Some("later: the player started without compiling")).as_deref(),
            Some("the player started without compiling")
        );
    }
}
