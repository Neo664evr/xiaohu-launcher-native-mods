//! The card this renderer draws with (`docs/PC_RENDER.md`, "The card"): which one, what it has to be able to do, its device.
//!
//! A console has one chip, and the game was built for it. A PC has any card or several, so what the game takes for granted is asked here, once and
//! before anything is made: a card that is not enough is named together with all it lacks.
use std::collections::BTreeMap;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_12_0;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::core::{Interface, PCSTR};

use super::{crash, crawl, cvv, driver_profile, renewed, sampler_places, streamline};
use crate::d3d::err;

/// What this renderer cannot do without, as far as a device says it can.
#[derive(Clone, Copy, Debug, Default)]
struct Can {
    /// Shader models, 0x66 and so on; the tiers of the rest.
    model: i32,
    binding: i32,
    tiles: i32,
    mesh: i32,
    rays: i32,
    barriers: bool,
    in_place: bool,
    /// Where a pixel lies in its triangle. (Programs for cards that may lack it are made without: `xiaohu_native_pack::set_card`.)
    barycentrics: bool,
}

/// What the device says about one group of what it can; noughts if it does not know the group.
///
/// # Safety
/// `T` is the structure for `group`.
unsafe fn asked<T: Default>(device: &ID3D12Device, group: D3D12_FEATURE) -> T {
    let mut said = T::default();
    // SAFETY: the caller's: a structure of the size the query writes.
    let known = unsafe { device.CheckFeatureSupport(group, (&raw mut said).cast(), size_of::<T>() as u32) }.is_ok();
    if known { said } else { T::default() }
}

/// AMD's cards by their kind: what their driver is spared goes by that ([`radeon`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Radeon {
    /// The RX 6000 cards, and those inside a processor of that time.
    Rdna2,
    /// The RX 7000 cards, and those inside a processor of that time (Radeon 740M to 890M, 8050S, 8060S). The numbers are our classic engine's (`amdgen.rs`).
    Rdna3,
    /// Every other.
    Later,
}

impl Radeon {
    /// By a card's maker and number. (`xiaohu_native_pack`'s `is_rdna2` has the same numbers.)
    fn of(vendor: u32, device: u32) -> Option<Radeon> {
        (vendor == 0x1002).then_some(match device {
            0x73f0 | 0x7440..=0x749f | 0x1114 | 0x150e | 0x1586 | 0x15bf | 0x15c8 | 0x164f | 0x1900..=0x1902 => Radeon::Rdna3,
            0x73a0..=0x73ff | 0x7420..=0x743f | 0x163f | 0x1435 | 0x164d | 0x1681 | 0x164e | 0x13c0 | 0x1506 => Radeon::Rdna2,
            _ => Radeon::Later,
        })
    }
}

/// The RX 9000 cards for sure, by maker and number.
fn is_rx_9000(vendor: u32, device: u32) -> bool {
    vendor == 0x1002 && matches!(device, 0x7500..=0x75ff)
}

static RX_9000: OnceLock<bool> = OnceLock::new();

/// Whether the renderer's card is one of those.
pub(super) fn rx_9000() -> bool {
    RX_9000.get().copied().unwrap_or(false)
}

static RADEON: OnceLock<Option<Radeon>> = OnceLock::new();
/// The maker's number and the card's own.
static NUMBERS: OnceLock<[u32; 2]> = OnceLock::new();

/// The renderer's card is AMD's. (Nobody's until there is one.)
pub(super) fn is_amds() -> bool {
    NUMBERS.get().is_some_and(|&[maker, _]| maker == 0x1002)
}

/// The PC is a Steam Deck, by its processor's graphics.
pub(crate) fn is_steam_deck() -> bool {
    NUMBERS.get().is_some_and(|&numbers| deck(numbers))
}

fn deck(numbers: [u32; 2]) -> bool {
    matches!(numbers, [0x1002, 0x163f | 0x1435])
}

#[cfg(test)]
thread_local! {
    /// What [`radeon`] says on this thread (tests).
    pub(super) static TEST_RADEON: std::cell::Cell<Option<Radeon>> = const { std::cell::Cell::new(None) };
}

/// Which of AMD's cards the renderer's is, if it is one. (Nobody's until there is one.)
pub(super) fn radeon() -> Option<Radeon> {
    #[cfg(test)]
    if let Some(kind) = TEST_RADEON.get() {
        return Some(kind);
    }
    RADEON.get().copied().flatten()
}

