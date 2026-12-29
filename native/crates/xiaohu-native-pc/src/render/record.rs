//! A record of one run on a card nobody here has, for whoever asked for it (`XIAOHU_NATIVE_RECORD=<word>`; the word stands in the file's name). A player
//! with such a card tries a build once. What that one run can tell has to be in one file then: which card, what it met, what it was at when it was lost.
//!
//! The file lies beside the log: `record-<word>-<time>.txt` of the game, `record-setup-<time>.txt` of the program that only compiles pipelines (one that
//! is started again after a crash goes on in the same). A line is the seconds since the start, a kind, and what there is to say: words of this program and
//! numbers, and never a text that came from outside ([`words`]). What the driver or Windows said in full is in the log.
//!
//! Who has a line hands it to a thread that writes: no thread that records waits for the disk. That thread has the disk keep it every two seconds: a PC
//! that stands still for good leaves all but its last moments. A file has a largest size ([`MOST`]).
//!
//! The record costs some speed: while the game loads and for the first minutes of the world every draw and dispatch has a mark that the card writes when it
//! comes there ([`super::crash`]), after that few have one; and now and then all work has timestamps ([`super::clock`]). Without the variable every function
//! here returns at once.
use std::collections::HashSet;
use std::fs::{File, OpenOptions};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, sync_channel};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant, SystemTime};

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::DXGI_ADAPTER_DESC1;
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::core::{s, w};

use super::card::Radeon;
use super::compiled::Name;
pub(super) use words::{Said, listed, said};

pub(super) mod words;

const ASKED: &str = "XIAOHU_NATIVE_RECORD";
/// What whoever starts this program knows of the one before it, which crashed.
const BEFORE: &str = "XIAOHU_NATIVE_RECORD_BEFORE";
/// The word of the program that only compiles.
const SETUP: &str = "setup";
/// So many of a word stay, and none for longer.
const STAY: usize = 10;
const DAYS: Duration = Duration::from_secs(14 * 24 * 3600);
/// A setup that is younger than this is the same one, begun again after a crash.
const SAME: Duration = Duration::from_secs(600);
/// So often the disk is made to have all of it, and so often there is a line though nothing happens.
const KEPT: Duration = Duration::from_secs(2);
const ALIVE: Duration = Duration::from_secs(10);
/// A pipeline that takes the driver this long is named while it does.
const LONG: Duration = Duration::from_secs(5);
/// After so long in the world the marks are few.
const MANY_MARKS: Duration = Duration::from_secs(120);

/// A file grows no further than this. (Hours of play come to about one.) What is said at the end stands behind it all the same.
const MOST: u64 = 8 << 20;
/// So many lines may wait for the disk. More are left out, and counted.
const WAITING: usize = 8192;
/// How long the end of the game waits for them.
const AT_THE_END: Duration = Duration::from_secs(1);

struct Record {
    to: SyncSender<Out>,
    /// For what is said at the end, if the thread that writes does not answer.
    file: File,
    began: Instant,
    setup: bool,
    left_out: AtomicU64,
}

/// What the thread that writes is given.
enum Out {
    Line(String),
    /// The last lines there may be: on the disk at once, and then it says so.
    Now(String, SyncSender<()>),
}

/// The lines that are there once, by their sums: programs seen, pipelines refused.
static SEEN: Mutex<Option<HashSet<u64>>> = Mutex::new(None);
/// What the driver compiles now, since when.
static NOW: Mutex<Vec<(Name, Said, Instant)>> = Mutex::new(Vec::new());
/// Frames of the engine's, the microseconds since the start the last one ended at, and the longest since the last line.
static FRAMES: AtomicU64 = AtomicU64::new(0);
static LAST: AtomicU64 = AtomicU64::new(0);
static LONGEST: AtomicU64 = AtomicU64::new(0);

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

fn there() -> Option<&'static Record> {
    static RECORD: OnceLock<Option<Record>> = OnceLock::new();
    RECORD.get_or_init(begins).as_ref()
}

/// Whether a record is kept.
#[inline]
pub(super) fn on() -> bool {
    there().is_some()
}

/// Whether what the card is at is to be known for it: in the game, not where pipelines are only compiled. (Under Wine nothing outlives the card.)
pub(super) fn keeps() -> bool {
    there().is_some_and(|r| !r.setup) && !crate::panels::on_wine()
}

