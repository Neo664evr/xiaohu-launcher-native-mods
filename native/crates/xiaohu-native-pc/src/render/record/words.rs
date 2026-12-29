//! What may stand in a record ([`super`]). Strangers send these files, so nothing that comes from outside goes into one: no sentence of a driver's or of
//! Windows', no name another program gave, no path, no value of a variable as somebody wrote it. It is not cleaned: there is no way for it.
//!
//! A line is a [`Said`], and that is made of words that stand in this program and of numbers alone: [`said`] takes nothing else (a `String` does not
//! compile). For what our own functions have put into a text already there is [`listed`]: each word of it is on [`WORDS`] or a number, or a "?" stands
//! there. Everything else is looked up in one of the lists here, and what is written is the list's own word.
use std::fmt::{self, Display, Formatter, LowerHex};

/// A text of a record.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(in crate::render) struct Said(String);

impl Display for Said {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl Said {
    /// (For [`said`] alone.)
    pub(in crate::render) fn by_the_macro(text: fmt::Arguments<'_>) -> Said {
        Said(text.to_string())
    }

    pub(super) fn joined(all: impl IntoIterator<Item = Said>, between: &'static str) -> Said {
        Said(all.into_iter().map(|one| one.0).collect::<Vec<_>>().join(between))
    }
}

/// What may stand in a line: numbers, words of this program, and what is made of them.
pub(in crate::render) trait Ours: Display {}
macro_rules! ours {
    ($($of:ty)*) => { $(impl Ours for $of {})* };
}
ours!(u8 u16 u32 u64 u128 usize i32 i64 f32 f64 bool &'static str Said);

/// (For [`said`] alone.)
pub(in crate::render) struct Shown<T>(pub(in crate::render) T);
impl<T: Ours> Display for Shown<T> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        Display::fmt(&self.0, f)
    }
}
impl<T: Ours + LowerHex> LowerHex for Shown<T> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        LowerHex::fmt(&self.0, f)
    }
}

/// Whether every `{}` of a form is empty before its colon: a variable named in there would go round [`Ours`].
pub(in crate::render) const fn is_bare(form: &str) -> bool {
    let form = form.as_bytes();
    let mut i = 0;
    while i < form.len() {
        if form[i] == b'{' {
            i += 1;
            if i == form.len() || !matches!(form[i], b'{' | b'}' | b':') {
                return false;
            }
        }
        i += 1;
    }
    true
}

/// `format!` for a record: what stands in the braces is [`Ours`], or it does not compile.
macro_rules! said {
    ($form:literal $(, $what:expr)* $(,)?) => {{
        const { assert!($crate::render::record::words::is_bare($form), "a record's text names nothing in its braces") };
        $crate::render::record::words::Said::by_the_macro(format_args!($form $(, $crate::render::record::words::Shown($what))*))
    }};
}
pub(in crate::render) use said;

// ---- What our own functions say ----------------------------------------------------------------------------------------------------------

/// The words of the lines that are put together elsewhere: how far the queues are, what the card was at, its memory, its time.
const WORDS: &[&str] = &[
    "DLSS", "FSR", "HERE", "MiB", "PC", "Ray", "Reconstruction", "Windows", "a", "address", "addresses", "again", "alone", "an", "and", "another", "as", "at",
    "back", "barriers", "before", "begins", "begun", "behind", "beside", "between", "bright", "broken", "build", "by", "bytes", "can", "card", "card's", "clears",
    "clock", "come", "command", "commands", "compute", "copies", "could", "data", "does", "done", "draw", "draws", "each", "early", "end", "ended", "endless", "evened",
    "every", "flags", "fog", "for", "frame", "frames", "frames'", "free", "game's", "gathered", "generated", "give", "glass", "gone", "granules", "graphics",
    "groups", "guides", "had", "handing", "have", "heap", "held", "how", "in", "is", "it", "its", "just", "keeps", "kind", "kinds", "lately", "later",
    "layouts", "light", "list", "lists", "marks", "mask", "memory", "mesh", "mirrored", "mirrors", "more", "moved", "moves", "ms", "much", "no", "not",
    "nothing", "now", "nowhere", "number", "of", "on", "one", "ones", "only", "op", "ops", "or", "other", "our", "out", "over", "own", "per", "picture", "pictures", "piece",
    "pieces", "pixel", "place", "play", "point's", "processor", "quad", "queue", "queues", "ray", "rays", "read", "refused", "renderer", "rows", "runtime", "samplers",
    "say", "sharpening", "shown", "signal", "size", "skin", "smoke", "somebody", "something", "sparks", "stopped", "structures", "than", "that", "the",
    "there", "these", "things", "threads", "tile", "time", "title's", "to", "under", "vertex", "views", "wait", "was", "water", "way", "were", "what",
    "which", "window", "window's", "windows", "with", "without", "work", "worked", "x", "yet",
];
/// The programs of a pipeline, by the letters in front of their hashes, and how a picture is used.
const STAGES: [&str; 4] = ["cs", "ms", "vs", "ps"];
const LAYOUTS: [&str; 5] = ["Home", "Written", "Target", "Depth", "DepthRead"];

