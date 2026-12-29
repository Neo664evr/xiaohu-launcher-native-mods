//! Whether a card of this PC can draw what the native program asks of it, before anything is made for it: the same questions as the program's own
//! (`native/`'s `render/card.rs`), asked in a process of its own (`xiaohu-native native-card`), so that a driver that fails here ends
//! nobody else.

use std::io::Read;
use std::process::{Command, Stdio};
use std::time::Duration;

use anyhow::{Context, Result, bail};
use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_12_0;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::core::Interface;

const CAN: &str = "card: ";
const CANNOT: &str = "no card: ";
/// What it says on the way, for a crash before the answer: the card it asks now, a card that cannot do all of it, and where it crashed.
const ASKS: &str = "asks: ";
const REFUSED: &str = "refused: ";
const FAULT: &str = "fault: ";
/// In the answer, of a card without memory the processor writes in place: the native program copies what the processor writes to it, which is slower.
const BY_COPIES: &str = ", without Resizable BAR";
/// It takes a second at most, but on a busy PC, or while a virus scanner looks at a new `xiaohu-native.exe`, it took more than 30.
const PATIENCE: Duration = Duration::from_secs(120);

/// The card the player chose, as the native program is told of it by another process: its number among those he can choose (`1` is the first).
pub(super) const CHOSEN_BY: &str = "XIAOHU_NATIVE_ADAPTER";

/// The player's choice: the environment, then what is kept. `None`: Windows' choice.
pub(super) fn chosen(settings: &std::path::Path) -> Option<String> {
    first_of(std::env::var(CHOSEN_BY).ok(), crate::host::setting(settings, "adapter"))
}

/// Both, one behind the other: whether the environment names a card is only known where the cards are, and the game goes by what is kept if it does not.
fn first_of(asked: Option<String>, kept: Option<String>) -> Option<String> {
    let all: Vec<String> = [asked, kept].into_iter().flatten().filter(|n| !n.trim().is_empty()).collect();
    (!all.is_empty()).then(|| all.join(&xiaohu_native_core::classic::OR.to_string()))
}

/// The places of cards with these names and this much memory in the order the native program tries them (`render/card.rs` there, `listed` and
/// `in_turn`): as Windows has them, but the chosen one first. A PC with two gets its programs for the one it draws with.
fn in_turn(cards: &[(String, u64)], chosen: Option<&str>) -> Vec<usize> {
    in_turn_with(cards, chosen, xiaohu_native_core::cards::enough(), xiaohu_native_core::cards::any())
}

/// `enough`: [`xiaohu_native_core::cards::enough`]. `any`: every maker's cards stand as Windows has them, so a small one may stand before a real one.
fn in_turn_with(cards: &[(String, u64)], chosen: Option<&str>, enough: u64, any: bool) -> Vec<usize> {
    let mut all: Vec<usize> = (0..cards.len()).collect();
    let first = |i: &usize| cards[..*i].iter().all(|(name, _)| *name != cards[*i].0);
    let large: Vec<usize> = all.iter().copied().filter(|i| cards[*i].1 >= enough && first(i)).collect();
    let listed = if large.is_empty() { all.iter().copied().filter(first).collect() } else { large };
    let names: Vec<&str> = listed.iter().map(|&i| &*cards[i].0).collect();
    let which = chosen.and_then(|wanted| xiaohu_native_core::classic::card_place(&names, wanted));
    if let Some(&place) = which.or(any.then_some(0)).and_then(|n| listed.get(n)) {
        all[..=place].rotate_right(1);
    }
    all
}

/// The card the native program would take, with its driver's version. `Err`: there is none, and what each lacks. `cvv`:
/// the native program will ask NVIDIA's driver for the memory the processor writes, where Windows has none. `chosen`: [`chosen`].
///
/// Once more where it could not be asked: the driver's first answer after an update or a new card has failed where the second one came.
pub(super) fn ask(cvv: bool, chosen: Option<&str>) -> Result<String> {
    once(cvv, chosen).and_then(|said| said).or_else(|why| match why.is::<Lacks>() {
        true => Err(why),
        false => {
            println!("native         {why:#}; it is asked once more");
            once(cvv, chosen)?
        }
    })
}

/// What the program needs and no card of this PC has.
#[derive(Debug)]
struct Lacks(String);

