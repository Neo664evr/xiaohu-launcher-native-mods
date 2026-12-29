//! NVIDIA's DLSS frame generation, through the same part of the driver as DLSS ([`super::dlss`]). From Xiaohu Native's `dlssfg.rs` (GPL-3.0-or-later).
//!
//! Its model is `nvngx_dlssg.dll` in one of the folders DLSS's is looked for in. Without one there the driver may take one of its own: that of driver
//! 621.40 (310.2.1) made the feature and then refused every picture (0xbad00005), where 310.9.16 made them all (RTX 5070).
//!
//! The library takes lists of any queue that is not for copies alone, both to make the feature and for its pictures (`nvsdk_ngx.h`, `InCmdList`).
//! What it can be told beyond what it needs is in [`Asked`], all of it off.
use std::ffi::c_void;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT;
use windows::core::Interface;

use super::dlss::{Map, NGX, Ngx, ONE, Params, held, slot, well};
use super::generate::{Inputs, MOST, View, single};
use super::arch::{Arch, arch};
use crate::d3d::err;

/// `NVSDK_NGX_Feature_FrameGeneration`.
const FEATURE: i32 = 11;
/// `NVSDK_NGX_Result_FAIL_FeatureNotSupported`: not about these pictures, but about any.
const NOT_HERE: u32 = 0xbad0_0001;
/// How a refusal begins that no other picture would change.
const NEVER: &str = "this card or its driver has none";

/// Whether `why`, from [`Feature::new`], holds for every picture. (The driver's part may have said before that there is one: [`able`].)
pub(super) fn never(why: &str) -> bool {
    why.starts_with(NEVER)
}

/// What the driver's part says of it: how many pictures to a frame at the most, or why none.
pub(super) fn able(can: Map) -> Result<u32, String> {
    let number = |name| can.get(slot::GET_I32, name);
    if number(c"FrameGeneration.NeedsUpdatedDriver").is_some_and(|v| v != 0) {
        let least = [c"FrameGeneration.MinDriverVersionMajor", c"FrameGeneration.MinDriverVersionMinor"].map(|n| can.get(slot::GET_U32, n));
        return Err(format!("the driver is too old for it (at least {least:?})"));
    }
    if number(c"FrameGeneration.Available") != Some(1) {
        return Err(none(arch() == Arch::AmpereTuring, number(c"FrameGeneration.FeatureInitResult")));
    }
    Ok(can.get(slot::GET_U32, c"DLSSG.MultiFrameCountMax").unwrap_or(1).clamp(1, MOST))
}

/// `without`: the card is of a series NVIDIA makes it for only from the next one on. (The driver says the same of that as of a file that is missing,
/// and a player with a whole one looked for what was broken.)
fn none(without: bool, why: Option<u32>) -> String {
    if without {
        return "it needs an RTX 40 or 50, and nothing is missing here. FSR's frame generation runs on this card".into();
    }
    format!(
        "this card, driver or Windows has none ({why:x?}). It needs an RTX 40 or 50, NVIDIA's nvngx_dlssg.dll (`Get-NVIDIA-DLSS.cmd` fetches it) and, in Windows' \
         Settings > System > Display > Graphics, hardware-accelerated GPU scheduling"
    )
}

/// `XIAOHU_NATIVE_FG_<name>=1`, each off by itself: not one has been seen in the game yet.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
struct Asked {
    /// `LIGHTER`: the library puts its picture together in a lighter way (`DLSSG.LiteCandidateBlendingEnabled`, "a lighter blending mode for generating
    /// the final output"). For the card's time; the picture may be worse where something was hidden in one of the two frames.
    lighter: bool,
    /// `SPARE`: it hears when it is made that it never gets a picture without the interface, nor the interface, so that it can leave out the memory for them.
    spare: bool,
    /// `ALL_TOLD`: it is told as well what NVIDIA's own helper for this call always says: which movement means none, and how far apart in depth two things are.
    all_told: bool,
    /// `ONE_AT_RESET`: a frame with nothing before it, whose pictures nobody sees, has one made and not all of them. (It has to have that one: from it the
    /// next goes on. With 2x there is only one in any case.)
    one_at_reset: bool,
    /// `TIMES`: the log says how long the card takes to it.
    times: bool,
}

