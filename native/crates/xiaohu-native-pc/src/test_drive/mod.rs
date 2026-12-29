//! The bench's scenes (`XIAOHU_TEST_SCENE`), as Classic has them: the player is put on a road and moved along it by the clock, at an hour and in a
//! weather that are held. For measuring the two engines against each other; `docs/BENCH.md` has the whole of it.
//!
//! **The way is Classic's own code.** [`course`], [`route`], [`scenes`] and [`sky`] are not copies: they are the files under `apps/xiaohu`, so that the
//! two cannot drift apart. Here is only what asks this engine's title ([`title`]), the frame lines our readers know ([`meter`]) and the pictures
//! ([`shots`]). The words of the log are the same too.
//!
//! Nobody comes to it by accident: the switch is taken from the process' environment only, and refused without the bench's own data folder and input
//! script; once it is in force no save of the game is written or deleted for the rest of the process ([`keeps_saves`]). Without the switch nothing is
//! hooked and none of this runs.
// (Classic asks it a thing more.)
#[allow(dead_code)]
#[path = "../../../../../apps/xiaohu/src/test_drive/course.rs"]
mod course;
pub(crate) mod meter;
#[path = "../../../../../apps/xiaohu/src/test_drive/route.rs"]
mod route;
#[path = "../../../../../apps/xiaohu/src/test_drive/scenes.rs"]
mod scenes;
mod shots;
#[path = "../../../../../apps/xiaohu/src/test_drive/sky.rs"]
mod sky;
mod title;

use std::f32::consts::TAU;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use xiaohu_native_loader::callhook::{self, Regs};

use crate::title::get;
use course::{Course, Plan, RECKLESS, Seat, Where, World};
use route::Point;
use sky::{Sky, SkyPlan, Weather};
use title::{END_IDLE_CAMERA, FRAME_COUNT, IDLE_CAMERA, Title, pointer};

const SCENE: &str = "XIAOHU_TEST_SCENE";
/// How much of the output's width and height the engine draws for DLSS or FSR, as any number: the setting takes only the menu's. With 0.5813 of
/// 1920x1080 both engines draw 1120x624 (Classic goes by steps of 16 pixels, at its 0.58).
const PART: &str = "XIAOHU_NATIVE_BENCH_PART";

/// What the switch asks for.
#[derive(Debug)]
struct Asked {
    /// The scene's name.
    scene: String,
    plan: Plan,
    sky: SkyPlan,
}

/// A scene's name, then `,name=value` as often as wanted, a later one before an earlier one: `heading` (degrees), `start` (a point), `route` (points
/// `x/y/z+x/y/z+...`), `way` (`slide`), `seat` (`foot`), `speed` (m/s), `after`, `stand` and `for` (seconds), `time` (`HH:MM`), `clock` (`stop`, `run`),
/// `weather`. Classic's grammar without its cars, weapons and slow motion.
fn parse(text: &str) -> Result<Asked, String> {
    let (name, more) = text.trim().split_once(',').map_or((text.trim(), None), |(name, more)| (name.trim(), Some(more)));
    let line = scenes::line(name).ok_or_else(|| format!("no scene '{name}', there are {}", scenes::NAMES.join(", ")))?;
    let line = more.map_or(line.clone(), |more| format!("{line},{more}"));
    let mut fields = line.split(',').map(str::trim);
    let first = fields.next().unwrap_or_default();
    let to = match first {
        "city" => Where::City(None),
        "stay" => Where::Stay,
        points => way(points)?,
    };
    let mut sky = SkyPlan::default();
    let mut plan = Plan {
        to,
        start: None,
        driver: true,
        seat: Seat::Car,
        stand: Duration::ZERO,
        speed: 40.0,
        flags: RECKLESS,
        after: Duration::from_secs(20),
        lasts: Duration::from_secs(180),
    };
    for field in fields {
        let wrong = || format!("'{field}' is not understood");
        let (name, value) = field.split_once('=').ok_or_else(wrong)?;
        let number = |least: f32, most: f32| value.parse::<f32>().ok().filter(|v| (least..=most).contains(v)).ok_or_else(wrong);
        match name {
            "heading" => match &mut plan.to {
                Where::City(compass) => *compass = Some(number(0.0, 360.0)?.to_radians().rem_euclid(TAU)),
                Where::Points(_) | Where::Stay => return Err(wrong()),
            },
            "start" if matches!(plan.to, Where::City(_)) => plan.start = Some(point(value).ok_or_else(wrong)?),
            "route" => plan.to = way(value)?,
            "seat" => {
                plan.seat = match value {
                    "car" => Seat::Car,
                    "must" => Seat::Must,
                    "foot" => Seat::Foot,
                    _ => return Err(wrong()),
                }
            }
            "way" => {
                plan.driver = match value {
                    "car" => true,
                    "slide" => false,
                    _ => return Err(wrong()),
                }
            }
            "time" => sky.time = Some(sky::parse_time(value).ok_or_else(wrong)?),
            "clock" => {
                sky.runs = match value {
                    "stop" => false,
                    "run" => true,
                    _ => return Err(wrong()),
                }
            }
            "weather" => sky.weather = Some(Weather::parse(value).ok_or_else(wrong)?),
            "speed" => plan.speed = number(5.0, 80.0)?,
            "after" => plan.after = Duration::from_secs_f32(number(1.0, 600.0)?),
            "stand" => plan.stand = Duration::from_secs_f32(number(0.0, 600.0)?),
            "for" => plan.lasts = Duration::from_secs_f32(number(5.0, 3600.0)?),
            _ => return Err(wrong()),
        }
    }
    if sky.runs && sky.time.is_none() {
        return Err("'clock' needs a 'time'".into());
    }
    // (Asking the title for a car near a place needs a guard of Classic's that is not here.)
    if plan.to != Where::Stay && (plan.driver || plan.seat != Seat::Foot) {
        return Err("Native goes on foot only: add seat=foot, for both engines".into());
    }
    Ok(Asked { scene: name.to_owned(), plan, sky })
}