/// A text of our own functions, word by word: one that is not on the list, and is no number and no program's hash, is a "?".
pub(in crate::render) fn listed(text: &str) -> Said {
    let mut out = String::with_capacity(text.len());
    let (mut unknown, mut before) = (false, "");
    for word in text.split_whitespace() {
        let core = word.trim_matches(['(', ')', '[', ']', '"', ',', ';', ':', '.', '|']);
        // (The number of a build of ours, as `broken.rs` writes it, and in no other place.)
        let is_build = before == "(build" && core.len() == 8 && core.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
        before = word;
        let is = word.len() <= core.len() + 4 && (core.is_empty() || is_build || is_listed(core));
        if is || !unknown {
            out.push_str(if out.is_empty() { "" } else { " " });
            out.push_str(if is { word } else { "?" });
        }
        if !is && word.ends_with(';') && !out.ends_with(';') {
            out.push(';');
        }
        unknown = !is;
    }
    Said(out)
}

fn is_listed(word: &str) -> bool {
    let digits = |s: &str, most: usize| (1..=most).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit());
    let hex = |s: &str| !s.is_empty() && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
    let any_hex = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_hexdigit());
    let number = |s: &str| s.split_once('.').map_or_else(|| digits(s, 12), |(whole, part)| digits(whole, 9) && digits(part, 3));
    if let Some((stage, hash)) = word.split_once('=') {
        return STAGES.contains(&stage) && hash.len() == 16 && hex(hash);
    }
    if let Some((picture, layout)) = word.split_once(':') {
        return picture.strip_prefix("tex").is_some_and(|n| digits(n, 9)) && LAYOUTS.contains(&layout);
    }
    WORDS.contains(&word)
        || number(word.strip_suffix('x').unwrap_or(word))
        || word.strip_prefix("0x").is_some_and(|n| n.len() <= 16 && any_hex(n))
        || matches!(word.len(), 16 | 32) && hex(word)
}

/// The code in an error's text: all that is kept of it.
pub(super) fn code(why: &str) -> Option<u32> {
    why.match_indices("0x").find_map(|(at, _)| {
        let digits = why.get(at + 2..at + 10)?;
        let ends = !why.as_bytes().get(at + 10).is_some_and(u8::is_ascii_hexdigit);
        (ends && digits.bytes().all(|b| b.is_ascii_hexdigit())).then(|| u32::from_str_radix(digits, 16).ok())?
    })
}

// ---- Switches and settings ---------------------------------------------------------------------------------------------------------------