/// The word that was asked for, as it stands in the file's name: one of ours, whatever else somebody wrote.
fn word(said: &str) -> Option<&'static str> {
    match &*said.trim().to_ascii_lowercase() {
        "" | "0" | "off" | "no" | "false" => None,
        "rays-on" => Some("rays-on"),
        "rays-off" => Some("rays-off"),
        "test" => Some("test"),
        _ => Some("run"),
    }
}

fn begins() -> Option<Record> {
    let word = word(&std::env::var(ASKED).ok()?)?;
    let setup = super::prepare::only_compiles().is_some();
    let kind = if setup { SETUP } else { word };
    let Some(folder) = std::env::var_os("XIAOHU_NATIVE_LOG_FILE").map(PathBuf::from).and_then(|log| Some(log.parent()?.to_owned())) else {
        tracing::warn!("PC renderer: no record is kept: nobody said where the log goes ({ASKED})");
        return None;
    };
    let made = tidied(&folder, kind, SystemTime::now()).filter(|_| setup);
    let path = made.unwrap_or_else(|| folder.join(format!("record-{kind}-{}.txt", time())));
    let file = match OpenOptions::new().append(true).create(true).open(&path) {
        Ok(file) => file,
        Err(why) => {
            tracing::warn!("PC renderer: no record is kept: {why} ({ASKED})");
            return None;
        }
    };
    tracing::info!("PC renderer: a record of this run is kept beside the log ({ASKED}={word}); it costs speed");
    let (to, from) = sync_channel(WAITING);
    let own = file.try_clone().ok()?;
    let thread = std::thread::Builder::new().name("pc-record".into()).spawn(move || writes(own, &from, MOST));
    if thread.is_err() {
        return None;
    }
    let record = Record { to, file, began: Instant::now(), setup, left_out: AtomicU64::new(0) };
    let commit: &'static str = option_env!("XIAOHU_NATIVE_COMMIT").or(option_env!("XIAOHU_NATIVE_BUILD_ID")).unwrap_or("dev");
    record.line("begins", said!("record of form 1; word {}; {}; {}; build {}", word, if setup { "pipelines are compiled" } else { "the game" }, time(), commit));
    if let Ok(before) = std::env::var(BEFORE) {
        record.line("before", died(&before));
    }
    record.line("switches", words::switches(std::env::vars_os().filter_map(|(name, value)| Some((name.into_string().ok()?, value.to_string_lossy().into_owned())))));
    Some(record)
}

/// What the next process is told of the one that crashed ([`BEFORE`]): the code, and how many were made, of how many.
pub(super) fn to_tell(code: u32, made: u32, missing: u32) -> String {
    format!("{code:x} {made} {missing}")
}

fn died(before: &str) -> Said {
    let mut all = before.split_whitespace();
    let code = all.next().and_then(|code| u32::from_str_radix(code, 16).ok());
    let [made, missing] = [(); 2].map(|()| all.next().and_then(|n| n.parse::<u32>().ok()));
    match (code, made, missing) {
        (Some(code), Some(made), Some(missing)) => crashed(code, made, missing),
        _ => said!("crashed, and nobody says how"),
    }
}

/// A process that compiles, and crashed.
pub(super) fn crashed(code: u32, made: u32, missing: u32) -> Said {
    said!("crashed ({:#010x}), {} of {} made", code, made, missing)
}