impl std::fmt::Display for Lacks {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Lacks {}

fn once(cvv: bool, chosen: Option<&str>) -> Result<Result<String>> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let mut other = Command::new(std::env::current_exe()?);
    other.arg("native-card").env("XIAOHU_NATIVE_CVV", if cvv { "1" } else { "0" }).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(CREATE_NO_WINDOW);
    if let Some(chosen) = chosen {
        other.env(CHOSEN_BY, chosen);
    }
    let mut other = other.spawn().context("asking the graphics card")?;
    let began = xiaohu_native_core::Awake::now();
    let ended = loop {
        if let Some(ended) = other.try_wait()? {
            break ended;
        }
        if began.elapsed() > PATIENCE {
            let _ = other.kill();
            let _ = other.wait();
            bail!("the graphics card's driver did not answer within {} s. Close other programs or restart the PC and try again, or play with Classic", PATIENCE.as_secs());
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let mut said = String::new();
    other.stdout.take().context("what the card said")?.read_to_string(&mut said)?;
    read(&said).with_context(|| format!("the graphics card could not be asked ({ended}){}", until(&said)))
}

/// How far it came without an answer: the card that was being asked, the file it crashed in, and what the cards before that lack.
fn until(said: &str) -> String {
    let all = |what: &str| said.lines().filter_map(|line| line.strip_prefix(what)).map(str::trim).collect::<Vec<_>>();
    let (asked, refused, fault) = (all(ASKS), all(REFUSED), all(FAULT));
    let mut far = String::new();
    if asked.len() > refused.len() {
        far += &format!(": {}", asked[asked.len() - 1]);
    }
    if let Some(fault) = fault.first() {
        far += &format!(", in {fault}");
    }
    if !refused.is_empty() {
        far += &format!(" ({})", refused.join("; "));
    }
    far
}

/// Has the place of a crash in this process said ([`FAULT`]): most often it is the driver's, or another program's file beside `xiaohu-native.exe`.
pub(super) fn say_where_it_crashes() {
    use windows_sys::Win32::System::Diagnostics::Debug::{EXCEPTION_POINTERS, SetUnhandledExceptionFilter};
    unsafe extern "system" fn crashed(all: *const EXCEPTION_POINTERS) -> i32 {
        // SAFETY: Windows' own description of the crash.
        let at = unsafe { (*(*all).ExceptionRecord).ExceptionAddress } as usize;
        println!("{FAULT}{}", xiaohu_native_loader::locate(at));
        // (Windows writes it down as it does any other.)
        0
    }
    // SAFETY: a function that is always there.
    unsafe { SetUnhandledExceptionFilter(Some(crashed)) };
}

/// What a player can do for a card that [`ask`] says has no Resizable BAR (`None`: it has). `asked`: NVIDIA's driver was asked for it already and has none,
/// which it also says with Resizable BAR on (on PCs with Windows 10).
pub(super) fn without_resizable_bar(card: &str, asked: bool) -> Option<&'static str> {
    card.contains(&format!("{BY_COPIES}{KIND}")).then(|| match (card.contains("NVIDIA"), asked) {
        (false, _) => "is it on in the BIOS? If it is: Windows 11 24H2 or later, or developer mode on an older Windows, and a newer graphics driver let Direct3D use it",
        (_, false) => "is it on in the BIOS? If it is, F1 > Memory > NVAPI CPU-Visible VRAM gets it from NVIDIA's driver",
        (_, true) => "is it on in the BIOS? NVIDIA's driver gives none of it here either: if it is on, only Windows 11 24H2 or later has it for this PC",
    })
}

/// What the answer ends with: the kind of card its programs are made for (`xiaohu_native_pack::Card`).
const KIND: &str = ", programs for ";

/// The kind of card in what [`ask`] says.
pub(super) fn kind(card: &str) -> &str {
    card.rsplit_once(KIND).map_or("", |c| c.1)
}

/// Lets any card in, for those who try it ([`not_yet`]).
pub(super) const ANY: &str = xiaohu_native_core::cards::ANY;
/// Whose cards this version is for.
const OURS: u32 = 0x10de;

/// Why this version does not start on that card: it has been tried on NVIDIA's alone. `any`: the player, or we, want it all the same.
pub(super) fn not_yet(card: &str, any: bool) -> Option<String> {
    let kind = kind(card);
    if any || kind.is_empty() || kind.starts_with("nvidia-") {
        return None;
    }
    let whose = if kind.starts_with("amd-") { "Radeon" } else { "Intel and other" };
    Some(format!(
        "This test version of the second engine is for NVIDIA cards only; it is not ready for {whose} cards yet. Please play with Classic (found: {})",
        card.split(',').next().unwrap_or(card)
    ))
}

/// The kind of a card, by its maker's number and its own and the most lanes of a wave it runs, as Xiaohu Native tells its converter.
fn kind_of(maker: u32, number: u32, device: &ID3D12Device, rays: bool) -> xiaohu_native_pack::Card {
    let mut waves = D3D12_FEATURE_DATA_D3D12_OPTIONS1::default();
    // SAFETY: a structure of the size the query writes. Where the device does not know it, it stays at nought.
    let known = unsafe { device.CheckFeatureSupport(D3D12_FEATURE_D3D12_OPTIONS1, (&raw mut waves).cast(), size_of_val(&waves) as u32) }.is_ok();
    let amd = maker == 0x1002;
    // (The groups of what is made for a Radeon alone, each with a switch: with others the pack is made anew.)
    let other = if amd { xiaohu_native_pack::radeon_otherwise(|name| std::env::var(name).ok()) } else { 0 };
    let (rdna2, rdna4) = (amd && xiaohu_native_pack::is_rdna2(number), amd && xiaohu_native_pack::is_rdna4(number));
    xiaohu_native_pack::Card { nvidia: maker == 0x10de, amd, rdna2, lanes: if known { waves.WaveLaneCountMax } else { 32 }, rays, rdna4, other }
}

fn read(said: &str) -> Option<Result<String>> {
    said.lines().find_map(|line| {
        let can = line.strip_prefix(CAN).map(|card| Ok(card.trim().to_owned()));
        can.or_else(|| line.strip_prefix(CANNOT).map(|why| Err(Lacks(why.trim().to_owned()).into())))
    })
}

/// Libraries of Windows' that mods, unlockers of frame generation and upscalers bring under the same name, to be loaded in their place.
const OFTEN_REPLACED: [&str; 12] = [
    "winmm.dll", "version.dll", "dxgi.dll", "d3d12.dll", "d3d11.dll", "dbghelp.dll", "winhttp.dll", "wininet.dll", "dinput8.dll", "dsound.dll", "xinput1_4.dll",
    "nvapi64.dll",
];

/// Takes Windows' own of [`OFTEN_REPLACED`] before anybody asks for one by its name. A driver does while it is asked here, and may let go of it again:
/// another program's beside `xiaohu-native.exe` would be taken for it, and go while a thread of its own still runs in it, or change what the card says. This
/// process has no use for those; the game's gets them as before. (Behind `agility::choose`: `d3d12.dll` reads the version it says when it is loaded.)
pub(super) fn windows_own_libraries() {
    use windows_sys::Win32::System::LibraryLoader::{LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};
    for name in OFTEN_REPLACED {
        let name: Vec<u16> = name.encode_utf16().chain([0]).collect();
        // SAFETY: a name that ends in nought; Windows' own libraries, which stay until the process ends. (One that is not there: nothing happens.)
        unsafe { LoadLibraryExW(name.as_ptr(), std::ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32) };
    }
}

/// The answer, as the line [`ask`] reads.
pub(super) fn look() -> String {
    match find() {
        Ok(card) => format!("{CAN}{card}"),
        Err(why) => format!("{CANNOT}{why}"),
    }
}

#[derive(Clone, Copy, Default)]
struct Can {
    model: i32,
    binding: i32,
    tiles: i32,
    mesh: i32,
    rays: i32,
    barriers: bool,
    in_place: bool,
}

impl Can {
    fn of(device: &ID3D12Device, maker: u32) -> Can {
        /// Noughts where the device does not know the group.
        ///
        /// # Safety
        /// `T` is the structure for `group`.
        unsafe fn asked<T: Default>(device: &ID3D12Device, group: D3D12_FEATURE, mut said: T) -> T {
            // SAFETY: the caller's: a structure of the size the query writes.
            let known = unsafe { device.CheckFeatureSupport(group, (&raw mut said).cast(), size_of::<T>() as u32) }.is_ok();
            if known { said } else { T::default() }
        }
        // SAFETY: plain queries, each with the structure it is for.
        unsafe {
            let model = D3D12_FEATURE_DATA_SHADER_MODEL { HighestShaderModel: D3D_SHADER_MODEL_6_6 };
            let plain = asked(device, D3D12_FEATURE_D3D12_OPTIONS, D3D12_FEATURE_DATA_D3D12_OPTIONS::default());
            Can {
                model: asked(device, D3D12_FEATURE_SHADER_MODEL, model).HighestShaderModel.0,
                binding: plain.ResourceBindingTier.0,
                tiles: plain.TiledResourcesTier.0,
                mesh: asked(device, D3D12_FEATURE_D3D12_OPTIONS7, D3D12_FEATURE_DATA_D3D12_OPTIONS7::default()).MeshShaderTier.0,
                rays: asked(device, D3D12_FEATURE_D3D12_OPTIONS5, D3D12_FEATURE_DATA_D3D12_OPTIONS5::default()).RaytracingTier.0,
                barriers: asked(device, D3D12_FEATURE_D3D12_OPTIONS12, D3D12_FEATURE_DATA_D3D12_OPTIONS12::default()).EnhancedBarriersSupported.as_bool(),
                in_place: asked(device, D3D12_FEATURE_D3D12_OPTIONS16, D3D12_FEATURE_DATA_D3D12_OPTIONS16::default()).GPUUploadHeapSupported.as_bool()
                    || maker == OURS && crate::host::driver_gives_memory(device),
            }
        }
    }