/// The switches whose names a record has, without `XIAOHU_NATIVE_`. Of any other it only says how many there are.
const SWITCHES: &[&str] = &[
    "ABI_WIDE_LOADS", "ACCESS_KEYS_GUARD", "ACHIEVEMENTS", "ACH_TROPHY", "ADAPTER", "ADS_SENS", "ADVISOR", "AIM_VIGNETTE", "AMBIENT", "AMBIENT_AIR",
    "AMBIENT_CHROMA_SCRUB", "AMBIENT_RT", "AMBIENT_SPECULAR", "ANISO", "ANISO_ALL", "ANTILAG2", "ANY_CARD", "ASPECT", "ASYNC_SUBMIT", "AUDIO_FALLBACK",
    "AUDIO_HEAP_LOCK", "BAKE_FLUSH_NARROW", "BARE_VEHICLE_GUARD", "BCPACK_OLD_BC7", "BENCHMARK", "BENCHMARK_BACK", "BENCH_PART", "BINDINGS_ONLY",
    "BONED_THINGS", "BUILD_ID", "CACHED_LASTING_DIFF", "CACHE_DIR", "CAPTURE", "CARD_BUDGET_MB", "CARD_BUFFERS_MIN_KB", "CARD_GUARD", "CARD_STEPS",
    "CBUF_DWORD", "CLASSIC", "CLASSIC_INI", "CLASSIC_LINES", "CLASSIC_PLAY", "CLASS_CONE", "CLZERO_STATS", "COMMIT", "CONSOLE", "CONTROLS", "CONTROLS_INI",
    "COPY_BARRIERS", "CORES", "CROWD_DENSITY", "CUTSCENE_BARS", "CUTSCENE_GATE", "CVV", "D3D12_DEBUG", "D3D12_DRED", "D3D_DEBUG", "DARKENING_STRENGTH",
    "DARK_EDGES", "DARK_TITLE", "DATA_DIR", "DEFLATE_SRC", "DEPTH_OF_FIELD", "DIRECT_TABLES", "DISPLAY_MODE", "DISTANT_RT_SHADOWS", "DLSSG", "DLSSG_EACH",
    "DLSSG_LOAD", "DLSSG_LONG", "DLSS_PATH", "DLSS_PRESET", "DRAW_DISTANCE", "DSP_GAIN", "DSTORAGE_CACHE_GB", "DS_BT_BUFFER", "DS_HAPTICS", "DS_LIGHTBAR",
    "DS_LINK", "DS_SPEAKER", "DS_SPEAKER_GAIN_DB", "DS_SPEAKER_VOLUME", "DS_TOUCHPAD", "DS_TRIGGERS", "DS_TRIGGER_STRENGTH", "DS_TRIGGER_STRENGTH_LEFT",
    "DS_TRIGGER_STRENGTH_RIGHT", "DUALSENSE", "DXIL", "EACH", "EARLY_DEPTH", "EMBED_ACH_ICONS_DIR", "ENTRY_TYPE_GUARD", "EXPOSURE", "FAST_FP", "FAST_SIM",
    "FG_ALL_TOLD", "FG_BACKEND", "FG_COMPUTE", "FG_FRONT_PLAIN", "FG_LIGHTER", "FG_ONE_AT_RESET", "FG_OWN_WAITS", "FG_PRESENT_APART", "FG_RECT", "FG_SLEEPS",
    "FG_SPARE", "FG_TIMES", "FG_WORLD_ICONS", "FG_WORLD_ICONS_TEST", "FIRST_PERSON", "FLIGHT_MOUSE", "FOG_FILTER", "FORMS_CARD", "FORMS_EVERY", "FORMS_FROM",
    "FORMS_HEAP", "FORMS_KEEP", "FORMS_TO", "FPS_LINE", "FRAME_GENERATION", "FRAME_GENERATOR", "FRAME_RATE", "FRAME_RATE_BY_SCREEN", "FRAME_WARP",
    "FRAME_WARP_MAX_DEG", "FREE_OLD_TARGETS", "FSR4_INT8", "FSR_PATH", "FULL_POOL_GUARD", "GAME_DIR", "GAME_KEYBOARD", "GAME_LANGUAGE", "GENERIC_PADS",
    "GFX_REG_OPT", "GPU_UPLOAD", "GROUND_PLANTS", "GUARDED_SELECTS", "HAPTICS_GAIN_DB", "HAPTICS_LOG", "HDR", "HDR_MAX_NITS", "HDR_MIN_NITS",
    "HDR_PAPER_WHITE", "HEAT_HAZE", "HID_PADS", "HOME", "HOST_FLOAT", "HUD_PLACEMENT", "HUD_SCALE", "HUD_SIDE", "IME_ENGLISH", "IMPULSE_GAIN", "IMPULSE_TEST",
    "IMPULSE_TRIGGERS", "IMPULSE_WHEELS", "INDIRECT_BATCH", "INPLACE_VIEW", "INPUT_SCRIPT", "JOIN_PARTS", "KEEP_AWAKE", "KEEP_GRAPHICS_PIPELINES", "KEPT_GIVE_WAY",
    "KEY_PLACES", "KEY_STICK_MENU", "KIND", "LANGUAGE", "LATEWARP", "LATE_TWINS", "LEAD_EARLY", "LEAD_LIMIT", "LEAD_PICTURES", "LEAVES", "LEAVE_OUT",
    "LENS_FLARE", "LICM_CBUF", "LIMIT_AT_TICK", "LIST", "LMB_MELEE", "LOG", "LOG_FILE", "LOG_FRAME_TIMES", "LOOP_ALIKE", "LOOP_REPORT", "MAP_DRAG_INVERT",
    "MAP_DRAG_SENS", "MEMORY_AGAIN", "MEMORY_BLAME", "MEMORY_WORKERS", "MENU_CONSOLE", "MENU_DLSS", "MENU_FG_TYPE", "MENU_FPS", "MENU_FRAMEGEN",
    "MENU_GRAPHS", "MENU_LAYOUT", "MENU_MOUSE", "MENU_PRESET", "MENU_RES", "MENU_RT", "MENU_S_RES", "MESH_EDGE_FLAGS", "MESH_EXACT", "MINIMISED_FPS",
    "MIP_BIAS", "MIRROR_AMBIENT", "MNK", "MNK_BINDINGS", "MOUSE_CAMERA", "MOUSE_CAMERA_SMOOTH_MS", "MOUSE_CAPTURE", "MOUSE_INVERT_Y", "MOUSE_LINEAR_LOOK",
    "MOUSE_RAW_THREAD", "MOUSE_SENS", "MOVIE_GATE", "MOVREL_WATERFALL", "MVFG_FEWER_PASSES", "MVFG_FINE", "MVFG_OFF", "MVFG_SHOTS", "NARROW_BARRIERS",
    "NATIVE_MOUSE", "NEURAL_FORECAST", "NGX_PRIORITY", "NO_ADVISOR", "NO_AIM_VIGNETTE", "NO_DOF", "NO_HEAT_HAZE", "NO_LENS_FLARE", "NO_PADS",
    "NO_SCREEN_GRADIENT", "NO_SCREEN_OVERLAY", "NO_TEARING", "NO_VIGNETTE", "NR_PASSES", "NR_SECONDS", "NR_WINDOW", "NR_WORK", "OPT_MORE", "OPUS_SRC",
    "OUTPUT", "PACE", "PACK_TABLES", "PAD_BUTTONS", "PAD_EFFECTS_LOG", "PAD_FOCUS_ONLY", "PAD_HOTKEYS", "PAD_LOG", "PAD_SECONDS", "PAINTED_EVERY",
    "PAIRED_LANE_READS", "PAIR_PACK", "PANEL_COLOR", "PANEL_CORNER", "PANEL_COST", "PANEL_CPU", "PANEL_FPS", "PANEL_GAME", "PANEL_GPU", "PANEL_GPU_TEMP",
    "PANEL_GRAPHS", "PANEL_MEMORY", "PANEL_OPACITY", "PANEL_PICTURE", "PANEL_SCALE", "PANEL_SEE", "PANEL_SMALL_DETAIL", "PANEL_SPECS", "PARACHUTE_GUARD",
    "PART", "PATCH_CLZERO", "PAUSE_BARS", "PAUSE_ENTRIES", "PAUSE_IDLE_SECS", "PC_CENSUS", "PC_CLEAR_VALUES", "PC_CONSOLE_ONLY", "PC_CONTROLS", "PC_DISCARDS",
    "PC_EXACT_WAITS", "PC_FEWER_CHANGES", "PC_FILES", "PC_HEAP_CHECK", "PC_JOB_LOOK", "PC_JOB_ORDER", "PC_KEEP_YIELD", "PC_LOCK_LOOP", "PC_NOTHING",
    "PC_ONE_WAIT", "PC_PARTS", "PC_PORTER", "PC_QUEUE_TURN", "PC_RAY_AHEAD", "PC_RAY_REST", "PC_RENDER_AGAIN", "PC_RENDER_BUFFER_HEAP",
    "PC_RENDER_CACHED_CHECK", "PC_RENDER_COMPILE", "PC_RENDER_EVERY", "PC_RENDER_GPU_UPLOAD", "PC_RENDER_KEEP", "PC_RENDER_LABELS", "PC_RENDER_LATE_FILES",
    "PC_RENDER_LATE_FRAMES", "PC_RENDER_LEARN", "PC_RENDER_LOOK", "PC_RENDER_LOOKS", "PC_RENDER_OWN_DRAWN", "PC_RENDER_PACK", "PC_RENDER_PIPELINES",
    "PC_RENDER_PREPARE", "PC_RENDER_RAYS", "PC_RENDER_SPACE", "PC_RENDER_SWAP", "PC_RENDER_TIMES", "PC_RENDER_TIMES_NAMED", "PC_RENDER_TOP_BUILD",
    "PC_RENDER_TRY", "PC_RENDER_TRY_FROM", "PC_RENDER_TRY_LIBRARY", "PC_RENDER_TRY_MOST", "PC_RENDER_TRY_PART", "PC_RENDER_TRY_WAITS", "PC_RENDER_WAIT",
    "PC_RENDER_WATCH", "PC_RINGS", "PC_ROWS_ASKED", "PC_SCALE", "PC_SCRIBE", "PC_SECONDS_BACK", "PC_SECONDS_LOW", "PC_SOUND_RECORD", "PC_WAKES",
    "PERF_OVERLAY", "PHONE_PHOTOS", "PHOTO_FLASH", "PIPELINE_CACHE_DIR", "PIPELINE_RELEASE", "PIPELINE_WORKERS", "PLACED_FILLS", "PORT_CONSTANTS",
    "POSTFX_GRID", "POSTFX_GUIDE", "POSTFX_SAVED", "PRELOAD_JOBS", "PRETEND_RAM_MB", "PROBE_NEUTRAL", "PROFILE", "PROFILE_TRAIN", "PROMPTS",
    "PS_CREATE_SELECT", "QUAD", "QUICKER_CONTROLS", "RADEON_BROKEN_POINTS", "RADEON_CABLES", "RADEON_COMPILER_GUARD", "RADEON_CURES", "RADEON_GATHERS", "RADEON_JOINS",
    "RADEON_KEEPS_HEAPS", "RADEON_KEPT", "RADEON_LONGER", "RADEON_MESH", "RADEON_OWN", "RADEON_PLANTS", "RADEON_TAILS", "RADEON_TEST", "RADEON_UNBUILT", "RADEON_WAVES", "RADEON_WRAPS", "RAIN_FIX",
    "RAIN_RANGE", "RAM_TRIM", "RAW_BY", "RAY_TRACING", "RECORD", "RECORDING_THREADS", "RECORD_GUARD", "RECORD_SIDE", "RECT_SKIP", "REFLEX", "RELAY",
    "RESIDENCY_RANK", "RESOLUTION", "ROOT_CONSTANTS", "ROOT_LISTS", "RR", "RRB", "RR_PRESET", "RR_RAW", "RR_SSS_GUIDE", "RT_STAYS_MAPPED", "SAMPLER_PLACES",
    "SAVE_BACKUP", "SAVE_WAIT", "SCENE", "SCENE_END", "SCENE_SHOTS", "SCREENSHOT_DIR", "SCREEN_OVERLAY", "SCRIPT_NULL", "SDL_PATH", "SECOND_QUEUE",
    "SHADER_LOOP_LIMIT", "SHADER_NONUNIFORM_HELPER", "SHADER_OPT", "SHADER_SAVE", "SHADOW_LIFT", "SHARPENER", "SHARPENING", "SIZE", "SKIN_CODE", "SKIP_BINK",
    "SKIP_INTRO", "SKIP_START", "SKIP_TITLE_ASSERTS", "SMALL_CARD", "SMALL_PC", "SMEM_VEC", "SOFT_VIEWS", "SOUND_TILES", "STACKS", "STALE_JOB_GUARD",
    "STREAMLINE_DIR", "STREAMLINE_LOG", "STREAM_BUDGET_MB", "STREAM_STOP_GUARD", "STRETCH", "SUBRENDER_WORKERS", "SUPERSAMPLING", "SUPERSAMPLING_MAX",
    "SUPERSAMPLING_STREAMLINE", "TEARING", "TEXSPK_PASS_MS", "TEXTURE_DETAIL", "TEXTURE_NO_WAIT", "TEXTURE_QUALITY", "TEXTURE_ROOM_PERCENT", "THIN",
    "TILES_CODE", "TITLE_DENOISERS", "TITLE_ENDS", "TITLE_PRIORITIES", "TRACE_FOV", "TRACY_FINE", "TRACY_WAIT", "TRAFFIC_DENSITY", "TROPHIES",
    "TROPHY_NOTICE", "TROPHY_PLACE", "TROPHY_SAMPLE", "TROPHY_SIZE", "TROPHY_VOLUME", "UI_PCT", "UI_PLANE_4K", "UPSCALER", "UPSCALER_SCALE", "USUAL_LIST",
    "VEHICLE_AUTO_CENTER", "VIEW_HEAP_SIZE", "VIGNETTE", "VSYNC", "WAIT_EVENTS", "WALK_KEY", "WALK_SCALE", "WARP", "WATER_FILTER", "WATER_LIGHT",
    "WAVE_UNIFORM_OPT", "WC_NO_BACK", "WEATHER", "WEATHER_FIX", "WHAT_LIMITS_FPS", "WHEEL_HOLD", "WHEEL_SCROLL_INVERT", "WHEEL_SENS", "WIDE_LOADS",
    "XESS_PATH",
];
/// The words that a switch's value may be. For any other text it only says that the switch is set.
const VALUES: [&str; 36] = [
    "on", "off", "yes", "no", "true", "false", "auto", "all", "none", "own", "unlimited", "series-x", "series-s", "quality", "balanced", "performance", "ultra", "native", "dlaa",
    "dlss", "fsr", "xess", "low", "medium", "high", "look", "clear", "once", "one", "turns", "faults", "split", "ccd",
    "rays-on", "rays-off", "test",
];