impl Asked {
    fn of(said: impl Fn(&str) -> Option<String>) -> Asked {
        let on = |name: &str| said(&format!("XIAOHU_NATIVE_FG_{name}")).is_some_and(|v| v.trim() == "1");
        Asked { lighter: on("LIGHTER"), spare: on("SPARE"), all_told: on("ALL_TOLD"), one_at_reset: on("ONE_AT_RESET"), times: on("TIMES") }
    }

    /// Whether the feature itself is made otherwise.
    fn makes_another(self) -> bool {
        self.lighter || self.spare
    }

    /// How many of `all` pictures are made. The library is told of so many, and gets a call for each: it wants no number left out.
    fn count(self, all: usize, reset: bool) -> usize {
        if reset && self.one_at_reset { all.min(1) } else { all }
    }
}

fn asked() -> Asked {
    static ASKED: OnceLock<Asked> = OnceLock::new();
    *ASKED.get_or_init(|| {
        let asked = Asked::of(|name| std::env::var(name).ok());
        if asked != Asked::default() {
            tracing::info!("frame generation: of DLSS's is asked for: {asked:?}");
        }
        asked
    })
}

/// `XIAOHU_NATIVE_FG_ALL_TOLD`, for Streamline's way too.
pub(super) fn all_told() -> bool {
    asked().all_told
}

/// `NVSDK_NGX_DLSSG_ResourceFlags`: `HUDLess`, `UI` and `UIAlpha`. (Not the distortion field: some frames have one.)
const NEVER_GIVEN: u32 = (1 << 3) | (1 << 4) | (1 << 7);
/// The movement that means none: a number no movement of the engine's has. (Zero is what all that stands still has.)
const NO_MOVEMENT: f32 = f32::MAX;
/// The least depth between two things that lie side by side: what NVIDIA's header gives where nobody says another.
const APART: f32 = 40.0;

const SAME: [[f32; 4]; 4] = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];

/// From this frame's screen to the earlier one's, and back. Across a cut there is no such way, and the library is told of none.
fn between(view: &View, earlier: &View, reset: bool) -> [[[f32; 4]; 4]; 2] {
    if reset {
        return [SAME; 2];
    }
    let both = [view.to(earlier), earlier.to(view)].map(|way| single(&way));
    if both.iter().flatten().flatten().all(|v| v.is_finite()) { both } else { [SAME; 2] }
}

/// What a feature is made for.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct For {
    pub(super) size: [u32; 2],
    pub(super) format: DXGI_FORMAT,
    pub(super) render: [u32; 2],
}

/// Goes when the last list that used it has run: whoever records with it keeps it until then.
pub(super) struct Feature {
    handle: usize,
    params: usize,
    pub(super) of: For,
    /// `XIAOHU_NATIVE_FG_TIMES`. (It lives as long as the lists that write into it.)
    times: Option<Times>,
}

impl Drop for Feature {
    fn drop(&mut self) {
        let Some(ngx) = NGX.get().filter(|_| !super::crash::is_gone()) else { return };
        let _one = held(&ONE);
        // SAFETY: made by the library for us; no list uses it any more.
        unsafe {
            (ngx.release)(self.handle as *mut c_void);
            (ngx.destroy)(self.params as *mut Params);
        }
    }
}

impl Feature {
    /// `list` is open.
    pub(super) fn new(list: &ID3D12GraphicsCommandList7, of: For) -> Result<Feature, String> {
        super::crash::here()?;
        let ngx = NGX.get().ok_or("the driver's part is not there")?;
        let _one = held(&ONE);
        let mut params = std::ptr::null_mut();
        // SAFETY: a place for the answer.
        let said = unsafe { (ngx.allocate)(&mut params) };
        if !well(said) || params.is_null() {
            return Err(format!("no parameters ({said:#x})"));
        }
        let map = Map(params);
        for (name, value) in [
            (c"CreationNodeMask", 1),
            (c"VisibilityNodeMask", 1),
            (c"Width", of.size[0]),
            (c"Height", of.size[1]),
            (c"DLSSG.BackbufferFormat", of.format.0 as u32),
            (c"DLSSG.InternalWidth", of.render[0]),
            (c"DLSSG.InternalHeight", of.render[1]),
            (c"DLSSG.DynamicResolution", 0),
        ] {
            map.u32(name, value);
        }
        super::ngx_memory::give(map);
        let asked = asked();
        let mut handle = std::ptr::null_mut();
        let mut make = |lighter: bool, spare: bool| {
            if asked.makes_another() {
                map.u32(c"DLSSG.LiteCandidateBlendingEnabled", lighter.into());
                map.u32(c"DLSSG.ResourceNeverProvidedFlags", if spare { NEVER_GIVEN } else { 0 });
            }
            // SAFETY: an open list of ours, the parameters just filled, a place for the answer.
            unsafe { (ngx.create)(list.as_raw(), FEATURE, params, &mut handle) }
        };
        let mut said = make(asked.lighter, asked.spare);
        if !well(said) && said != NOT_HERE && asked.makes_another() {
            tracing::warn!("frame generation: DLSS's is refused with what XIAOHU_NATIVE_FG_LIGHTER and _SPARE ask for ({said:#x}); it is made without");
            said = make(false, false);
        }
        if !well(said) || handle.is_null() {
            // SAFETY: made just now.
            unsafe { (ngx.destroy)(params) };
            return Err(refusal(of, said));
        }
        tracing::info!("frame generation: DLSS's is made for {of:?}");
        let times = asked.times.then(|| Times::new(list).inspect_err(|why| tracing::warn!("frame generation: no times of DLSS's: {why}")).ok()).flatten();
        Ok(Feature { handle: handle as usize, params: params as usize, of, times })
    }
}