impl Can {
    fn of(device: &ID3D12Device, vendor: u32) -> Can {
        // (This one says how much of what it is asked for there is.)
        let mut model = D3D12_FEATURE_DATA_SHADER_MODEL { HighestShaderModel: D3D_SHADER_MODEL_6_6 };
        // SAFETY: plain queries, each with the structure it is for.
        unsafe {
            let known = device.CheckFeatureSupport(D3D12_FEATURE_SHADER_MODEL, (&raw mut model).cast(), size_of_val(&model) as u32).is_ok();
            let plain: D3D12_FEATURE_DATA_D3D12_OPTIONS = asked(device, D3D12_FEATURE_D3D12_OPTIONS);
            Can {
                model: if known { model.HighestShaderModel.0 } else { 0 },
                binding: plain.ResourceBindingTier.0,
                tiles: plain.TiledResourcesTier.0,
                mesh: asked::<D3D12_FEATURE_DATA_D3D12_OPTIONS7>(device, D3D12_FEATURE_D3D12_OPTIONS7).MeshShaderTier.0,
                rays: asked::<D3D12_FEATURE_DATA_D3D12_OPTIONS5>(device, D3D12_FEATURE_D3D12_OPTIONS5).RaytracingTier.0,
                barriers: asked::<D3D12_FEATURE_DATA_D3D12_OPTIONS12>(device, D3D12_FEATURE_D3D12_OPTIONS12).EnhancedBarriersSupported.as_bool(),
                in_place: cvv::there(device, vendor),
                barycentrics: asked::<D3D12_FEATURE_DATA_D3D12_OPTIONS3>(device, D3D12_FEATURE_D3D12_OPTIONS3).BarycentricsSupported.as_bool(),
            }
        }
    }

    fn lacks(&self) -> Vec<&'static str> {
        [
            (self.model >= D3D_SHADER_MODEL_6_6.0, "programs of shader model 6.6"),
            (self.binding >= D3D12_RESOURCE_BINDING_TIER_3.0, "room for a million views at once (resource binding tier 3)"),
            (self.tiles >= D3D12_TILED_RESOURCES_TIER_2.0, "memory filled in piece by piece (tiled resources tier 2)"),
            (self.mesh >= D3D12_MESH_SHADER_TIER_1.0, "mesh shaders"),
            (self.barriers, "enhanced barriers"),
        ]
        .into_iter()
        .filter(|(can, _)| !can)
        .map(|(_, what)| what)
        .collect()
    }
}

/// How much of ray tracing a device has (`D3D12_RAYTRACING_TIER_…`): from 1.1 on ordinary programs trace, from 1.0 on it builds structures.
pub(super) fn rays_of(device: &ID3D12Device) -> i32 {
    // SAFETY: a plain query with the structure it is for.
    unsafe { asked::<D3D12_FEATURE_DATA_D3D12_OPTIONS5>(device, D3D12_FEATURE_D3D12_OPTIONS5) }.RaytracingTier.0
}

/// The card runs programs that trace rays. (`true` while there is none.)
pub(super) fn traces() -> bool {
    static TRACES: OnceLock<bool> = OnceLock::new();
    get().is_none_or(|c| *TRACES.get_or_init(|| rays_of(&c.device) >= D3D12_RAYTRACING_TIER_1_1.0))
}

/// The card's device and the queue for graphics, once [`make`] has made them, and the bytes of memory it has.
pub(super) struct Card {
    pub(super) device: ID3D12Device,
    pub(super) graphics: ID3D12CommandQueue,
    pub(super) memory: u64,
    /// (Kept, so that the samplers keep their places.)
    _samplers: Vec<ID3D12RootSignature>,
    /// The same, met by a pipeline each ([`sampler_places::meet`]): kept for the same reason, and never let go.
    _met: Vec<sampler_places::Met>,
}

static CARD: OnceLock<Card> = OnceLock::new();

pub(super) fn get() -> Option<&'static Card> {
    CARD.get()
}

/// What this process has of the card's own memory, and how much it may have: what Windows gives it (beyond that, some of it is put
/// away elsewhere), or less if the player says so ([`super::limit`]).
pub(super) fn memory_used() -> Option<[u64; 2]> {
    raw().map(|[used, room]| [used, super::limit::of(super::guard::given(room))])
}

/// The card has no memory apart from the PC's.
static SHARES: AtomicBool = AtomicBool::new(false);

/// What this process has of the card's memory and what Windows gives it, before any limit. (Where the card's and the PC's are one, whichever of the two
/// Windows gives it as, but no more than the card counts as: the rest is the PC's to live on.)
pub(super) fn raw() -> Option<[u64; 2]> {
    let own = memory_of(DXGI_MEMORY_SEGMENT_GROUP_LOCAL)?;
    if !SHARES.load(Relaxed) {
        return Some(own);
    }
    Some(both(own, memory_of(DXGI_MEMORY_SEGMENT_GROUP_NON_LOCAL).unwrap_or_default(), get()?.memory))
}