pub(super) fn switches(all: impl Iterator<Item = (String, String)>) -> Said {
    let (mut set, mut others) = (Vec::new(), 0u32);
    for (name, value) in all {
        let Some(short) = name.strip_prefix("XIAOHU_NATIVE_") else { continue };
        match SWITCHES.iter().find(|known| **known == short) {
            Some(&known) if is_somebodys(known) => set.push((known, if value.trim().is_empty() { said!("nothing") } else { said!("(set)") })),
            Some(&known) => set.push((known, value_of(&value))),
            None => others += 1,
        }
    }
    set.sort_by_key(|one| one.0);
    let mut all: Vec<Said> = set.into_iter().map(|(name, value)| said!("{}={}", name, value)).collect();
    all.extend((others != 0).then(|| said!("{} others", others)));
    if all.is_empty() { said!("none") } else { Said::joined(all, "; ") }
}

/// Whether a switch names a folder, a file or somebody's profile: of those a record only says that they are set, also where the value is a number.
fn is_somebodys(switch: &str) -> bool {
    ["_DIR", "_PATH", "_FILE", "_SRC", "_INI", "_LINES", "_PLAY"].iter().any(|end| switch.ends_with(end)) || ["PROFILE", "HOME", "DATA_DIR", "CACHE_DIR", "INPUT_SCRIPT", "FORMS_FROM", "FORMS_TO"].contains(&switch)
}