fn refusal(of: For, said: u32) -> String {
    if said == NOT_HERE { format!("{NEVER} ({said:#x})") } else { format!("{of:?} is refused ({said:#x})") }
}

#[cfg(test)]
#[test]
fn only_a_want_of_it_on_the_card_holds_for_every_picture() {
    let of = For { size: [1280, 720], format: DXGI_FORMAT(28), render: [856, 480] };
    assert!(never(&refusal(of, 0xbad0_0001)));
    assert!(!never(&refusal(of, 0xbad0_0005)) && !never("no parameters (0xbad00001)"));
}

#[cfg(test)]
#[test]
fn a_card_without_it_is_told_so_and_not_of_a_missing_file() {
    let older = none(true, Some(0xbad0_0001));
    assert!(older.contains("RTX 40") && older.contains("FSR") && !older.contains("dll"), "{older}");
    let other = none(false, Some(0xbad0_0001));
    assert!(other.contains("nvngx_dlssg.dll") && other.contains("bad00001") && other.contains("GPU scheduling"), "{other}");
}

#[cfg(test)]
#[test]
fn nothing_beyond_what_it_needs_is_asked_for_unless_somebody_says_so() {
    let of = |all: &'static [(&str, &str)]| Asked::of(|name| all.iter().find(|(n, _)| *n == name).map(|(_, v)| v.to_string()));
    assert_eq!(of(&[]), Asked::default());
    assert_eq!(of(&[("XIAOHU_NATIVE_FG_LIGHTER", "0"), ("XIAOHU_NATIVE_FG_SPARE", "")]), Asked::default());
    let lighter = of(&[("XIAOHU_NATIVE_FG_LIGHTER", " 1 "), ("XIAOHU_NATIVE_FG_TIMES", "1")]);
    assert_eq!(lighter, Asked { lighter: true, times: true, ..Asked::default() });
    assert!(lighter.makes_another() && !Asked { all_told: true, times: true, ..Asked::default() }.makes_another());
}

#[cfg(test)]
#[test]
fn across_a_cut_there_is_no_way_from_one_screen_to_the_other() {
    let still = SAME.map(|row| row.map(f64::from));
    let at = |x: f64| {
        let (mut to_world, mut from_world) = (still, still);
        (to_world[3][0], from_world[3][0]) = (x, -x);
        View { to_world, from_world, to_clip: still, from_clip: still, near: 0.1, far: 1000.0, fov: 1.0, aspect: 1.5 }
    };
    let [there, back] = between(&at(5.0), &at(2.0), false);
    assert_eq!((there[3][0], back[3][0]), (3.0, -3.0));
    assert_eq!(between(&at(5.0), &at(2.0), true), [SAME; 2]);
    assert_eq!(between(&at(f64::NAN), &at(2.0), false), [SAME; 2]);
}

#[cfg(test)]
#[test]
fn a_frame_nobody_sees_the_pictures_of_has_one_if_that_is_asked_for() {
    let one = Asked { one_at_reset: true, ..Asked::default() };
    assert_eq!([one.count(3, true), one.count(1, true), one.count(3, false), one.count(0, true)], [1, 1, 3, 0]);
    assert_eq!(Asked::default().count(3, true), 3);
}