fn both([used, room]: [u64; 2], [more, other]: [u64; 2], most: u64) -> [u64; 2] {
    [used + more, room.max(other).min(most)]
}

/// So much of what Windows gives us is left free, or the card's memory is short.
pub(super) const SHORT: u64 = 768 << 20;
static IS_SHORT: AtomicBool = AtomicBool::new(false);

/// A frame ended: whether the card's memory is short is looked at anew.
pub(super) fn look() {
    let raw = raw();
    super::guard::frame(raw, super::generate::is_made);
    let free = raw.map(|[used, room]| super::limit::of(super::guard::given(room)).saturating_sub(used));
    IS_SHORT.store(free.is_some_and(|free| super::guard::is_short(free, SHORT, short())), Relaxed);
}

/// Whether the card's memory is short: what is only kept for the next one who might want it goes back at once then.
pub(super) fn short() -> bool {
    IS_SHORT.load(Relaxed)
}

/// What is kept for so long with nothing in it is not wanted any more.
const KEPT: Duration = Duration::from_secs(5);

/// Whether memory nothing has been in since then goes back to the card. (By the clock and not by frames alone: those are longest when there is not
/// enough memory.)
pub(super) fn is_done_with(since: Instant) -> bool {
    short() || super::promise::is_in_doubt() || since.elapsed() >= KEPT
}

/// This memory of the card's is to stay there when there is not enough for everybody. Windows puts away what counts least, and what it put away lies
/// in ordinary memory then, which the card reads fifty times slower, long after there is room again. By itself it holds textures that are drawn to
/// above all the rest, the larger the higher ([`as_a_picture`]); what a frame cannot do without comes to them or above them (`above`), and the textures of
/// the files are the first to go.
///
/// (The highest number there is, `MAXIMUM`, is not for every program, as Microsoft says; a heap that is refused it would count as the textures of the
/// files do. The end of the pictures' own range is above all of them, and for everybody.)
pub(super) fn stays(device: &ID3D12Device, heap: &ID3D12Heap, above: bool) {
    let how = match above {
        true if ranks() => D3D12_RESIDENCY_PRIORITY(D3D12_RESIDENCY_PRIORITY_HIGH.0 | 0xFFFF),
        true => D3D12_RESIDENCY_PRIORITY_MAXIMUM,
        false => D3D12_RESIDENCY_PRIORITY_HIGH,
    };
    // SAFETY: a live heap; both lists live for the call. (If it fails the heap counts as others do.)
    let _ = unsafe { device.cast::<ID3D12Device1>().and_then(|d| d.SetResidencyPriority(1, &heap.cast().ok(), &how)) };
}

/// `XIAOHU_NATIVE_RESIDENCY_RANK=0`: the plain numbers, whatever the size.
fn ranks() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| crate::system::ram::on("XIAOHU_NATIVE_RESIDENCY_RANK"))
}

/// How much a picture of so many bytes counts by itself: Windows puts its size, in steps of 10 MB, behind the number for pictures.
pub(super) fn as_a_picture(bytes: u64) -> D3D12_RESIDENCY_PRIORITY {
    let size = if ranks() { (bytes / (10 << 20)).min(0xFFFF) as i32 } else { 0 };
    D3D12_RESIDENCY_PRIORITY(D3D12_RESIDENCY_PRIORITY_HIGH.0 | size)
}

/// These, which have memory of their own, count as pictures of their size do.
pub(super) fn stays_as_pictures(device: &ID3D12Device, these: &[&ID3D12Resource]) {
    let how: Vec<_> = these
        .iter()
        // SAFETY: plain queries of live textures. (All ones: nobody knows how large it is.)
        .map(|r| unsafe { device.GetResourceAllocationInfo(0, &[r.GetDesc()]) }.SizeInBytes)
        .map(|bytes| as_a_picture(if bytes == u64::MAX { 0 } else { bytes }))
        .collect();
    let all: Vec<Option<ID3D12Pageable>> = these.iter().map(|r| r.cast().ok()).collect();
    // SAFETY: live objects; both lists live for the call. (If it fails they count as they did.)
    let _ = unsafe { device.cast::<ID3D12Device1>().and_then(|d| d.SetResidencyPriority(all.len() as u32, all.as_ptr(), how.as_ptr())) };
}