/// A word of [`VALUES`], a number of a few digits, a size; else that something is set.
fn value_of(value: &str) -> Said {
    let value = value.trim();
    let short = |s: &str| (1..=5).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit());
    let whole = |s: &str| short(s).then(|| s.parse::<u32>().ok()).flatten();
    if value.is_empty() {
        return said!("nothing");
    }
    if let Some(known) = VALUES.iter().find(|known| known.eq_ignore_ascii_case(value)) {
        return said!("{}", *known);
    }
    if let Some(n) = whole(value) {
        return said!("{}", n);
    }
    if let Some(n) = value.strip_prefix('#').and_then(whole) {
        return said!("#{}", n);
    }
    if let Some((w, h)) = value.split_once('x').and_then(|(w, h)| Some((whole(w)?, whole(h)?))) {
        return said!("{}x{}", w, h);
    }
    let (sign, rest) = value.strip_prefix('-').map_or((1.0, value), |rest| (-1.0, rest));
    let parts = rest.split_once('.').map_or(short(rest), |(a, b)| short(a) && short(b));
    match rest.parse::<f64>() {
        Ok(n) if parts => said!("{}", sign * n),
        _ => said!("(set)"),
    }
}

/// The player's settings: the names are those of the table of options, and so are the words of their values.
pub(super) fn settings<'a>(all: impl Iterator<Item = &'a (&'a str, String)>) -> Said {
    let known = all.filter_map(|(key, value)| {
        let def = xiaohu_native_game::settings::SETTINGS.iter().find(|def| def.key == *key)?;
        let value = def.choices.iter().find(|choice| choice.text == value).map_or_else(|| value_of(value), |choice| said!("{}", choice.text));
        Some(said!("{}={}", def.key, value))
    });
    Said::joined(known, "; ")
}

// ---- The card, the pack, modules ---------------------------------------------------------------------------------------------------------