    /// It traces rays out of ordinary programs. Else the native program runs with ray tracing off.
    fn traces(self) -> bool {
        self.rays >= D3D12_RAYTRACING_TIER_1_1.0
    }

    fn lacks(self) -> Vec<&'static str> {
        [
            (self.model >= D3D_SHADER_MODEL_6_6.0, "shader model 6.6"),
            (self.binding >= D3D12_RESOURCE_BINDING_TIER_3.0, "resource binding tier 3"),
            (self.tiles >= D3D12_TILED_RESOURCES_TIER_2.0, "tiled resources tier 2"),
            (self.mesh >= D3D12_MESH_SHADER_TIER_1.0, "mesh shaders"),
            (self.barriers, "enhanced barriers"),
        ]
        .into_iter()
        .filter_map(|(can, what)| (!can).then_some(what))
        .collect()
    }
}

/// Which Direct3D runtime this process has, once there is a device: the one Xiaohu Native carries, or Windows' own.
fn runtime() -> String {
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::System::LibraryLoader::{GetModuleFileNameW, GetModuleHandleW};
    const NAME: &[u16] = &[b'D' as u16, b'3' as u16, b'D' as u16, b'1' as u16, b'2' as u16, b'C' as u16, b'o' as u16, b'r' as u16, b'e' as u16, 0];
    let mut path = [0u16; 1024];
    // SAFETY: a name that ends in nought, and room of the size it is told.
    let long = unsafe {
        let core = GetModuleHandleW(NAME.as_ptr());
        if core.is_null() { 0 } else { GetModuleFileNameW(core, path.as_mut_ptr(), path.len() as u32) }
    };
    if long == 0 {
        return "Direct3D runtime not known".into();
    }
    let file = std::path::PathBuf::from(std::ffi::OsString::from_wide(&path[..long as usize]));
    match std::fs::read(file).ok().and_then(|core| crate::agility::agility_version(&core)) {
        Some(version) => format!("Direct3D runtime 1.{version}"),
        None => "Windows' own Direct3D runtime".into(),
    }
}