/// How long the card takes to a frame's pictures, from the beginning of the library's work to its end: what another queue does meanwhile is in it.
struct Times {
    heap: ID3D12QueryHeap,
    back: ID3D12Resource,
    /// The answers, for the processor.
    seen: usize,
    /// Ticks of a millisecond.
    rate: f64,
    sums: Mutex<Sums>,
}

struct Sums {
    /// Frames since the feature was made.
    frames: usize,
    took: Vec<f64>,
    said: Instant,
}

// SAFETY: D3D12 objects are free-threaded; the buffer stays mapped as long as it lives, and is read behind the lock.
unsafe impl Send for Times {}
// SAFETY: as above.
unsafe impl Sync for Times {}

impl Times {
    /// A place is read when its turn comes again: by so many frames later its list has long run.
    const PLACES: usize = 64;
    const EVERY: Duration = Duration::from_secs(10);

    fn new(list: &ID3D12GraphicsCommandList7) -> Result<Times, String> {
        let count = 2 * Self::PLACES as u32;
        let place = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_READBACK, ..Default::default() };
        let desc = super::space::buffer_desc(u64::from(count) * 8, D3D12_RESOURCE_FLAG_NONE);
        let (mut device, mut heap, mut back, mut seen) = (None::<ID3D12Device>, None, None, std::ptr::null_mut());
        // SAFETY: plain creations; the descriptions live for the calls.
        unsafe {
            list.GetDevice(&mut device).map_err(err("the card of a list"))?;
            let device = device.ok_or("a list without a card")?;
            // (Only to ask: the list does not know which queue it is for, and the clock is the card's.)
            let queue: ID3D12CommandQueue = device.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC { Type: list.GetType(), ..Default::default() }).map_err(err("a queue to ask"))?;
            let rate = queue.GetTimestampFrequency().map_err(err("the card's clock"))? as f64 / 1000.0;
            device.CreateQueryHeap(&D3D12_QUERY_HEAP_DESC { Type: D3D12_QUERY_HEAP_TYPE_TIMESTAMP, Count: count, NodeMask: 0 }, &mut heap).map_err(err("timestamps"))?;
            device.CreateCommittedResource(&place, D3D12_HEAP_FLAG_NONE, &desc, D3D12_RESOURCE_STATE_COPY_DEST, None, &mut back).map_err(err("room for timestamps"))?;
            let (heap, back): (ID3D12QueryHeap, ID3D12Resource) = (heap.ok_or("no timestamps")?, back.ok_or("no room for timestamps")?);
            back.Map(0, None, Some(&mut seen)).map_err(err("timestamps for the processor"))?;
            Ok(Times { heap, back, seen: seen as usize, rate, sums: Mutex::new(Sums { frames: 0, took: Vec::new(), said: Instant::now() }) })
        }
    }

    /// The library's work begins in `list`: the place of its times.
    ///
    /// # Safety
    /// The list is open, and the feature these belong to is kept until it has run; [`Self::ends`] follows in the same list.
    unsafe fn begins(&self, list: &ID3D12GraphicsCommandList7) -> u32 {
        let mut s = self.sums.lock().unwrap_or_else(|e| e.into_inner());
        let place = s.frames % Self::PLACES;
        if s.frames >= Self::PLACES {
            // SAFETY: within the mapped buffer.
            let [from, to] = [0, 1].map(|i| unsafe { (self.seen as *const u64).add(2 * place + i).read_volatile() });
            s.took.push(to.saturating_sub(from) as f64 / self.rate);
        }
        s.frames += 1;
        if s.said.elapsed() >= Self::EVERY {
            s.said = Instant::now();
            if let Some(line) = said(&mut s.took) {
                tracing::info!("frame generation: {line}");
            }
            s.took.clear();
        }
        let first = 2 * place as u32;
        // SAFETY: the caller's; a place no list on its way writes.
        unsafe { list.EndQuery(&self.heap, D3D12_QUERY_TYPE_TIMESTAMP, first) };
        first
    }

    /// # Safety
    /// As for [`Self::begins`], which said `first`.
    unsafe fn ends(&self, list: &ID3D12GraphicsCommandList7, first: u32) {
        // SAFETY: the caller's.
        unsafe {
            list.EndQuery(&self.heap, D3D12_QUERY_TYPE_TIMESTAMP, first + 1);
            list.ResolveQueryData(&self.heap, D3D12_QUERY_TYPE_TIMESTAMP, first, 2, &self.back, u64::from(first) * 8);
        }
    }
}