const CARDS: [&str; 40] = [
    "AMD", "Radeon", "Radeon(TM)", "(TM)", "RX", "XT", "XTX", "GRE", "Pro", "PRO", "Vega", "Graphics", "GPU", "Laptop", "Mobile", "M", "S", "D", "Series", "W", "Custom", "NVIDIA",
    "GeForce", "GTX", "RTX", "Ti", "SUPER", "Super", "Max-Q", "Quadro", "Ada", "Generation", "Intel", "Intel(R)", "Arc", "Arc(TM)", "Iris(R)", "Xe", "UHD", "Microsoft",
];

/// The card's name if every word of it is one of a card's name. (An adapter another program made may be called anything; the numbers beside it say what it is.)
pub(super) fn card(name: &str) -> Said {
    let word = |word: &str| {
        if let Some(known) = CARDS.iter().find(|known| **known == word) {
            return Some(said!("{}", *known));
        }
        // (A model: three or four digits, with a letter in front or behind.)
        const FRONT: [&str; 4] = ["", "A", "B", "W"];
        const BEHIND: [&str; 6] = ["", "M", "S", "D", "G", "X"];
        FRONT.into_iter().flat_map(|front| BEHIND.map(|behind| (front, behind))).find_map(|(front, behind)| {
            let digits = word.strip_prefix(front)?.strip_suffix(behind)?;
            let n = digits.parse::<u32>().ok().filter(|_| matches!(digits.len(), 3 | 4) && !digits.starts_with(['+', '0']))?;
            Some(said!("{}{}{}", front, n, behind))
        })
    };
    // (One number at the most: more of them are no card's name.)
    let numbers = name.split_whitespace().filter(|word| word.bytes().filter(u8::is_ascii_digit).count() >= 3).count();
    let all: Option<Vec<Said>> = name.split_whitespace().map(word).collect::<Option<_>>().filter(|_| numbers <= 1);
    all.filter(|all| !all.is_empty()).map_or_else(|| said!("a name that is not on the list"), |all| Said::joined(all, " "))
}

/// The driver's version: four numbers.
pub(super) fn version(text: &str) -> Said {
    let all: Option<Vec<Said>> = text.split('.').map(|n| Some(said!("{}", n.parse::<u16>().ok()?))).collect();
    all.filter(|all| all.len() == 4).map_or_else(|| said!("unknown"), |all| Said::joined(all, "."))
}

/// What a pack was made for (`render.pack.from`: a sum, the word for the card, a version, the bytes).
pub(super) fn pack(from: &str) -> Said {
    const PARTS: [&str; 13] = ["amd", "nvidia", "intel", "other", "rdna2", "rdna3", "rdna4", "later", "without", "rays", "16", "32", "64"];
    let part = |part: &str| {
        let own = part.strip_prefix("other").filter(|n| (1..=8).contains(&n.len()));
        match PARTS.iter().find(|known| **known == part) {
            Some(&known) => said!("{}", known),
            None => own.and_then(|n| u32::from_str_radix(n, 16).ok()).map_or_else(|| said!("?"), |n| said!("other{:x}", n)),
        }
    };
    let mut words = from.split_whitespace().skip(1);
    let card = Said::joined(words.next().unwrap_or_default().split('-').take(8).map(part), "-");
    let numbers = words.take(2).map(|n| n.parse::<u64>().map_or_else(|_| said!("?"), |n| said!("{}", n)));
    Said::joined(std::iter::once(card).chain(numbers), " ")
}

/// The modules a crash may be in that say something.
const MODULES: [&str; 26] = [
    "xiaohu-native.exe", "nxiaohu.exe", "xiaohu_native.dll", "ntdll.dll", "kernel32.dll", "kernelbase.dll", "ucrtbase.dll", "vcruntime140.dll", "msvcp140.dll", "d3d12.dll", "d3d12core.dll", "dxgi.dll",
    "dxcompiler.dll", "amdxc64.dll", "amdxcffx64.dll", "atidxx64.dll", "amdxx64.dll", "nvwgf2umx.dll", "nvgpucomp64.dll", "nvngx_dlss.dll", "amd_fidelityfx_dx12.dll",
    "amd_fidelityfx_loader_dx12.dll", "amd_fidelityfx_upscaler_dx12.dll", "amd_fidelityfx_framegeneration_dx12.dll", "libxess.dll", "sl.interposer.dll",
];

/// Where a crash was, of `<module>+0x<how far>`.
pub(super) fn module(place: &str) -> Said {
    let (path, at) = place.rsplit_once("+0x").unwrap_or((place, ""));
    let name = path.rsplit(['\\', '/']).next().unwrap_or_default();
    let known = MODULES.iter().find(|known| known.eq_ignore_ascii_case(name)).map_or("another module", |known| *known);
    u64::from_str_radix(at, 16).map_or_else(|_| said!("{}", known), |at| said!("{}+{:#x}", known, at))
}