/// The first card that can do all of it, in the order the native program looks at them.
fn find() -> Result<String, String> {
    let mut refused = Vec::new();
    // SAFETY: plain creations and queries.
    unsafe {
        let factory: IDXGIFactory6 = CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0)).map_err(|e| format!("Windows lists no graphics cards: {e}"))?;
        let any = xiaohu_native_core::cards::any();
        let mut all: Vec<_> = (0..)
            .map_while(|i| factory.EnumAdapterByGpuPreference::<IDXGIAdapter1>(i, DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE).ok())
            .filter_map(|card| card.GetDesc1().ok().map(|said| (card, said)))
            .filter(|(_, said)| said.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 == 0)
            .collect();
        // (As the game's program has them too: the small card in a laptop's processor may stand before the one this version is for.)
        xiaohu_native_core::cards::ours_first(&mut all, any, |(_, said)| said.VendorId == OURS);
        let name_of = |said: &DXGI_ADAPTER_DESC1| String::from_utf16_lossy(&said.Description).trim_end_matches('\0').trim().to_owned();
        let named: Vec<_> = all.iter().map(|(_, said)| (name_of(said), said.DedicatedVideoMemory as u64)).collect();
        let mut ours_refused = false;
        for place in in_turn(&named, std::env::var(CHOSEN_BY).ok().as_deref()) {
            let (card, said) = &all[place];
            let name = named[place].0.clone();
            // (What NVIDIA's card lacks, a newer driver most often, is the answer then, and not that another one is not for this version.)
            if ours_refused && !any && said.VendorId != OURS {
                continue;
            }
            ours_refused |= said.VendorId == OURS;
            println!("{ASKS}{name}");
            let mut device: Option<ID3D12Device> = None;
            let made = D3D12CreateDevice(card, D3D_FEATURE_LEVEL_12_0, &mut device);
            let Some(device) = made.ok().and(device) else {
                refused.push(format!("{name} makes no Direct3D 12 device"));
                println!("{REFUSED}{name} makes no Direct3D 12 device");
                continue;
            };
            let can = Can::of(&device, said.VendorId);
            let lacks = can.lacks();
            let driver = card.CheckInterfaceSupport(&IDXGIDevice::IID).unwrap_or(0) as u64;
            let version: Vec<_> = (0..4).rev().map(|i| (driver >> (16 * i) & 0xffff).to_string()).collect();
            if lacks.is_empty() {
                let how = if can.in_place { "" } else { BY_COPIES };
                return Ok(format!("{name}, driver {}{how}{KIND}{}", version.join("."), kind_of(said.VendorId, said.DeviceId, &device, can.traces())));
            }
            // (With the driver's version and Direct3D's: either may lack what the card can do.)
            let why = format!("{name}, driver {}, {}, lacks {}", version.join("."), runtime(), lacks.join(", "));
            println!("{REFUSED}{why}");
            refused.push(why);
        }
    }
    Err(if refused.is_empty() { "this PC has no graphics card".into() } else { refused.join("; ") })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_players_card_comes_first() {
        let of = |all: &[(&str, u64)], chosen: Option<&str>| in_turn(&all.iter().map(|&(name, gib)| (name.to_owned(), gib << 30)).collect::<Vec<_>>(), chosen);
        // (The one inside the processor cannot be chosen beside others, and two of one name count once.)
        let four = [("large", 16), ("in the processor", 0), ("small", 8), ("large", 16)];
        assert_eq!([None, Some("#1"), Some("2"), Some(" #2 "), Some("3"), Some("0"), Some("auto")].map(|n| of(&four, n)), [
            vec![0, 1, 2, 3],
            vec![0, 1, 2, 3],
            vec![2, 0, 1, 3],
            vec![2, 0, 1, 3],
            vec![0, 1, 2, 3],
            vec![0, 1, 2, 3],
            vec![0, 1, 2, 3],
        ]);
        assert_eq!(of(&[("in the processor", 0), ("another", 1)], Some("2")), [1, 0]);
        // (What names no card in the environment does not stand before what is kept.)
        let cards = four.map(|(name, gib): (&str, u64)| (name.to_owned(), gib << 30));
        let both = |asked: Option<&str>, kept: Option<&str>| {
            let wanted = first_of(asked.map(str::to_owned), kept.map(str::to_owned));
            in_turn(&cards, wanted.as_deref())[0]
        };
        assert_eq!([both(Some("auto"), Some("#2")), both(Some("0"), Some("#2")), both(Some(" "), Some("#2")), both(None, Some("#2"))], [2; 4]);
        assert_eq!([both(Some("#1"), Some("#2")), both(Some("auto"), None), both(None, None)], [0; 3]);
        assert!(of(&[], Some("1")).is_empty());
    }

    /// Made-up PCs, from Windows' list to the card that is asked first.
    #[test]
    fn a_pc_with_two_cards_is_asked_for_nvidias() {
        let of = |all: &[(&'static str, u32, u64)], chosen: Option<&str>| {
            let mut all = all.to_vec();
            xiaohu_native_core::cards::ours_first(&mut all, false, |card| card.1 == OURS);
            let named: Vec<_> = all.iter().map(|(name, _, mib)| ((*name).to_owned(), mib << 20)).collect();
            in_turn(&named, chosen).into_iter().map(|place| all[place].0).collect::<Vec<_>>()
        };
        let (small, large, laptop) = (("AMD Radeon(TM) Graphics", 0x1002, 512), ("NVIDIA GeForce RTX 4070", OURS, 12282), ("NVIDIA GeForce RTX 4050 Laptop GPU", OURS, 6141));
        assert_eq!(of(&[small, large], None), [large.0, small.0]);
        assert_eq!(of(&[large, small], None), [large.0, small.0]);
        // (One in the processor with much of the PC's memory for its own can be chosen; it is not taken by itself.)
        let many = ("AMD Radeon 780M Graphics", 0x1002, 4096);
        assert_eq!(of(&[many, laptop], None), [laptop.0, many.0]);
        assert_eq!(of(&[many, laptop], Some("#1")), [laptop.0, many.0]);
        assert_eq!(of(&[many, laptop], Some("#2")), [many.0, laptop.0]);
        assert_eq!(of(&[many, laptop], Some("radeon")), [many.0, laptop.0]);
        assert_eq!(of(&[many, laptop], Some("RTX 4050")), [laptop.0, many.0]);
        assert_eq!(of(&[many], None), [many.0]);
    }

    /// The one in this PC's processor beside its real one: named, it is taken with the switch for it alone.
    #[test]
    fn the_small_card_is_taken_with_its_switch_alone() {
        let two = [("NVIDIA GeForce RTX 4070".to_owned(), 12282 << 20), ("AMD Radeon(TM) Graphics".to_owned(), 485 << 20)];
        assert_eq!(in_turn_with(&two, Some("Radeon"), 2 << 30, true), [0, 1]);
        assert_eq!(in_turn_with(&two, Some("Radeon"), 0, true), [1, 0]);
        assert_eq!(in_turn_with(&two, None, 0, true), [0, 1]);
        // (A laptop with the small one first, and nobody has chosen.)
        let laptop = [("AMD Radeon(TM) Graphics".to_owned(), 485 << 20), ("AMD Radeon RX 7700S".to_owned(), 8176 << 20)];
        assert_eq!([true, false].map(|any| in_turn_with(&laptop, None, 2 << 30, any)), [[1, 0], [0, 1]]);
        assert!(in_turn_with(&[], None, 2 << 30, true).is_empty());
    }

    #[test]
    fn a_laptops_drivers_are_told_to_take_the_fast_card() {
        assert_eq!((crate::agility::NvOptimusEnablement, crate::agility::AmdPowerXpressRequestHighPerformance), (1, 1));
    }

    #[test]
    fn only_nvidias_cards_are_let_in_yet() {
        let of = |name: &str, kind: &str| format!("{name}, driver 32.0.16.2140{KIND}{kind}");
        assert_eq!(not_yet(&of("NVIDIA GeForce RTX 1", "nvidia-32"), false), None);
        let why = not_yet(&of("AMD Radeon RX 1", "amd-64-later"), false).unwrap();
        assert!(why.contains("not ready for Radeon cards yet") && why.contains("AMD Radeon RX 1)") && why.contains("Classic") && !why.contains("driver"), "{why}");
        assert!(not_yet(&of("Intel Arc 1", "other-32"), false).unwrap().contains("not ready for Intel and other cards yet"));
        assert_eq!(not_yet(&of("AMD Radeon RX 1", "amd-64-later"), true), None);
    }

    #[test]
    fn a_card_is_told_all_it_lacks() {
        assert_eq!(Can::default().lacks().len(), 5);
        let enough = Can { model: 0x66, binding: 3, tiles: 2, mesh: 10, rays: 11, barriers: true, in_place: true };
        assert!(enough.lacks().is_empty());
        assert_eq!(Can { mesh: 0, ..enough }.lacks(), ["mesh shaders"]);
        // (With ray tracing off.)
        let without = [Can { rays: 10, ..enough }, Can { rays: 0, ..enough }];
        assert!(enough.traces() && without.iter().all(|c| c.lacks().is_empty() && !c.traces()));
        assert_eq!(Can { model: 0x65, barriers: false, ..enough }.lacks().len(), 2);
        assert!(Can { in_place: false, ..enough }.lacks().is_empty(), "what the processor writes goes by copies there");
    }

    #[test]
    fn only_a_card_of_nvidias_is_told_of_its_driver() {
        let of = |name: &str, how: &str| format!("{name}, driver 32.0.16.2140{how}{KIND}other-32");
        let (nvidia, amd) = ("NVIDIA GeForce RTX 1", "AMD Radeon RX 1");
        assert!(without_resizable_bar(&of(nvidia, BY_COPIES), false).unwrap().contains("F1 > Memory"));
        assert!(without_resizable_bar(&of(nvidia, BY_COPIES), true).unwrap().contains("Windows 11 24H2"));
        for asked in [false, true] {
            assert!(without_resizable_bar(&of(amd, BY_COPIES), asked).is_some_and(|said| said.contains("24H2") && !said.contains("NVIDIA")));
            assert_eq!([nvidia, amd].map(|name| without_resizable_bar(&of(name, ""), asked)), [None; 2]);
        }
        assert_eq!(kind(&of(amd, BY_COPIES)), "other-32");
    }

    #[test]
    fn the_answer_comes_through_among_other_lines() {
        assert_eq!(read("D3D12 runtime: x\ncard: Card 1, driver 32.0\r\n").unwrap().unwrap(), "Card 1, driver 32.0");
        assert_eq!(read("no card: Card 1 lacks mesh shaders\n").unwrap().unwrap_err().to_string(), "Card 1 lacks mesh shaders");
        assert!(read("").is_none());
        assert_eq!((kind("Card 1, driver 32.0, programs for amd-64-rdna2"), kind("Card 1")), ("amd-64-rdna2", ""));
        // (Whatever this PC has: an answer, not a crash.)
        assert!(read(&look()).is_some());
    }

    #[test]
    fn a_library_asked_for_by_name_is_windows_own() {
        use windows_sys::Win32::System::LibraryLoader::{GetModuleFileNameW, GetModuleHandleW};
        windows_own_libraries();
        let there = OFTEN_REPLACED.iter().filter(|name| {
            let wide: Vec<u16> = name.encode_utf16().chain([0]).collect();
            let mut path = [0u16; 512];
            // SAFETY: a name that ends in nought; the library stays, and the buffer has as many units as is said.
            let len = unsafe {
                let module = GetModuleHandleW(wide.as_ptr());
                if module.is_null() { 0 } else { GetModuleFileNameW(module, path.as_mut_ptr(), path.len() as u32) }
            };
            let path = String::from_utf16_lossy(&path[..len as usize]).to_ascii_lowercase();
            assert!(len == 0 || path.ends_with(&format!(r"\system32\{name}")), "{path}");
            len > 0
        });
        // (NVIDIA's is not on every PC.)
        assert!(there.count() + 1 >= OFTEN_REPLACED.len());
    }

    #[test]
    fn a_crash_says_which_card_was_asked_and_in_which_file() {
        assert_eq!(until("asks: Card 1\r\nrefused: Card 1 lacks mesh shaders\r\nasks: Card 2\r\nfault: driver.dll+0x12\r\n"), ": Card 2, in driver.dll+0x12 (Card 1 lacks mesh shaders)");
        assert_eq!(until("asks: Card 1\nfault: driver.dll+0x12\n"), ": Card 1, in driver.dll+0x12");
        assert_eq!([until("fault: beside.dll+0x12\n"), until("")], [", in beside.dll+0x12", ""]);
        // The same in a process that does crash.
        let said = Command::new(std::env::current_exe().unwrap()).args(["--exact", "native::card::tests::stands_in_for_a_driver_that_crashes", "--nocapture"]).env("XIAOHU_NATIVE_TEST_CRASHES", "1").output().unwrap();
        let text = String::from_utf8_lossy(&said.stdout);
        let fault = text.lines().find_map(|line| line.split_once(FAULT)).unwrap_or_else(|| panic!("{text}")).1;
        // (Cargo writes the name of a program of tests with `_`.)
        assert!(!said.status.success() && fault.replace('_', "-").starts_with("xiaohu-native") && fault.contains(".exe+0x"), "{fault}");
    }

    #[test]
    fn stands_in_for_a_driver_that_crashes() {
        if std::env::var_os("XIAOHU_NATIVE_TEST_CRASHES").is_none() {
            return;
        }
        say_where_it_crashes();
        // SAFETY: none, on purpose.
        unsafe { std::ptr::without_provenance::<u32>(16).read_volatile() };
    }
}