/// The bytes in the card's memory, how many there is room for, and how many lie beside it: ordinary memory the card reads, slowly. Some are there on
/// purpose, and what was put away for want of room comes on top.
pub(super) fn memory() -> Option<[u64; 3]> {
    let ([used, room], [beside, _]) = (memory_used()?, memory_of(DXGI_MEMORY_SEGMENT_GROUP_NON_LOCAL)?);
    // (Where both are one, all of it is in `used`.)
    Some([used, room, if SHARES.load(Relaxed) { 0 } else { beside }])
}

/// The same in a few words, for the log.
pub(super) fn memory_line([used, room, beside]: [u64; 3]) -> String {
    let strayed = super::strayed::bytes();
    let moved = if strayed < super::strayed::WORTH_A_WORD { String::new() } else { format!(" ({} MiB of the card's moved out by Windows)", strayed >> 20) };
    format!("{} of {} MiB on the card, {} beside it{moved}", used >> 20, room >> 20, beside >> 20)
}

/// What this process has of one kind of memory, and what Windows gives it.
fn memory_of(kind: DXGI_MEMORY_SEGMENT_GROUP) -> Option<[u64; 2]> {
    static ADAPTER: OnceLock<Option<IDXGIAdapter3>> = OnceLock::new();
    let device = &get()?.device;
    // SAFETY: plain creations and questions.
    let adapter = ADAPTER.get_or_init(|| unsafe {
        let factory: IDXGIFactory4 = CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0)).ok()?;
        factory.EnumAdapterByLuid(device.GetAdapterLuid()).ok()
    });
    let mut said = DXGI_QUERY_VIDEO_MEMORY_INFO::default();
    // SAFETY: as above.
    unsafe { adapter.as_ref()?.QueryVideoMemoryInfo(0, kind, &mut said) }.ok()?;
    Some([said.CurrentUsage, said.Budget])
}

/// The cards of this PC, the one Windows (or the player, in its settings) wants for a game first.
fn cards() -> Result<Vec<(IDXGIAdapter1, DXGI_ADAPTER_DESC1)>, String> {
    // SAFETY: plain creations and queries.
    unsafe {
        let factory: IDXGIFactory6 = CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0)).map_err(err("the list of graphics cards"))?;
        let all = (0..).map_while(|i| factory.EnumAdapterByGpuPreference::<IDXGIAdapter1>(i, DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE).ok());
        let mut all: Vec<_> = all
            .filter_map(|card| card.GetDesc1().ok().map(|said| (card, said)))
            // (Windows lists a program that draws on the processor among them.)
            .filter(|(_, said)| said.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 == 0)
            .collect();
        // (As `xiaohu-native.exe` has them, which had the programs made for the first that can do all of it.)
        xiaohu_native_core::cards::ours_first(&mut all, xiaohu_native_core::cards::any(), |(_, said)| said.VendorId == driver_profile::NVIDIA);
        Ok(all)
    }
}

/// The card the player chose, by its number among [`listed`]; nought: none.
static CHOSEN: AtomicUsize = AtomicUsize::new(0);
/// The same for another process that is to use the same one.
pub(super) const CHOSEN_BY: &str = "XIAOHU_NATIVE_ADAPTER";

pub(super) fn choose(which: Option<usize>) {
    CHOSEN.store(which.unwrap_or(0), Relaxed);
}

/// What another process is told of it.
pub(super) fn chosen() -> Option<String> {
    Some(CHOSEN.load(Relaxed)).filter(|&n| n > 0).map(|n| format!("#{n}"))
}

/// Of cards with these names and this much memory, the places of those a player can choose: each name once, and none that has next to nothing of its
/// own while another has. (From Xiaohu Native's `adapter.rs`, GPL-3.0-or-later.)
fn listed(cards: &[(String, u64)]) -> Vec<usize> {
    listed_with(cards, xiaohu_native_core::cards::enough())
}

/// `enough`: [`xiaohu_native_core::cards::enough`].
fn listed_with(cards: &[(String, u64)], enough: u64) -> Vec<usize> {
    let first = |i: usize| cards[..i].iter().all(|(name, _)| *name != cards[i].0);
    let large: Vec<_> = (0..cards.len()).filter(|&i| cards[i].1 >= enough && first(i)).collect();
    if large.is_empty() { (0..cards.len()).filter(|&i| first(i)).collect() } else { large }
}

fn named(cards: &[(IDXGIAdapter1, DXGI_ADAPTER_DESC1)]) -> Vec<(String, u64)> {
    cards.iter().map(|(_, said)| (name_of(said), said.DedicatedVideoMemory as u64)).collect()
}

/// The most a card counts as that takes the PC's memory.
const AT_MOST: u64 = 8 << 30;