/// Why the game ends in good order: what those who end it say.
const ENDS: [&str; 9] = [
    "the menu starts the game again", "the menu closes the game", "the player leaves by the menu", "its window is gone", "the scene has ended", "the window was closed",
    "it begins anew", "the player has it begin again", "a pipeline the driver finds no end with, which could not be put on the list",
];
pub(super) fn end(why: &str) -> &'static str {
    if let Some(known) = ENDS.iter().find(|known| **known == why) {
        return known;
    }
    // (`render/parked.rs`: the count or seconds stand in the log.)
    if why.starts_with("AMD's compiler crashed ") {
        return "AMD's compiler crashed too often";
    }
    if why.starts_with("since AMD's compiler crashed a pipeline has been in hand for ") {
        return "a pipeline stood in AMD's compiler after a crash";
    }
    "the log says why"
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What may come from outside, with somebody's name, folder or address in it, spelt in many ways.
    const OUTSIDE: [&str; 34] = [
        r"C:\Users\Jane Doe\secret", r"cannot open C:\Users\Jane;Secret Folder\file: denied", "open Users/JaneDoe/Private/mod.dll", "open /2026/Private/key.bin", "/_secrets/a",
        r"My Private Folder\sub\a.dll", r"\\JANE-PC\share\x", r"\\?\C:\Jane", "file:///C:/Jane", "~/jane", "peer '192.168.1.5' failed", "192.168.1.5/24", "{192.168.1.5}",
        "192.168.1.5:8080", "fe80::1a2b:3c4d%eth0", "2001:db8::1/64", "::2001:db8:1", "[fe80::1]:80", "jane@mail.example", "Overlay of jane", "JanePC virtual display", "Jane123",
        "_jane", "jane.smith", "JANE-GAMING", "Übel", "Doe,Jane", "jane=1", "cs=jane", "tex1:Jane", "Das Gerät von Jane wurde entfernt", "00:1a:2b:3c:4d:5e", "S-1-5-21-1004336348-1177238915",
        "123456789.987654321",
    ];

    fn is_clean(said: &Said) -> bool {
        let said = said.to_string().to_lowercase();
        ["jane", "doe", "smith", "secret", "private", "folder", "gaming", "übel", "168", "fe80", "2001", "db8", "mail", "share", "2026", "1a", "1004336348", "987654321", "\\", "/", "@"]
            .iter()
            .all(|word| !said.contains(word))
    }

    #[test]
    fn nothing_from_outside_comes_into_a_record() {
        for text in OUTSIDE {
            let place = format!("{text}+0x12");
            let from = format!("0123 {text} 5 {text}");
            let setting = ("no_such_option", text.to_owned());
            let real = (xiaohu_native_game::settings::SETTINGS[0].key, text.to_owned());
            let set = |name: &str| (name.to_owned(), text.to_owned());
            let names = [set("XIAOHU_NATIVE_ADAPTER"), set("XIAOHU_NATIVE_PC_RENDER_PREPARE"), set("XIAOHU_NATIVE_NOT_ONE_OF_OURS"), set("JANE"), (format!("XIAOHU_NATIVE_{text}"), "1".into())];
            let all = [listed(text), listed(&format!("in play: {text} (0x80070057)")), card(text), card(&format!("AMD Radeon {text}")), version(text), pack(&from), module(text), module(&place)];
            let all = all.into_iter().chain([settings([setting, real].iter()), switches(names.into_iter()), value_of(text), said!("{}", end(text))]);
            all.for_each(|said| assert!(is_clean(&said), "{text} -> {said}"));
            assert!(code(text).is_none(), "{text}");
        }
    }

    #[test]
    fn what_a_record_is_for_stays_in_it() {
        let whole = [
            "; a list of the PC renderer was begun and not ended: 16 of its 40 pieces had ended, 17 were begun; it was at the only piece under way, of \"draw ms=da22b2adfd4f76d3 ps=b37565055f2f7d3b\"; there: [17 HERE cs=39f0e9aeb156a61c and later ones]",
            "; 3 lists of which nothing was begun",
            "; by our marks every list of the game's work had ended: it was at something of the window's, at generated pictures, or at nothing",
            "; it could not read 0x1234abcd: the title's 0x12000 in the window of 0x10000 that begins 1 granules early: no memory of its own, held by 0, nothing is shown there, the frames' data",
            "the title's own memory at 0x10, shown in place (0x1 to 0x2)",
            "0x5 bytes before the heap of views; in the heap of samplers, place 5; behind the end of the heap of views, as place 5 of 7",
            "; there now: nothing; gone lately: one (kind 5), one (kind 6)",
            "; no address it could not read; addresses of the card's: the title's own memory at 0x1 to 0x2, 3 more; windows at 0x1 to 0x2",
            "; the runtime keeps nothing; nothing of an address it could not read (0x887a0004)",
            "the card is there, and its queues have come to signal 1 of 1; 0, and somebody is just handing it work; 0 of 0",
            "the card is gone (0x887a0005), and its queues have come to signal 1 of 1",
            "8000 of 15000 MiB on the card, 900 beside it (20 MiB of the card's moved out by Windows)",
            "own 900 MiB, 5000 of 32000 free, Windows can give 9000, 0 threads wait for memory",
            "Windows does not say how much memory there is",
            "the card's time per frame over 32 frames (0 lists had no clock): the graphics queue worked 14.50 ms of 16.10 in 30 lists, 1.20 ms of it in 9 kinds more than these: | 3.000 ms (12.0x) draws ms=da22b2adfd4f76d3 to [tex46:Target tex34:DepthRead] | 0.500 ms (1.0x) lists of our own; the compute queue worked 0.50 ms of 0.60 in 2 lists, 0.00 ms of it in 0 kinds more than these:;",
            "back to the layouts between lists", "structures for rays", "clears", "copies", "rows for the title's processor", "our own: FSR", "our own: DLSS", "our own: Ray Reconstruction",
            "our own: sharpening", "our own: copies for pictures in between", "build 0x10 kind 1 of 5 flags 0x4 again", "draw vs=da22b2adfd4f76d3 of a size the card had not read yet", "of 300 x 2",
            "of 1 x 2 x 3 groups", "for now: in play: mesh da22b2adfd4f76d3 with pixel da22b2adfd4f76d3", "vertex da22b2adfd4f76d3 with the quad mask alone",
            "refused 0x887A0005: compute 0102030405060708 (build deadbeef)",
            "refused without a number: compute 0102030405060708 (build deadbeef)",
            "endless: compute 0102030405060708",
            "refused 0x887A0005: compute 0102030405060708 (build 00c0ffee)",
            "broken: nowhere",
        ];
        whole.iter().for_each(|text| assert_eq!(listed(text).to_string(), **text));
        let elsewhere = ["deadbeef", "build deadbeef", "(build cafe)", "(build jane1234)"].map(|text| listed(text).to_string());
        assert_eq!(elsewhere, ["?", "build ?", "(build ?", "(build ?"]);
        assert_eq!(code("compute 0102: the driver refuses it: Falscher Parameter. (0x80070057)"), Some(0x8007_0057));
        assert_eq!(code("at 0x00007ff812345678"), None);
        assert_eq!(code("at 0x00007ff812345678 (0x80070057)"), Some(0x8007_0057));
        let names = ["AMD Radeon RX 7800 XT", "AMD Radeon(TM) 780M Graphics", "NVIDIA GeForce RTX 4070", "AMD Radeon RX 7900 GRE", "Intel(R) Arc(TM) B580 Graphics", "AMD Radeon RX 6600M"];
        names.iter().for_each(|name| assert_eq!(card(name).to_string(), **name));
        assert_eq!([card("AMD Radeon of somebody"), card("AMD Radeon RX 6800 4829 1038")], [said!("a name that is not on the list"), said!("a name that is not on the list")]);
        let set = [("PROFILE", "48291"), ("DATA_DIR", "test"), ("HOME", " ")].map(|(name, value)| (format!("XIAOHU_NATIVE_{name}"), value.to_owned()));
        assert_eq!(switches(set.into_iter()).to_string(), "DATA_DIR=(set); HOME=nothing; PROFILE=(set)");
        assert_eq!((version("32.0.21013.1000"), version("1.2.3")), (said!("32.0.21013.1000"), said!("unknown")));
        assert_eq!(pack("0123 amd-64-rdna4-other1f0 9 1265410758").to_string(), "amd-64-rdna4-other1f0 9 1265410758");
        assert_eq!([module(r"C:\Windows\amdxc64.dll+0x12"), module("Xiaohu-Native.exe+0xabc"), module("0x55")], [said!("amdxc64.dll+0x12"), said!("xiaohu-native.exe+0xabc"), said!("another module")]);
        assert_eq!(
            [module("xiaohu_native.dll+0x10"), module(r"C:\fsr\amd_fidelityfx_upscaler_dx12.dll+0x20"), module("AMD_FidelityFX_FrameGeneration_DX12.dll+0x30")],
            [said!("xiaohu_native.dll+0x10"), said!("amd_fidelityfx_upscaler_dx12.dll+0x20"), said!("amd_fidelityfx_framegeneration_dx12.dll+0x30")]
        );
        assert_eq!((end("the window was closed"), end("Jane did")), ("the window was closed", "the log says why"));
        assert_eq!(
            (end("AMD's compiler crashed 5 times"), end("since AMD's compiler crashed a pipeline has been in hand for 120 s")),
            ("AMD's compiler crashed too often", "a pipeline stood in AMD's compiler after a crash")
        );
    }

    #[test]
    fn a_switch_has_its_name_and_a_value_of_ours() {
        let set = [("RADEON_TEST", "1"), ("ADAPTER", "#2"), ("SIZE", "2560x1440"), ("CORES", "CCD"), ("UPSCALER_SCALE", "0.58"), ("DATA_DIR", r"C:\x"), ("MIP_BIAS", "-1"), ("HOME", ""), ("NOT_ONE", "1"), ("KIND", "192,168")];
        let said = switches(set.iter().map(|(name, value)| (format!("XIAOHU_NATIVE_{name}"), (*value).to_owned())));
        let want = "ADAPTER=#2; CORES=ccd; DATA_DIR=(set); HOME=nothing; KIND=(set); MIP_BIAS=-1; RADEON_TEST=1; SIZE=2560x1440; UPSCALER_SCALE=0.58; 1 others";
        assert_eq!((said.to_string().as_str(), switches(std::iter::empty())), (want, said!("none")));
        let def = xiaohu_native_game::settings::SETTINGS.iter().find(|def| !def.choices.is_empty()).unwrap();
        assert_eq!(settings([(def.key, def.choices[0].text.to_owned())].iter()), said!("{}={}", def.key, def.choices[0].text));
    }

    #[test]
    fn a_form_names_nothing_in_its_braces() {
        assert!(is_bare("{} of {:.1} {{x}} {:#x}") && !is_bare("{name}") && !is_bare("{0}") && !is_bare("{"));
    }
}