/// `took`: milliseconds. None: too few to say.
fn said(took: &mut [f64]) -> Option<String> {
    if took.len() < 20 {
        return None;
    }
    took.sort_by(f64::total_cmp);
    let at = |part: usize| took[(took.len() - 1) * part / 100];
    let mean = took.iter().sum::<f64>() / took.len() as f64;
    Some(format!("DLSS's pictures took the card {mean:.3} ms a frame over {} frames; half of them less than {:.3}, one in ten more than {:.3}", took.len(), at(50), at(90)))
}

#[cfg(test)]
#[test]
fn the_log_says_what_the_pictures_take_the_card() {
    assert_eq!(said(&mut [1.0; 19]), None);
    let mut took: Vec<f64> = (1..=101).rev().map(f64::from).collect();
    let line = said(&mut took).unwrap();
    assert!(line.contains("51.000 ms a frame over 101 frames") && line.contains("less than 51.000") && line.contains("more than 91.000"), "{line}");
}

/// What one frame's pictures are made of.
pub(super) struct Work<'a> {
    pub(super) feature: &'a Feature,
    /// The engine's picture without the interface, and where the generated ones go.
    pub(super) picture: &'a ID3D12Resource,
    pub(super) into: &'a [ID3D12Resource],
    pub(super) inputs: &'a Inputs,
    pub(super) view: &'a View,
    pub(super) earlier: &'a View,
    pub(super) reset: bool,
    /// The picture is made for a screen in HDR.
    pub(super) bright: bool,
    /// How the picture was turned after it was drawn ([`super::warp`]).
    pub(super) field: Option<&'a ID3D12Resource>,
}