/// What a card counts as wherever its size is asked for. One with next to nothing of its own takes the PC's: as one of 8 GB at the most. So does one of
/// AMD's inside a processor (`in_the_processor`), of which the firmware sets a few GB aside.
fn counts_as(own: u64, shared: u64, in_the_processor: bool) -> u64 {
    let enough = if in_the_processor { AT_MOST } else { 2 << 30 };
    if own >= enough { own } else { (own + shared / 2).min(AT_MOST) }
}

/// AMD's inside a processor, by the numbers of our classic engine (`amdgen.rs`).
fn in_a_processor(maker: u32, device: u32) -> bool {
    maker == 0x1002
        && matches!(
            device,
            0x13c0 | 0x1435 | 0x1506 | 0x163f | 0x164d | 0x164e | 0x1681 | 0x1114 | 0x150e | 0x1586 | 0x15bf | 0x15c8 | 0x164f | 0x1900..=0x1902
        )
}

fn bytes_of(said: &DXGI_ADAPTER_DESC1) -> u64 {
    counts_as(said.DedicatedVideoMemory as u64, said.SharedSystemMemory as u64, in_a_processor(said.VendorId, said.DeviceId))
}

fn name_of(said: &DXGI_ADAPTER_DESC1) -> String {
    // (As `xiaohu-native.exe` has them, which counts the cards, too.)
    String::from_utf16_lossy(&said.Description).trim_end_matches('\0').trim().to_owned()
}

pub(super) fn names() -> Vec<String> {
    to_choose().into_iter().map(|(name, _)| name).collect()
}

/// The cards a player can choose, in the order they are counted, with the bytes of memory each has.
pub(super) fn to_choose() -> Vec<(String, u64)> {
    let all = cards().unwrap_or_default();
    listed(&named(&all)).into_iter().map(|i| (name_of(&all[i].1), bytes_of(&all[i].1))).collect()
}

/// The card that will draw, before it is made: itself, its name and the bytes it has.
pub(super) fn to_be() -> Option<(IDXGIAdapter1, String, u64)> {
    let (card, said) = in_turn().ok()?.into_iter().next()?;
    Some((card, name_of(&said), bytes_of(&said)))
}

/// The cards in the order they are tried: the chosen one first.
fn in_turn() -> Result<Vec<(IDXGIAdapter1, DXGI_ADAPTER_DESC1)>, String> {
    let mut all = cards()?;
    // (The process that compiles has no settings: it is told.)
    let told = || {
        let wanted = std::env::var(CHOSEN_BY).ok().filter(|wanted| !wanted.trim().is_empty())?;
        let named = named(&all);
        let names: Vec<_> = listed(&named).into_iter().map(|i| named[i].0.as_str()).collect();
        let place = xiaohu_native_core::classic::card_place(&names, &wanted);
        if place.is_none() {
            tracing::warn!("PC renderer: there is no card {wanted} on this PC ({CHOSEN_BY}): Windows' choice draws");
        }
        place.map(|i| i + 1)
    };
    // (With every maker's cards let in a small one may stand before a real one: the first a player could choose is taken.)
    let first = || xiaohu_native_core::cards::any().then_some(1);
    let which = Some(CHOSEN.load(Relaxed)).filter(|&n| n > 0).or_else(told).or_else(first);
    if let Some(which) = which {
        let place = which.checked_sub(1).and_then(|n| listed(&named(&all)).get(n).copied());
        match place {
            Some(i) => all[..=i].rotate_right(1),
            None => tracing::warn!("PC renderer: there is no card #{which} on this PC: Windows' choice draws"),
        }
    }
    Ok(all)
}

/// The maker of the card that will draw and the megabytes it has, before it is made.
pub(super) fn first() -> Option<(u32, u64)> {
    in_turn().ok()?.first().map(|(_, said)| (said.VendorId, bytes_of(said) >> 20))
}

/// The memory of the card that will draw, before it is made (0: nobody says).
pub(super) fn memory_of_the_first() -> u64 {
    in_turn().ok().and_then(|all| all.first().map(|(_, said)| bytes_of(said))).unwrap_or(0)
}