/// Points `x/y/z+x/y/z+...`, two at least.
fn way(text: &str) -> Result<Where, String> {
    let points: Option<Vec<Point>> = text.split('+').map(point).collect();
    let points = points.ok_or_else(|| format!("'{text}' is neither 'city' nor 'stay' nor points x/y/z+x/y/z"))?;
    if points.len() < 2 {
        return Err("a way needs two points".into());
    }
    Ok(Where::Points(points))
}

fn point(text: &str) -> Option<Point> {
    let mut numbers = text.split('/').map(|v| v.trim().parse::<f32>().ok());
    let point = [numbers.next()??, numbers.next()??, numbers.next()??];
    // The title itself moves nothing further out than this.
    (numbers.next().is_none() && point.iter().all(|v| v.abs() < 16_000.0)).then_some(point)
}

/// What the switch asks for; an error where it must not or cannot be obeyed.
fn asked(env: impl Fn(&str) -> Option<String>) -> Option<Result<Asked, String>> {
    let set = |name: &str| env(name).filter(|v| !v.trim().is_empty());
    let scene = set(SCENE)?;
    Some(if set("XIAOHU_NATIVE_DATA_DIR").is_none() || set("XIAOHU_NATIVE_INPUT_SCRIPT").is_none() {
        Err("only for the bench, with its own XIAOHU_NATIVE_DATA_DIR and XIAOHU_NATIVE_INPUT_SCRIPT".into())
    } else if set("XIAOHU_NATIVE_SCENE").is_some() {
        Err(format!("{SCENE} and XIAOHU_NATIVE_SCENE do not go together"))
    } else {
        parse(&scene)
    })
}

/// `call` of the script interpreter, about to run a script thread (`rcx`), and what it calls. ([`crate::scene`] takes the function around it.)
const SCRIPT_RUN_CALL: usize = 0x3DE_204F;
const SCRIPT_RUN: usize = 0x3DE_2540;
/// `() -> the running script's handler`
const SCRIPT_HANDLER: usize = 0xA5_4D90;
/// The lock against the scripts' garbage collector, which the interpreter holds while a script runs; it may be taken more than once.
const GC_ENTER: usize = 0x67_1590;
const GC_LEAVE: usize = 0x67_1B00;
/// The table of a script's code object.
const PROGRAM_TABLE: usize = 0x654_FD08;
/// Scripts that run every frame all through the game.
const SCRIPTS: [u32; 6] = [0x08D1_7348, 0xB63F_E7D7, 0xBAB1_B2FB, 0x0E8E_47D1, 0x17CA_1D94, 0xE435_BF6C];

/// A scene is looked after only when the player has been in the world for so long.
const IN_WORLD: Duration = Duration::from_secs(3);

/// What goes on beside the way: the sky, the camera, and the word whether the scene is there.
struct Scene {
    name: String,
    sky: Sky,
    /// `READY` or `VOID` was said.
    said: bool,
    /// So often the idle camera was sent away.
    idled: u32,
}