/// Writes what comes, and has the disk keep it now and then.
fn writes(mut file: File, from: &Receiver<Out>, most: u64) {
    let mut bytes = file.metadata().map_or(0, |of| of.len());
    let (mut is_full, mut waits, mut kept) = (bytes >= most, false, Instant::now());
    loop {
        match from.recv_timeout(KEPT) {
            Ok(Out::Line(line)) if bytes + line.len() as u64 <= most => {
                let _ = file.write_all(line.as_bytes());
                bytes += line.len() as u64;
                waits = true;
            }
            Ok(Out::Line(_)) => {
                if !std::mem::replace(&mut is_full, true) {
                    let _ = file.write_all(b"    0.000  full      nothing more is written but the end\n");
                }
            }
            Ok(Out::Now(lines, done)) => {
                if !lines.is_empty() {
                    let _ = file.write_all(lines.as_bytes());
                }
                let _ = file.sync_all();
                let _ = done.try_send(());
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        if waits && kept.elapsed() >= KEPT {
            let _ = file.sync_data();
            (waits, kept) = (false, Instant::now());
        }
    }
}

/// The time of day, as it can stand in a file's name.
fn time() -> Said {
    // SAFETY: noughts are one; the call fills it.
    let t = unsafe {
        let mut t = std::mem::zeroed();
        windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t);
        t
    };
    said!("{:04}{:02}{:02}-{:02}{:02}{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)
}

/// Old records of this kind go. The newest one, if it is so young that a setup begun again goes on in it.
fn tidied(folder: &Path, kind: &str, now: SystemTime) -> Option<PathBuf> {
    let (head, end) = (format!("record-{kind}-"), ".txt");
    // (By the whole form: the word of one may begin another's.)
    let is_one = |name: &str| name.strip_prefix(&head).and_then(|rest| rest.strip_suffix(end)).is_some_and(|time| time.len() == 15 && time.bytes().all(|b| b.is_ascii_digit() || b == b'-'));
    let mut all: Vec<(String, PathBuf, Duration)> = std::fs::read_dir(folder)
        .ok()?
        .flatten()
        .filter_map(|file| {
            let name = file.file_name().into_string().ok().filter(|name| is_one(name))?;
            let age = file.metadata().ok()?.modified().ok().and_then(|then| now.duration_since(then).ok()).unwrap_or_default();
            Some((name, file.path(), age))
        })
        .collect();
    all.sort_by(|a, b| b.0.cmp(&a.0));
    // (One more comes.)
    for (_, path, _) in all.iter().enumerate().filter(|(i, one)| *i + 1 >= STAY || one.2 > DAYS).map(|(_, one)| one) {
        let _ = std::fs::remove_file(path);
    }
    all.into_iter().next().filter(|one| one.2 < SAME).map(|one| one.1)
}

impl Record {
    fn text(&self, kind: &'static str, said: &Said) -> String {
        format!("{:9.3}  {kind:<8}  {said}\n", self.began.elapsed().as_secs_f64())
    }

    fn line(&self, kind: &'static str, said: Said) {
        if self.to.try_send(Out::Line(self.text(kind, &said))).is_err() {
            self.left_out.fetch_add(1, Relaxed);
        }
    }

    /// Lines that may be the last: they are on the disk when this comes back, or after a second.
    fn now(&self, kind: &'static str, all: &[Said]) {
        let lines: String = all.iter().map(|said| self.text(kind, said)).collect();
        let (done, is_done) = sync_channel(1);
        if self.to.try_send(Out::Now(lines.clone(), done)).is_err() || is_done.recv_timeout(AT_THE_END).is_err() {
            // (Rather twice than not at all.)
            let _ = (&self.file).write_all(lines.as_bytes());
        }
    }

    /// Waits for every queued line to reach the disk, for [`AT_THE_END`] at the most.
    fn flush(&self) {
        let (done, is_done) = sync_channel(1);
        if self.to.try_send(Out::Now(String::new(), done)).is_ok() {
            let _ = is_done.recv_timeout(AT_THE_END);
        }
    }
}

/// A line of this kind.
pub(super) fn line(kind: &'static str, said: Said) {
    if let Some(r) = there() {
        r.line(kind, said);
    }
}

/// Whether nobody has said that yet.
fn is_new(said: &Said) -> bool {
    let mut sum = DefaultHasher::new();
    said.hash(&mut sum);
    lock(&SEEN).get_or_insert_default().insert(sum.finish())
}

/// The player's settings that are not as they come.
pub(crate) fn settings<'a>(all: impl Iterator<Item = &'a (&'a str, String)>) {
    if on() {
        line("settings", words::settings(all));
    }
}

/// What the device says about one group of what it can; none: it does not know the group.
///
/// # Safety
/// `T` is the structure for `group`.
unsafe fn asked<T: Default>(device: &ID3D12Device, group: D3D12_FEATURE) -> Option<T> {
    let mut said = T::default();
    // SAFETY: the caller's: a structure of the size the query writes.
    unsafe { device.CheckFeatureSupport(group, (&raw mut said).cast(), size_of::<T>() as u32) }.is_ok().then_some(said)
}

/// The renderer has its card: what that is, and all that might matter of what it can.
pub(super) fn card(said: &DXGI_ADAPTER_DESC1, driver: &str) {
    let (Some(r), Some(card)) = (there(), super::card::get()) else { return };
    let mib = |bytes: usize| bytes >> 20;
    let name = String::from_utf16_lossy(&said.Description);
    let kind = match super::card::radeon() {
        Some(Radeon::Rdna2) => "RX 6000 or of its time",
        Some(Radeon::Rdna3) => "RX 7000 or of its time",
        Some(Radeon::Later) => "a Radeon of another time",
        None => "no Radeon",
    };
    r.line(
        "card",
        said!(
            "{}; {:04x}:{:04x}, board {:08x}, revision {:02x}; driver {}; {} MiB of its own, {} of the PC's kept for it, {} shared; {}",
            words::card(name.trim_end_matches('\0')),
            said.VendorId,
            said.DeviceId,
            said.SubSysId,
            said.Revision,
            words::version(driver),
            mib(said.DedicatedVideoMemory),
            mib(said.DedicatedSystemMemory),
            mib(said.SharedSystemMemory),
            kind,
        ),
    );
    r.line("can", Said::joined(can(&card.device), "; "));
    let ram = crate::system::ram::now().map_or_else(|| said!("unknown"), |ram| said!("{} MiB, {} free, Windows can give {} more", ram.all >> 20, ram.free >> 20, ram.promise >> 20));
    let windows = crate::panels::windows_build().unwrap_or(0);
    r.line("pc", said!("Windows build {}; {} threads; memory {}; under Wine: {}; the runtime of Direct3D {}", windows, xiaohu_native_core::processors::usable(), ram, crate::panels::on_wine(), runtime()));
    r.line("mode", if super::crawl::by_copies() { said!("what the processor writes goes to the card by copies") } else { said!("the processor writes the card's memory in place, where it can") });
    r.line("pack", pack());
    static ONCE: AtomicBool = AtomicBool::new(false);
    if !ONCE.swap(true, Relaxed) {
        let _ = std::thread::Builder::new().name("pc-record-looks".into()).spawn(move || watch(r));
    }
}

/// What the pack was made for, its version and its bytes. (The word for the kind of card names the groups of a Radeon's programs that are otherwise than
/// usual.)
fn pack() -> Said {
    let from = std::env::current_exe().ok().and_then(|own| std::fs::read_to_string(own.with_file_name("render.pack.from")).ok());
    from.map_or_else(|| said!("nobody says what it was made for"), |from| words::pack(&from))
}

/// For the log's line about a lost card, which may be all a player can send: the pack, and what each thread of the driver's compiler had in hand.
pub(super) fn in_hand() -> String {
    if !remembers() {
        return String::new();
    }
    let all = compiling(Duration::ZERO);
    said!("; the pack: {}; the driver was compiling: {}", pack(), if all.is_empty() { said!("nothing") } else { Said::joined(all, ", ") }).to_string()
}

fn can(device: &ID3D12Device) -> Vec<Said> {
    let mut all = Vec::new();
    // (Later than the bindings: `D3D12_FEATURE_DATA_TIGHT_ALIGNMENT`, one number.)
    const TIGHT: D3D12_FEATURE = D3D12_FEATURE(54);
    let yes = |b: windows::core::BOOL| u8::from(b.as_bool());
    // SAFETY: plain queries, each with the structure it is for.
    unsafe {
        let mut model = D3D12_FEATURE_DATA_SHADER_MODEL { HighestShaderModel: D3D_SHADER_MODEL_6_8 };
        if device.CheckFeatureSupport(D3D12_FEATURE_SHADER_MODEL, (&raw mut model).cast(), size_of_val(&model) as u32).is_ok() {
            all.push(said!("programs {:x}", model.HighestShaderModel.0));
        }
        if let Some(o) = asked::<D3D12_FEATURE_DATA_D3D12_OPTIONS>(device, D3D12_FEATURE_D3D12_OPTIONS) {
            all.push(said!("binding {}; tiled {}; heaps {}; conservative {}", o.ResourceBindingTier.0, o.TiledResourcesTier.0, o.ResourceHeapTier.0, o.ConservativeRasterizationTier.0));
        }
        if let Some(o) = asked::<D3D12_FEATURE_DATA_D3D12_OPTIONS1>(device, D3D12_FEATURE_D3D12_OPTIONS1) {
            all.push(said!("waves {} to {}, {} lanes in all; 64-bit {}", o.WaveLaneCountMin, o.WaveLaneCountMax, o.TotalLaneCount, yes(o.Int64ShaderOps)));
        }
        if let Some(o) = asked::<D3D12_FEATURE_DATA_D3D12_OPTIONS3>(device, D3D12_FEATURE_D3D12_OPTIONS3) {
            // (Bit 0: lists for graphics, 2: for compute, 3: copies. Without its queue's bit the runtime cannot keep a list's commands.)
            all.push(said!("barycentrics {}; writes at once, by kind of list {:#x}; casts {}", yes(o.BarycentricsSupported), o.WriteBufferImmediateSupportFlags.0, yes(o.CastingFullyTypedFormatSupported)));
        }
        if let Some(o) = asked::<D3D12_FEATURE_DATA_D3D12_OPTIONS4>(device, D3D12_FEATURE_D3D12_OPTIONS4) {
            all.push(said!("16-bit {}", yes(o.Native16BitShaderOpsSupported)));
        }
        if let Some(o) = asked::<D3D12_FEATURE_DATA_D3D12_OPTIONS5>(device, D3D12_FEATURE_D3D12_OPTIONS5) {
            all.push(said!("rays {}; passes {}", o.RaytracingTier.0, o.RenderPassesTier.0));
        }
        if let Some(o) = asked::<D3D12_FEATURE_DATA_D3D12_OPTIONS6>(device, D3D12_FEATURE_D3D12_OPTIONS6) {
            all.push(said!("coarse shading {}", o.VariableShadingRateTier.0));
        }
        if let Some(o) = asked::<D3D12_FEATURE_DATA_D3D12_OPTIONS7>(device, D3D12_FEATURE_D3D12_OPTIONS7) {
            all.push(said!("mesh {}; feedback {}", o.MeshShaderTier.0, o.SamplerFeedbackTier.0));
        }
        if let Some(o) = asked::<D3D12_FEATURE_DATA_D3D12_OPTIONS9>(device, D3D12_FEATURE_D3D12_OPTIONS9) {
            all.push(said!("64-bit atomics on textures {}, in groups {}; slopes in mesh programs {}", yes(o.AtomicInt64OnTypedResourceSupported), yes(o.AtomicInt64OnGroupSharedSupported), yes(o.DerivativesInMeshAndAmplificationShadersSupported)));
        }
        if let Some(o) = asked::<D3D12_FEATURE_DATA_D3D12_OPTIONS11>(device, D3D12_FEATURE_D3D12_OPTIONS11) {
            all.push(said!("64-bit atomics through the heap {}", yes(o.AtomicInt64OnDescriptorHeapResourceSupported)));
        }
        if let Some(o) = asked::<D3D12_FEATURE_DATA_D3D12_OPTIONS12>(device, D3D12_FEATURE_D3D12_OPTIONS12) {
            all.push(said!("barriers {}; loose casts {}", yes(o.EnhancedBarriersSupported), yes(o.RelaxedFormatCastingSupported)));
        }
        if let Some(o) = asked::<D3D12_FEATURE_DATA_D3D12_OPTIONS14>(device, D3D12_FEATURE_D3D12_OPTIONS14) {
            all.push(said!("two stencil references {}", yes(o.IndependentFrontAndBackStencilRefMaskSupported)));
        }
        if let Some(o) = asked::<D3D12_FEATURE_DATA_D3D12_OPTIONS16>(device, D3D12_FEATURE_D3D12_OPTIONS16) {
            all.push(said!("the processor writes the card's memory {}", yes(o.GPUUploadHeapSupported)));
        }
        if let Some(o) = asked::<D3D12_FEATURE_DATA_D3D12_OPTIONS19>(device, D3D12_FEATURE_D3D12_OPTIONS19) {
            all.push(said!("views in a heap {}; samplers {}", o.MaxViewDescriptorHeapSize, o.MaxSamplerDescriptorHeapSize));
        }
        if let Some(o) = asked::<D3D12_FEATURE_DATA_D3D12_OPTIONS21>(device, D3D12_FEATURE_D3D12_OPTIONS21) {
            all.push(said!("work graphs {}; indirect {}", o.WorkGraphsTier.0, o.ExecuteIndirectTier.0));
        }
        if let Some(o) = asked::<D3D12_FEATURE_DATA_ARCHITECTURE1>(device, D3D12_FEATURE_ARCHITECTURE1) {
            all.push(said!("shares the PC's memory {}", yes(o.UMA)));
        }
        if let Some(o) = asked::<D3D12_FEATURE_DATA_EXISTING_HEAPS>(device, D3D12_FEATURE_EXISTING_HEAPS) {
            all.push(said!("heaps over the PC's memory {}", yes(o.Supported)));
        }
        if let Some(o) = asked::<D3D12_FEATURE_DATA_GPU_VIRTUAL_ADDRESS_SUPPORT>(device, D3D12_FEATURE_GPU_VIRTUAL_ADDRESS_SUPPORT) {
            all.push(said!("address bits {} a resource, {} a process", o.MaxGPUVirtualAddressBitsPerResource, o.MaxGPUVirtualAddressBitsPerProcess));
        }
        all.push(asked::<i32>(device, TIGHT).map_or_else(|| said!("tight alignment unknown"), |tier| said!("tight alignment {}", tier)));
    }
    all
}

/// The number of the runtime that is loaded, and when it was built.
fn runtime() -> Said {
    // SAFETY: a loaded module begins with its headers and stays loaded; the export is one number.
    unsafe {
        let Ok(core) = GetModuleHandleW(w!("D3D12Core.dll")) else { return said!("is Windows' own") };
        let at = |offset: usize| core.0.cast::<u8>().add(offset).cast::<u32>().read_unaligned();
        let number = GetProcAddress(core, s!("D3D12SDKVersion")).map_or(0, |at| (at as *const u32).read_unaligned());
        said!("{}, built {:08x}", number, at(at(0x3c) as usize + 8))
    }
}

/// Every pipeline's programs once, when the engine first comes with them: the last ones before a loss are what the card had not met before.
pub(super) fn uses(names: impl FnOnce() -> String) {
    let Some(r) = there() else { return };
    let names = listed(&names());
    if is_new(&names) {
        r.line("first", said!("{} (frame {})", names, FRAMES.load(Relaxed)));
    }
}

/// A pipeline there will not be. (Of the reason the code alone: the driver's sentence is in the log.)
pub(super) fn refused(programs: &impl std::fmt::Display, why: &str) {
    let Some(r) = there() else { return };
    let programs = listed(&programs.to_string());
    let said = match words::code(why) {
        Some(code) => said!("{}: error {:#010x}", programs, code),
        None => said!("{}: no code, the log says why", programs),
    };
    if is_new(&said) {
        r.line("refused", said);
    }
}

/// Whether it is remembered what the driver has in hand: for a record, and with AMD's cards for the log's line about a lost one, too.
fn remembers() -> bool {
    on() || super::card::is_amds()
}

/// The driver begins with this pipeline. (In play each has a line: there are few. A setup has a hundred thousand.)
pub(super) fn compiles(name: Name, of: &str) {
    if remembers() {
        lock(&NOW).push((name, listed(of), Instant::now()));
    }
    if let Some(r) = there().filter(|r| !r.setup) {
        r.line("compile", said!("{} ({:032x})", listed(of), name));
    }
}

/// It is through with it.
pub(super) fn compiled(name: Name) {
    if remembers() {
        let mut now = lock(&NOW);
        if let Some(at) = now.iter().position(|one| one.0 == name) {
            now.swap_remove(at);
        }
    }
}

/// How far a setup is, now and then.
pub(super) fn far(looked: u32, made: u32, missing: u32) {
    static SAID: Mutex<Option<Instant>> = Mutex::new(None);
    if !on() {
        return;
    }
    let mut said = lock(&SAID);
    if said.is_none_or(|then| then.elapsed() >= ALIVE) || missing > 0 && made == missing {
        *said = Some(Instant::now());
        line("setup", said!("{} looked at, {} of {} made; memory: {}", looked, made, missing, listed(&super::filling::line())));
    }
}

/// The engine's frame is over.
#[inline]
pub(super) fn frame() {
    if let Some(r) = there() {
        let now = r.began.elapsed().as_micros() as u64;
        let before = LAST.swap(now, Relaxed);
        if FRAMES.fetch_add(1, Relaxed) > 0 {
            LONGEST.fetch_max(now.saturating_sub(before), Relaxed);
        }
    }
}

/// The card is lost: Direct3D's code for it, and what is known, in our own words.
pub(super) fn lost(code: i32, known: &str) {
    let Some(r) = there() else { return };
    let code = code as u32;
    let why = match code {
        0x887a_0005 => "removed",
        0x887a_0006 => "hung",
        0x887a_0007 => "reset",
        0x887a_0020 => "an error in the driver",
        0x887a_0001 => "a call that is not allowed",
        _ => "another reason",
    };
    let mut all = vec![said!("after {} frames; the card's device is gone: {} ({:#010x}){}", FRAMES.load(Relaxed), why, code, listed(known))];
    all.extend(compiling(Duration::ZERO).into_iter().map(|one| said!("the driver was compiling {}", one)));
    all.extend(super::hooks::how_far().map(|far| listed(&far)));
    all.extend(super::card::memory().map(|memory| listed(&super::card::memory_line(memory))));
    r.now("LOST", &all);
}

/// The game ends in good order, for a reason one of ours gives.
pub(crate) fn ends(why: &str) {
    let Some(r) = there() else { return };
    r.now("ends", &[said!("{}", words::end(why))]);
}

/// The game ends otherwise.
pub(crate) fn ends_here(why: &'static str) {
    let Some(r) = there() else { return };
    let far = super::hooks::how_far().map(|far| listed(&far));
    r.now("ends", &std::iter::once(said!("{}", why)).chain(far).collect::<Vec<_>>());
}

/// The game or a library ends it with this code.
pub(crate) fn ends_by_itself(code: u32) {
    let Some(r) = there() else { return };
    r.now("ends", &[said!("the game ends itself ({:#x})", code)]);
}

/// The program crashed at `place`: a module, and how far into it.
pub(crate) fn crashes(place: &str) {
    let Some(r) = there() else { return };
    r.now("ends", &[said!("a crash at {}", words::module(place))]);
}

/// Has every line queued so far reach the disk before the process ends, waiting at most one second.
pub(crate) fn flush() {
    if let Some(r) = there() {
        r.flush();
    }
}

/// What the driver has been compiling for at least so long.
fn compiling(least: Duration) -> Vec<Said> {
    lock(&NOW).iter().filter(|one| one.2.elapsed() >= least).map(|(name, of, since)| said!("{} for {:.1} s ({:032x})", of.clone(), since.elapsed().as_secs_f64(), *name)).collect()
}

/// Says now and then how things are, also when no frame comes any more.
fn watch(r: &'static Record) {
    let (mut before, mut frames) = (Instant::now(), 0);
    let mut world: Option<Instant> = None;
    loop {
        std::thread::sleep(KEPT);
        if super::frames::world_drawn() && world.get_or_insert_with(Instant::now).elapsed() >= MANY_MARKS && super::crash::is_full() && !super::crash::by_windows() {
            super::crash::light();
            r.line("marks", said!("from here on at each change of targets and at every eighth dispatch"));
        }
        let past = before.elapsed();
        if past < ALIVE {
            continue;
        }
        before = Instant::now();
        compiling(LONG).into_iter().for_each(|one| r.line("slow", said!("the driver compiles {}", one)));
        let left_out = r.left_out.swap(0, Relaxed);
        if left_out != 0 {
            r.line("missing", said!("{} lines, for the disk was too slow", left_out));
        }
        if r.setup {
            continue;
        }
        let all = FRAMES.load(Relaxed);
        let (new, longest) = (all - frames, LONGEST.swap(0, Relaxed));
        frames = all;
        let quiet = (r.began.elapsed().as_micros() as u64).saturating_sub(LAST.load(Relaxed)) as f64 / 1e6;
        let how = if all > 0 && quiet >= KEPT.as_secs_f64() * 2.0 {
            said!("NO FRAME for {:.0} s; {}", quiet, listed(&super::hooks::how_far().unwrap_or_default()))
        } else {
            said!("{:.1} fps, longest {:.1} ms", new as f64 / past.as_secs_f64(), longest as f64 / 1e3)
        };
        let memory = super::card::memory().map(super::card::memory_line).unwrap_or_default();
        r.line("alive", said!("frame {}; {}; {}; in the world: {}", all, how, listed(&memory), super::frames::world_drawn()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_files_name_has_a_word_of_ours_alone() {
        assert_eq!([" rays-on ", "Rays-Off", "Jane Doe", r"..\x"].map(word), [Some("rays-on"), Some("rays-off"), Some("run"), Some("run")]);
        assert!(["", "0", " off", "no", "FALSE"].map(word).iter().all(Option::is_none));
    }

    #[test]
    fn what_the_next_process_is_told_is_numbers() {
        assert_eq!(died(&to_tell(0xc000_0005, 12, 40)), said!("crashed (0xc0000005), 12 of 40 made"));
        for text in ["", r"crashed in C:\Users\Jane, 1 of 2 made", "c0000005 12", "Jane 1 2"] {
            assert_eq!(died(text), said!("crashed, and nobody says how"));
        }
    }

    #[test]
    fn a_record_has_a_largest_size_and_the_end_is_in_it_all_the_same() {
        let at = std::env::temp_dir().join(format!("xiaohu_native_record_size_{}", std::process::id()));
        let file = OpenOptions::new().append(true).create(true).open(&at).unwrap();
        let (to, from) = sync_channel(WAITING);
        let r = Record { to, file: file.try_clone().unwrap(), began: Instant::now(), setup: false, left_out: AtomicU64::new(0) };
        let thread = std::thread::spawn(move || writes(file, &from, 2000));
        (0..200).for_each(|n| r.line("first", said!("line {}", n)));
        r.now("ends", &[said!("the end")]);
        drop(r);
        thread.join().unwrap();
        let text = std::fs::read_to_string(&at).unwrap();
        assert!(text.len() < 2200 && text.contains("line 0\n") && !text.contains("line 199"), "{text}");
        assert!(text.matches("nothing more is written").count() == 1 && text.ends_with("the end\n"), "{text}");
        std::fs::remove_file(&at).unwrap();
    }

    #[test]
    fn queued_lines_reach_the_disk_on_flush_within_a_second() {
        let at = std::env::temp_dir().join(format!("xiaohu_native_record_flush_{}", std::process::id()));
        let file = OpenOptions::new().append(true).create(true).open(&at).unwrap();
        let (to, from) = sync_channel(WAITING);
        let r = Record { to, file: file.try_clone().unwrap(), began: Instant::now(), setup: true, left_out: AtomicU64::new(0) };
        let thread = std::thread::spawn(move || writes(file, &from, MOST));
        r.line("broken", said!("endless: compute 0102030405060708"));
        let began = Instant::now();
        r.flush();
        assert!(began.elapsed() <= AT_THE_END);
        let text = std::fs::read_to_string(&at).unwrap();
        assert!(text.contains("endless: compute 0102030405060708\n"), "{text}");
        drop(r);
        thread.join().unwrap();
        std::fs::remove_file(&at).unwrap();

        // A writer that does not answer does not keep flush past AT_THE_END.
        let at = std::env::temp_dir().join(format!("xiaohu_native_record_flush_hung_{}", std::process::id()));
        let file = OpenOptions::new().append(true).create(true).open(&at).unwrap();
        let (to, _stuck) = sync_channel(2);
        let r = Record { to, file, began: Instant::now(), setup: true, left_out: AtomicU64::new(0) };
        let began = Instant::now();
        r.flush();
        assert!(began.elapsed() < AT_THE_END + Duration::from_millis(500));
        std::fs::remove_file(&at).unwrap();
    }

    /// What our own functions say comes through whole.
    #[test]
    fn the_words_of_our_own_functions_are_on_the_list() {
        for text in [super::super::filling::line(), super::super::card::memory_line([1 << 30, 8 << 30, 5 << 20])] {
            assert_eq!(listed(&text).to_string(), text);
        }
    }

    #[test]
    fn old_records_go_and_a_young_setup_goes_on() {
        let at = std::env::temp_dir().join(format!("xiaohu_native_record_{}", std::process::id()));
        std::fs::create_dir_all(&at).unwrap();
        let name = |kind: &str, n: usize| at.join(format!("record-{kind}-20281228-2315{n:02}.txt"));
        (0..12).for_each(|n| std::fs::write(name("rays", n), "").unwrap());
        // Another word that begins alike, and somebody else's file.
        let others = [name("rays-on", 1), at.join("record-rays-mine.txt"), at.join("native.log")];
        others.iter().for_each(|file| std::fs::write(file, "").unwrap());
        assert_eq!(tidied(&at, "rays", SystemTime::now()), Some(name("rays", 11)));
        assert_eq!((0..12).filter(|&n| name("rays", n).exists()).collect::<Vec<_>>(), (3..12).collect::<Vec<_>>());
        assert_eq!(tidied(&at, "rays", SystemTime::now() + SAME * 2), None);
        assert!(others.iter().all(|file| file.exists()));
        tidied(&at, "rays", SystemTime::now() + DAYS * 2);
        assert!((0..12).all(|n| !name("rays", n).exists()));
        std::fs::remove_dir_all(&at).unwrap();
    }

    #[test]
    fn what_the_card_can_is_told() {
        let Some(gpu) = super::super::testgpu::Gpu::get() else { return };
        let said = Said::joined(can(&gpu.device), "; ").to_string();
        assert!(["binding ", "waves ", "mesh ", "barriers 1", "tight alignment "].iter().all(|what| said.contains(what)), "{said}");
        assert!(gpu.complaints().is_empty(), "{:?}", gpu.complaints());
    }

    #[test]
    fn without_the_variable_nothing_is_kept() {
        if std::env::var_os(ASKED).is_none() {
            assert!(!on() && !keeps());
            uses(|| unreachable!("nobody asks for the names"));
            (compiles(1, "x"), compiled(1), far(1, 2, 3), frame(), lost(1, "x"), ends("x"), crashes("x"), refused(&"x", "y"), flush());
            assert!(lock(&NOW).is_empty() && FRAMES.load(Relaxed) == 0);
        }
    }
}