/// What is to watch over the device has to be there before it: the debug layer (`XIAOHU_NATIVE_D3D12_DEBUG`) and the record of what the card was at when
/// it stopped (`XIAOHU_NATIVE_D3D12_DRED`, [`crash`]). Both cost speed.
fn watched() {
    // SAFETY: plain calls, before there is a device.
    unsafe {
        if std::env::var_os("XIAOHU_NATIVE_D3D12_DEBUG").is_some() {
            let mut layer: Option<ID3D12Debug> = None;
            match D3D12GetDebugInterface(&mut layer) {
                Ok(()) => layer.iter().for_each(|l| l.EnableDebugLayer()),
                Err(e) => tracing::warn!(error = %e, "PC renderer: there is no debug layer of Direct3D on this PC (XIAOHU_NATIVE_D3D12_DEBUG)"),
            }
        }
        if crash::watched() {
            let mut record: Option<ID3D12DeviceRemovedExtendedDataSettings> = None;
            match D3D12GetDebugInterface(&mut record) {
                Ok(()) => record.iter().for_each(|r| {
                    if crash::by_windows() {
                        r.SetAutoBreadcrumbsEnablement(D3D12_DRED_ENABLEMENT_FORCED_ON);
                    }
                    r.SetPageFaultEnablement(D3D12_DRED_ENABLEMENT_FORCED_ON);
                    tracing::info!("PC renderer: Windows writes down what the card does, for a crash of it (XIAOHU_NATIVE_D3D12_DRED)");
                }),
                Err(e) => tracing::warn!(error = %e, "PC renderer: there is no record of what the card does (XIAOHU_NATIVE_D3D12_DRED)"),
            }
        }
    }
}

/// A message of the debug layer's without its numbers: one says the same of many objects.
fn kind(text: &str) -> String {
    let number = |word: &str| word.starts_with("0x") || word.bytes().all(|c| c.is_ascii_digit());
    text.split(|c: char| !c.is_ascii_alphanumeric()).filter(|word| !number(word)).collect::<Vec<_>>().join(" ")
}

/// What the debug layer says goes into the log: what it says of many objects for the first two of them, and so many different things at the most.
fn hear(device: &ID3D12Device) {
    const TIMES: usize = 2;
    const KINDS: usize = 500;
    unsafe extern "system" fn said(_: D3D12_MESSAGE_CATEGORY, severity: D3D12_MESSAGE_SEVERITY, id: D3D12_MESSAGE_ID, text: PCSTR, _: *mut c_void) {
        static HEARD: Mutex<BTreeMap<(i32, String), usize>> = Mutex::new(BTreeMap::new());
        if severity.0 > D3D12_MESSAGE_SEVERITY_WARNING.0 {
            return;
        }
        // SAFETY: the layer's text, there until this returns.
        let text = unsafe { text.to_string() }.unwrap_or_default();
        let mut heard = HEARD.lock().unwrap_or_else(PoisonError::into_inner);
        let kinds = heard.len();
        let times = heard.entry((id.0, kind(&text))).or_default();
        *times += 1;
        if *times <= TIMES && kinds < KINDS {
            drop(heard);
            // (It also has something to say while a thread goes, which can write no log any more.)
            let _ = std::panic::catch_unwind(|| tracing::warn!("PC renderer: Direct3D's debug layer ({}): {text}", id.0));
        }
    }
    if std::env::var_os("XIAOHU_NATIVE_D3D12_DEBUG").is_some()
        && let Ok(messages) = device.cast::<ID3D12InfoQueue1>()
    {
        let mut kept = 0;
        // SAFETY: a function that is always there.
        let heard = unsafe { messages.RegisterMessageCallback(Some(said), D3D12_MESSAGE_CALLBACK_FLAG_NONE, std::ptr::null_mut(), &mut kept) };
        tracing::info!("PC renderer: Direct3D's debug layer watches{}", if heard.is_ok() { "; what it says stands here" } else { "" });
    }
}

/// `D3D12_ERROR_INVALID_REDIST`: the runtime that the program names is not where it says.
const NO_RUNTIME: i32 = 0x887E_0003_u32 as i32;

fn device_of(card: &IDXGIAdapter1) -> Result<ID3D12Device, String> {
    let mut device: Option<ID3D12Device> = None;
    // SAFETY: a plain creation.
    unsafe { D3D12CreateDevice(card, D3D_FEATURE_LEVEL_12_0, &mut device) }.map_err(|e| {
        let why = err("no Direct3D 12 device")(e.clone());
        // (The program names the runtime it wants: `system::program`.)
        if e.code().0 == NO_RUNTIME { format!("{why} (the folder D3D12 with Microsoft's D3D12Core.dll belongs beside the program)") } else { why }
    })?;
    device.ok_or_else(|| "no Direct3D 12 device".into())
}