impl Scene {
    /// Whether the scene is there, once that can be said.
    fn verdict(&self, course: &Course, now: Duration) -> Option<String> {
        let name = &self.name;
        if course.ready() {
            Some(match self.sky.state(now) {
                Ok(sky) => format!("test scene: READY {name}: {sky}"),
                Err(why) => format!("test scene: VOID {name}: {why}"),
            })
        } else {
            course.over().then(|| format!("test scene: VOID {name}: there is no drive"))
        }
    }

    fn tick(&mut self, now: Duration, title: &Title, course: &Course, say: &mut dyn FnMut(String)) {
        if !course.in_world(now, IN_WORLD) || title.player().is_none() {
            return;
        }
        self.sky.tick(now, title, say);
        // No hand is at the pad: after a while the title would show the player from all sides, in a letterbox.
        if title.is(IDLE_CAMERA, &[]) {
            title.call(END_IDLE_CAMERA, &[], 0);
            self.idled += 1;
            if self.idled.is_power_of_two() {
                say(format!("test drive: the idle camera was sent away {} times", self.idled));
            }
        }
    }
}

struct Running {
    title: Title,
    course: Course,
    scene: Scene,
    began: Instant,
    /// The handler of the script it goes with, and when that last ran.
    script: Option<(usize, Instant)>,
    frame: u64,
}

static RUNNING: OnceLock<Mutex<Running>> = OnceLock::new();
static NO_SAVES: AtomicBool = AtomicBool::new(false);

/// Whether the game's saves stay as they are for the rest of this process: a scene moves the player about in the loaded game, and no save may ever
/// hold that. The title is told that it saved. (Classic: `xgamesave::write_no_more`.)
pub(crate) fn keeps_saves() -> bool {
    NO_SAVES.load(Relaxed)
}

/// The script of the thread that is about to run, by its number.
///
/// # Safety
/// `thread` is the title's script thread as its interpreter gets it.
unsafe fn script_of(base: usize, thread: usize) -> Option<u32> {
    // SAFETY: the thread's frame and that frame's code object, as the interpreter reads them.
    unsafe {
        let frame = pointer(get(pointer(thread)? + 0x48))?;
        let program = pointer(get(frame + 8))?;
        (get::<usize>(program) == base + PROGRAM_TABLE).then(|| get(program + 0x10))
    }
}

/// Runs each time the title is about to run a script.
unsafe extern "C" fn run_script(regs: *mut Regs) {
    let Some(mut running) = RUNNING.get().and_then(|r| r.try_lock().ok()) else { return };
    let running = &mut *running;
    let base = running.title.base;
    // SAFETY: the registers the hook saved: `rcx` is the interpreter's argument, the thread.
    let script = unsafe { script_of(base, (*regs).rcx as usize) };
    if !script.is_some_and(|s| SCRIPTS.contains(&s)) {
        return;
    }
    // SAFETY: the title's own routine, on its script thread.
    let handler = unsafe {
        let handler: unsafe extern "system" fn() -> usize = std::mem::transmute(base + SCRIPT_HANDLER);
        handler()
    };
    // One and the same script all through, as long as it runs: what it makes belongs to it. (The clock stands only as long as the script that stopped
    // it lives.)
    let now = Instant::now();
    match &mut running.script {
        Some((own, seen)) if *own == handler => *seen = now,
        Some((_, seen)) if now.duration_since(*seen) < Duration::from_secs(3) => return,
        _ if handler == 0 => return,
        other => *other = Some((handler, now)),
    }
    let frame = running.title.call(FRAME_COUNT, &[], 1)[0];
    if std::mem::replace(&mut running.frame, frame) == frame {
        return;
    }
    // SAFETY: the title's own routines; left again below, nothing in between unwinds past here.
    let [enter, leave] = [GC_ENTER, GC_LEAVE].map(|at| unsafe { std::mem::transmute::<usize, unsafe extern "system" fn()>(base + at) });
    // SAFETY: as above.
    unsafe { enter() };
    let now = now.duration_since(running.began);
    let say = &mut |line: String| tracing::warn!("{line}");
    running.scene.tick(now, &running.title, &running.course, say);
    running.course.tick(now, &running.title, say);
    // SAFETY: as above.
    unsafe { leave() };
    if !running.scene.said
        && let Some(line) = running.scene.verdict(&running.course, now)
    {
        running.scene.said = true;
        say(line);
    }
}