impl Work<'_> {
    /// Records all of them.
    ///
    /// # Safety
    /// `list` is open; all textures lie for it as the library wants them (what it reads for shaders to read, what it writes for them to write), and
    /// live, as does the feature, until the list has run.
    pub(super) unsafe fn record(&self, list: &ID3D12GraphicsCommandList7) -> Result<(), String> {
        super::crash::here()?;
        let ngx = NGX.get().ok_or("the driver's part is not there")?;
        let map = Map(self.feature.params as *mut Params);
        let (said, view) = (&self.inputs.said, self.view);
        let (to_clip, from_clip) = (single(&view.to_clip), single(&view.from_clip));
        let [to_earlier, from_earlier] = between(view, self.earlier, self.reset);
        let into = &self.into[..asked().count(self.into.len(), self.reset)];
        let _one = held(&ONE);
        for (name, texture) in [(c"DLSSG.Backbuffer", self.picture), (c"DLSSG.MVecs", &self.inputs.copies.vectors), (c"DLSSG.Depth", &self.inputs.copies.depth)] {
            map.resource(name, texture.as_raw());
        }
        for name in [c"DLSSG.HUDLess", c"DLSSG.UI", c"DLSSG.UIAlpha", c"DLSSG.OutputReal", c"DLSSG.OutputDisableInterpolation"] {
            map.resource(name, std::ptr::null_mut());
        }
        map.resource(c"DLSSG.BidirectionalDistortionField", self.field.map_or(std::ptr::null_mut(), |f| f.as_raw()));
        for (name, matrix) in [
            (c"DLSSG.CameraViewToClip", &to_clip),
            (c"DLSSG.ClipToCameraView", &from_clip),
            (c"DLSSG.ClipToLensClip", &SAME),
            (c"DLSSG.ClipToPrevClip", &to_earlier),
            (c"DLSSG.PrevClipToClip", &from_earlier),
        ] {
            map.pointer(name, matrix.as_ptr().cast());
        }
        let or_one = |v: f32| if v == 0.0 { 1.0 } else { v };
        let [right, up, forward, at] = view.axes();
        for (name, value) in [
            // (On the screen: twice as much, and upwards.)
            (c"DLSSG.JitterOffsetX", 2.0 * said.jitter[0] / said.render[0].max(1) as f32),
            (c"DLSSG.JitterOffsetY", -2.0 * said.jitter[1] / said.render[1].max(1) as f32),
            (c"DLSSG.MvecScaleX", or_one(said.vectors_scale[0])),
            (c"DLSSG.MvecScaleY", or_one(said.vectors_scale[1])),
            (c"DLSSG.CameraPinholeOffsetX", 0.0),
            (c"DLSSG.CameraPinholeOffsetY", 0.0),
            (c"DLSSG.CameraPosX", at[0]),
            (c"DLSSG.CameraPosY", at[1]),
            (c"DLSSG.CameraPosZ", at[2]),
            (c"DLSSG.CameraUpX", up[0]),
            (c"DLSSG.CameraUpY", up[1]),
            (c"DLSSG.CameraUpZ", up[2]),
            (c"DLSSG.CameraRightX", right[0]),
            (c"DLSSG.CameraRightY", right[1]),
            (c"DLSSG.CameraRightZ", right[2]),
            (c"DLSSG.CameraFwdX", forward[0]),
            (c"DLSSG.CameraFwdY", forward[1]),
            (c"DLSSG.CameraFwdZ", forward[2]),
            (c"DLSSG.CameraNear", view.near),
            (c"DLSSG.CameraFar", view.far),
            (c"DLSSG.CameraFOV", view.fov),
            (c"DLSSG.CameraAspectRatio", view.aspect),
        ] {
            map.f32(name, value);
        }
        for (name, value) in [
            (c"DLSSG.MultiFrameCount", into.len() as u32),
            (c"DLSSG.ColorBuffersHDR", self.bright.into()),
            (c"DLSSG.DepthInverted", said.inverted.into()),
            (c"DLSSG.CameraMotionIncluded", 1),
            (c"DLSSG.NotRenderingGameFrames", 0),
            (c"DLSSG.OrthoProjection", 0),
            (c"DLSSG.MvecDilated", 0),
            (c"DLSSG.MvecJittered", said.vectors_jittered.into()),
            (c"DLSSG.MenuDetectionEnabled", 0),
            // (Not said, the library's log complains of it.)
            (c"DLSSG.BackbufferSubrectBaseX", 0),
            (c"DLSSG.BackbufferSubrectBaseY", 0),
            (c"DLSSG.BackbufferSubrectWidth", self.feature.of.size[0]),
            (c"DLSSG.BackbufferSubrectHeight", self.feature.of.size[1]),
            // (The engine's textures may be larger than what a frame uses.)
            (c"DLSSG.MVecsSubrectBaseX", 0),
            (c"DLSSG.MVecsSubrectBaseY", 0),
            (c"DLSSG.MVecsSubrectWidth", said.vectors_size[0]),
            (c"DLSSG.MVecsSubrectHeight", said.vectors_size[1]),
            (c"DLSSG.DepthSubrectBaseX", 0),
            (c"DLSSG.DepthSubrectBaseY", 0),
            (c"DLSSG.DepthSubrectWidth", said.render[0]),
            (c"DLSSG.DepthSubrectHeight", said.render[1]),
        ] {
            map.u32(name, value);
        }
        if asked().all_told {
            map.u32(c"DLSSG.AutomodeOverrideReset", 0);
            map.f32(c"DLSSG.MvecInvalidValue", NO_MOVEMENT);
            map.f32(c"DLSSG.MinRelativeLinearDepthObjectSeparation", APART);
        }
        // SAFETY: the caller's: the list is open, and the feature with its times is kept until it has run.
        let first = self.feature.times.as_ref().map(|times| (times, unsafe { times.begins(list) }));
        let done = self.pictures(ngx, map, list, into);
        if let Some((times, first)) = first {
            // SAFETY: as above.
            unsafe { times.ends(list, first) };
        }
        done
    }

    /// One after the other. What `map` points to lives until this returns; the rest is as for [`Self::record`], which has the library's lock.
    fn pictures(&self, ngx: &Ngx, map: Map, list: &ID3D12GraphicsCommandList7, into: &[ID3D12Resource]) -> Result<(), String> {
        for (i, into) in into.iter().enumerate() {
            map.resource(c"DLSSG.OutputInterpolated", into.as_raw());
            map.u32(c"DLSSG.MultiFrameIndex", i as u32 + 1);
            map.u32(c"DLSSG.Reset", u32::from(self.reset && i == 0));
            // SAFETY: the caller's; the matrices live until the call returns.
            let went = unsafe { (ngx.evaluate)(list.as_raw(), self.feature.handle as *const c_void, map.0, std::ptr::null()) };
            if !well(went) {
                return Err(format!("the library refuses a picture ({went:#x})"));
            }
        }
        Ok(())
    }
}