/// Makes the device of the first card that can do all it takes. An error says what each card lacks. Call once.
pub(super) fn make() -> Result<(), String> {
    watched();
    cvv::ask_windows();
    let mut refused = Vec::new();
    for (card, said) in in_turn()? {
        let name = name_of(&said);
        if said.VendorId == driver_profile::NVIDIA {
            driver_profile::look_at_room();
        }
        // (It has to be there before the device.)
        streamline::before_device(&said, &name);
        let device = match device_of(&card) {
            Ok(device) => device,
            Err(why) => {
                refused.push(format!("{name}: {why}"));
                continue;
            }
        };
        // SAFETY: a plain query.
        let driver = unsafe { card.CheckInterfaceSupport(&IDXGIDevice::IID) }.unwrap_or(0) as u64;
        let version = (0..4).rev().map(|i| (driver >> (16 * i) & 0xffff).to_string()).collect::<Vec<_>>().join(".");
        crawl::before(&name, &version);
        let can = Can::of(&device, said.VendorId);
        crawl::chosen(can.in_place);
        let lacks = can.lacks();
        if !lacks.is_empty() {
            refused.push(format!("{name} does not have {}", lacks.join(", ")));
            continue;
        }
        if !can.in_place && !crawl::by_copies() {
            tracing::warn!(
                "PC renderer: the processor cannot write {name}'s memory in place (is Resizable BAR on in the computer's firmware?): what it writes goes there \
                 by copies, and small things are read over the bus, which is slower{}",
                cvv::advice(said.VendorId)
            );
        }
        hear(&device);
        // (What the game's heaps are made of is opened from here on, before the game has it.)
        crate::system::pieces::open_with(&device)?;
        // (Before anything else is made with the device.)
        let samplers = sampler_places::take(&device)?;
        let met = if said.VendorId == driver_profile::NVIDIA && crate::panels::on_wine() {
            let began = std::time::Instant::now();
            let met = sampler_places::meet(&device, &samplers).inspect_err(|e| tracing::warn!("PC renderer: the samplers are not met in their order: {e}"));
            let met = met.unwrap_or_default();
            tracing::info!("PC renderer: {} samplers met first, by a pipeline each, in {} ms (NVIDIA under Wine)", met.len(), began.elapsed().as_millis());
            met
        } else {
            Vec::new()
        };
        // SAFETY: plain creations and queries.
        let graphics: ID3D12CommandQueue = unsafe {
            match streamline::device_made(&device) {
                Some(queue) => queue,
                None => device
                    .CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC { Type: D3D12_COMMAND_LIST_TYPE_DIRECT, ..Default::default() })
                    .map_err(err("the queue for graphics"))?,
            }
        };
        tracing::info!("PC renderer: the card: {name}, {} MiB, driver {version}; {can:x?}", said.DedicatedVideoMemory >> 20);
        renewed::drawn_with(said.VendorId, crate::panels::on_wine());
        let _ = NUMBERS.set([said.VendorId, said.DeviceId]);
        let _ = RX_9000.set(is_rx_9000(said.VendorId, said.DeviceId));
        super::nvidia::drawn_with(said.VendorId, crate::panels::on_wine());
        if let Some(kind) = *RADEON.get_or_init(|| Radeon::of(said.VendorId, said.DeviceId)) {
            tracing::info!("PC renderer: one of AMD's cards ({kind:?}, {:#06x}): made for with the care its driver wants", said.DeviceId);
        }
        // SAFETY: a plain query with the structure it is for.
        let shares = unsafe { asked::<D3D12_FEATURE_DATA_ARCHITECTURE1>(&device, D3D12_FEATURE_ARCHITECTURE1) }.UMA.as_bool() && said.VendorId != driver_profile::NVIDIA;
        SHARES.store(shares, Relaxed);
        let _ = CARD.set(Card { device, graphics, memory: bytes_of(&said), _samplers: samplers, _met: met });
        let [own, beside] = [DXGI_MEMORY_SEGMENT_GROUP_LOCAL, DXGI_MEMORY_SEGMENT_GROUP_NON_LOCAL].map(|kind| memory_of(kind).map_or(0, |[_, room]| room >> 20));
        tracing::info!(
            "PC renderer: Windows gives it {own} MiB as the card's and {beside} MiB of the PC's{}; it counts as one of {} MiB",
            if shares { ", which are one here" } else { "" },
            bytes_of(&said) >> 20
        );
        super::record::card(&said, &version);
        return Ok(());
    }
    Err(if refused.is_empty() { "this PC has no graphics card".into() } else { refused.join("; ") })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_that_is_not_enough_is_told_all_it_lacks() {
        assert_eq!(Can::default().lacks().len(), 5);
        let enough = Can { model: 0x66, binding: 3, tiles: 2, mesh: 10, rays: 11, barriers: true, in_place: true, barycentrics: true };
        assert_eq!(enough.lacks(), Vec::<&str>::new());
        assert_eq!(Can { mesh: 0, barriers: false, ..enough }.lacks().iter().map(|l| &l[..6]).collect::<Vec<_>>(), ["mesh s", "enhanc"]);
        assert!([0, 10].iter().all(|&rays| Can { rays, ..enough }.lacks().is_empty()), "with ray tracing off");
        assert!(Can { barycentrics: false, ..enough }.lacks().is_empty(), "programs are made without");
        assert!(Can { in_place: false, ..enough }.lacks().is_empty(), "what the processor writes goes by copies there");
    }

    #[test]
    fn a_player_chooses_among_real_cards() {
        let of = |all: &[(&str, u64)]| listed(&all.iter().map(|&(name, gib)| (name.to_owned(), gib << 30)).collect::<Vec<_>>());
        assert_eq!(of(&[("large", 16), ("in the processor", 0), ("small", 8), ("large", 16)]), [0, 2]);
        assert_eq!(of(&[("in the processor", 0)]), [0]);
        assert_eq!(listed_with(&[("large".to_owned(), 12 << 30), ("in the processor".to_owned(), 485 << 20)], 0), [0, 1]);
        assert!(of(&[]).is_empty());
    }

    #[test]
    fn a_card_without_memory_of_its_own_counts_with_the_pcs() {
        let gib = |n: u64| n << 30;
        // (From 2 GiB of its own on nothing changes.)
        assert_eq!([gib(2), gib(8), gib(24)].map(|own| counts_as(own, gib(16), false)), [gib(2), gib(8), gib(24)]);
        assert_eq!(counts_as(485 << 20, gib(15), true), (485 << 20) + gib(15) / 2);
        assert_eq!(counts_as(485 << 20, gib(48), false), gib(8));
        assert_eq!([gib(2), gib(4), gib(16)].map(|own| counts_as(own, gib(8), true)), [gib(6), gib(8), gib(16)]);
        assert!(in_a_processor(0x1002, 0x13c0) && !in_a_processor(0x1002, 0x747e) && !in_a_processor(0x10de, 0x13c0));
        assert_eq!(both([100, 485], [900, 15_600], 8_192), [1000, 8_192]);
        assert_eq!(both([100, 7_000], [900, 485], 8_192), [1000, 7_000]);
    }

    #[test]
    fn amds_cards_are_told_apart() {
        let of = |device| Radeon::of(0x1002, device);
        assert_eq!([0x73df, 0x73ff, 0x73ef].map(of), [Some(Radeon::Rdna2); 3]);
        assert_eq!([0x744c, 0x73f0].map(of), [Some(Radeon::Rdna3); 2]);
        assert_eq!([0x7550, 0x7590, 0x7310].map(of), [Some(Radeon::Later); 3]);
        assert_eq!([0x7440, 0x7470, 0x749f, 0x15bf, 0x150e, 0x1586, 0x1902].map(of), [Some(Radeon::Rdna3); 7]);
        assert_eq!([0x13c0, 0x164e, 0x743f].map(of), [Some(Radeon::Rdna2); 3]);
        assert_eq!(Radeon::of(0x10de, 0x73df), None);
        assert_eq!([[0x1002, 0x163f], [0x1002, 0x1435], [0x1002, 0x744c], [0x10de, 0x163f]].map(deck), [true, true, false, false]);
        assert_eq!([(0x1002, 0x7550), (0x1002, 0x7590), (0x1002, 0x15bf), (0x1002, 0x744c), (0x10de, 0x7550)].map(|(v, d)| is_rx_9000(v, d)), [true, true, false, false, false]);
    }

    #[test]
    fn what_is_said_of_many_objects_is_one_kind() {
        let said = |object, slot| kind(&format!("ID3D12Device::CreateView: Resource (0x{object:016X}:'window {object:#x}') in slot {slot} is no 2D texture"));
        assert_eq!(said(0x255_B8B8_5D10_u64, 7), said(0x9, 341_573));
        assert_ne!(said(9, 7), kind("ID3D12Device::CreateView: Resource (0x9:'window 0x9') in slot 7 is no 3D texture"));
    }

    #[test]
    fn the_card_the_tests_draw_with_is_enough() {
        if crate::render::testgpu::Gpu::get().is_none() {
            return;
        }
        let all = cards().unwrap();
        let enough = all.iter().any(|(card, _)| device_of(card).is_ok_and(|device| Can::of(&device, 0).lacks().is_empty()));
        assert!(enough, "{:?}", all.iter().map(|(card, _)| device_of(card).map(|d| Can::of(&d, 0))).collect::<Vec<_>>());
    }
}