/// Puts a scene in if `XIAOHU_TEST_SCENE` asks for one, and starts what else the bench wants. Call after the settings are read and before the title
/// runs.
///
/// # Safety
/// The program of this build ([`crate::title::BUILD`]) is mapped at `base`, and no thread of it runs yet.
pub(crate) unsafe fn install(base: usize) {
    let var = |name: &str| std::env::var(name).ok();
    meter::begins();
    shots::begins();
    let Asked { scene, plan, sky } = match asked(var) {
        None => return,
        Some(Err(why)) => return tracing::warn!("test drive: REFUSED ({SCENE}): {why}"),
        Some(Ok(asked)) => asked,
    };
    // SAFETY: by contract.
    if let Some(why) = unsafe { title::missing(base) } {
        return tracing::warn!("test drive: REFUSED: {why}");
    }
    if let Some(part) = var(PART) {
        match part.trim().parse::<f64>().ok().filter(|part| (0.2..=1.0).contains(part)) {
            Some(part) => {
                crate::render::upscaler::ask_part(Some(part));
                tracing::warn!("test scene: DLSS or FSR gets {part} of the output's width and height ({PART})");
            }
            None => return tracing::warn!("test drive: REFUSED: {PART}={part} is no number from 0.2 to 1"),
        }
    }
    tracing::warn!("test drive: {scene}: {plan:?}, {sky:?}; no game save is written in this run");
    NO_SAVES.store(true, Relaxed);
    let _ = RUNNING.set(Mutex::new(Running {
        title: Title { base },
        course: Course::new(plan),
        scene: Scene { name: scene, sky: Sky::new(sky), said: false, idled: 0 },
        began: Instant::now(),
        script: None,
        frame: u64::MAX,
    }));
    // SAFETY: by contract; refused unless the bytes there are that call.
    if let Err(e) = unsafe { callhook::redirect_call(base + SCRIPT_RUN_CALL, base + SCRIPT_RUN, run_script) } {
        tracing::warn!("test drive: NONE: title+{SCRIPT_RUN_CALL:#x} left as it is: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scene_of_the_bench_is_read_as_classic_reads_it() {
        let day = parse("city-day,seat=foot,for=150").unwrap();
        assert_eq!((day.scene.as_str(), day.plan.driver, day.plan.seat), ("city-day", false, Seat::Foot));
        assert_eq!((day.plan.speed, day.plan.stand.as_secs(), day.plan.after.as_secs(), day.plan.lasts.as_secs()), (12.0, 25, 12, 150));
        assert_eq!(day.plan.start, Some([-778.9, -192.2, 2.0]));
        assert_eq!((day.sky.time, day.sky.runs), (Some((12, 0)), false));
        let night = parse("city-night,seat=foot,route=1/2/3+4/5/6").unwrap();
        assert_eq!((night.plan.to, night.sky.time), (Where::Points(vec![[1.0, 2.0, 3.0], [4.0, 5.0, 6.0]]), Some((23, 0))));
        assert_eq!(parse("parking").unwrap().plan.to, Where::Stay);
        for scene in scenes::NAMES {
            assert!(parse(&format!("{scene},seat=foot")).is_ok(), "{scene}");
        }
    }

    #[test]
    fn what_native_cannot_do_is_refused_and_not_left_out() {
        for text in ["city-day", "city-day,seat=must", "city-day,seat=foot,way=car", "city-day,seat=foot,gun=auto", "nowhere", "", "city-day,seat=foot,for=soon"] {
            assert!(parse(text).is_err(), "{text}");
        }
    }

    #[test]
    fn it_is_for_the_bench_alone() {
        let env = |all: &'static [&'static str]| move |name: &str| all.iter().any(|set| *set == name).then(|| if name == SCENE { "city-day,seat=foot".into() } else { "x".to_owned() });
        assert!(asked(env(&[])).is_none());
        assert!(asked(env(&[SCENE])).unwrap().is_err());
        assert!(asked(env(&[SCENE, "XIAOHU_NATIVE_DATA_DIR"])).unwrap().is_err());
        assert!(asked(env(&[SCENE, "XIAOHU_NATIVE_DATA_DIR", "XIAOHU_NATIVE_INPUT_SCRIPT"])).unwrap().is_ok());
        assert!(asked(env(&[SCENE, "XIAOHU_NATIVE_DATA_DIR", "XIAOHU_NATIVE_INPUT_SCRIPT", "XIAOHU_NATIVE_SCENE"])).unwrap().is_err());
        assert!(!keeps_saves());
    }
}
