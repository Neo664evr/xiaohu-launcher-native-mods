//! How the game runs, in a corner of the picture, as Classic shows it: the fps line, and with F3 or F9 the whole panel. (F3 has all of it or nothing,
//! F9 goes through its sizes: the line, all of it, nothing.)
//!
//! All of it happens on the panels' thread, twice a second while it is open ([`EVERY`]). What says the same as before is not painted again, and
//! so not copied for the card either. What this renderer does not know has no line. Classic's lines come first, in its order; what only this engine
//! knows (`stats_game`, `stats_picture`, `stats_specs`, `stats_gpu_temp`, `stats_cost`) is there if the player wants it. In the place of Classic's
//! phases of a frame is what [`render::slow`] notes: how long whatever of ours can hold a frame up took, for each frame. That is the sum of all
//! threads, so it is no part of the frame's own time.
pub(super) mod line;
mod look;
mod rows;
mod specs;
pub(super) mod temps;

pub(super) fn pc() -> String {
    specs::line()
}

use std::sync::Arc;
use std::time::{Duration, Instant};

use windows::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows_sys::Win32::System::Threading::GetCurrentProcess;

use super::Pane;
use super::brand::{self, grid::{self, Panel}};
use super::figures::Figures;
use crate::render::figures::{Counted, Kept, Made};
use crate::render::slow::{KINDS, On};
use crate::{render, settings};
use look::{Look, Part};
#[allow(unused_imports, reason = "for Xiaohu Native's menu, which has these options")]
pub(crate) use look::set;

/// How often there are new figures.
pub(super) const EVERY: Duration = Duration::from_millis(500);
/// How much there is of the figures after F3 (0: nothing, 1: one line, 2: all): all if there was nothing, else nothing.
pub(super) fn shown_or_not(now: u8) -> u8 {
    if now == 0 { 2 } else { 0 }
}

/// The slowest hundredth of fewer frames than this says little.
const ENOUGH: usize = 100;
/// How much of what is new counts in what held frames up: one slow frame does not throw it about.
const SMOOTH: f32 = 0.25;
/// A frame at thirty a second, in microseconds.
const MARK: u64 = 33_333;

/// The kinds of [`render::slow`] that have a line. Not there: the driver's long calls, what it compiles and what stood still, which happen inside of others.
const HELD: [(On, &str); KINDS - 3] = [
    (On::Card, "waits for the card"),
    (On::Programs, "waits for programs"),
    (On::Textures, "waits for textures"),
    (On::Making, "textures made"),
    (On::Mapping, "memory mappings"),
    (On::Heaps, "heaps made"),
    (On::Buffers, "buffers followed"),
    (On::Pages, "pages"),
    (On::Lists, "lists sent"),
    (On::Screen, "present"),
    (On::Memory, "Windows' memory"),
    (On::Report, "log lines"),
];

/// The PC's memory in bytes: all the game has; all there is, and what is left with the page file.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Memory {
    committed: u64,
    all: u64,
    left: u64,
}

impl Memory {
    /// What Windows can still promise. (One plain question, as the fps line asks it twice a second.)
    fn left() -> Option<u64> {
        // SAFETY: a question with a structure that says how large it is.
        unsafe {
            let mut all: MEMORYSTATUSEX = std::mem::zeroed();
            all.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
            (GlobalMemoryStatusEx(&mut all) != 0).then_some(all.ullAvailPageFile)
        }
    }

    fn now() -> Option<Memory> {
        let mut game = PROCESS_MEMORY_COUNTERS { cb: size_of::<PROCESS_MEMORY_COUNTERS>() as u32, ..Default::default() };
        // SAFETY: questions about this process and the system; both structures say how large they are.
        unsafe {
            let mut all: MEMORYSTATUSEX = std::mem::zeroed();
            all.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
            let known = K32GetProcessMemoryInfo(windows::Win32::Foundation::HANDLE(GetCurrentProcess()), &mut game, game.cb).as_bool() && GlobalMemoryStatusEx(&mut all) != 0;
            known.then(|| Memory {
                committed: game.PagefileUsage as u64,
                all: all.ullTotalPhys,
                left: all.ullAvailPageFile,
            })
        }
    }
}

/// For each frame since the last figures: draws, those left out, and microseconds of each kind of [`render::slow`].
#[derive(Clone, Copy, Debug, PartialEq)]
struct Each {
    draws: f32,
    late: f32,
    held: [f32; KINDS],
}

impl Each {
    fn between(before: &Counted, now: &Counted) -> Option<Each> {
        let frames = now.frames.checked_sub(before.frames).filter(|&n| n > 0)? as f32;
        let each = |a: u64, b: u64| b.saturating_sub(a) as f32 / frames;
        let mut held: [f32; KINDS] = std::array::from_fn(|i| each(before.held[i], now.held[i]) / 1000.0);
        // (Heaps are made while memory is mapped, and noted there too.)
        held[On::Mapping as usize] = (held[On::Mapping as usize] - held[On::Heaps as usize]).max(0.0);
        Some(Each { draws: each(before.draws, now.draws), late: each(before.late, now.late), held })
    }
}

/// What the whole panel is made of.
#[derive(Clone, Debug, Default)]
struct Facts {
    numbers: Figures,
    size: [u32; 2],
    model: &'static str,
    build: &'static str,
    made: Made,
    each: Option<Each>,
    /// Milliseconds Reflex holds each frame back, if it is on.
    reflex: Option<f32>,
    pipelines: u64,
    /// Used and given: of the card's memory, of the PC's that the card reads.
    card: Option<[[u64; 2]; 2]>,
    kept: Kept,
    memory: Option<Memory>,
    warm: Option<(String, temps::Heat)>,
    /// Its lanes to the PC, if they are too few.
    lanes: Option<u32>,
    specs: Vec<String>,
    /// What the panel itself costs a frame (microseconds).
    cost: f32,
}

/// The panel while it is open.
#[derive(Default)]
pub(super) struct Overlay {
    counted: Option<Counted>,
    each: Option<Each>,
    sampled: Option<Instant>,
    cost: f32,
    before: Laid,
    failed: bool,
}

impl Overlay {
    /// The panel with these figures for a picture of this size: all of it, or one line. None: it cannot be painted.
    pub(super) fn pane(&mut self, numbers: &Figures, all: bool, picture: [u32; 2], now: Instant) -> Option<Arc<Pane>> {
        let (began, look) = (Instant::now(), look::now());
        let panel = if all {
            self.facts(numbers, picture, now, &look).panel(&look)
        } else {
            let slow = numbers.slow.filter(|_| look.detail && numbers.last.len() >= ENOUGH).map(|s| s[0]);
            rows::pill(numbers, look.detail, slow, &rows::Short::now())
        };
        let pane = self.before.lay(panel, &look, picture, settings::panel_scale(), !settings::panel_left(), if all { 1.0 - look.see } else { look.opacity });
        if let (true, Some(ms)) = (all, numbers.frame) {
            let cost = began.elapsed().as_micros() as f32 * ms / EVERY.as_millis() as f32;
            self.cost += SMOOTH * (cost - self.cost);
        }
        if pane.is_none() && !std::mem::replace(&mut self.failed, true) {
            tracing::warn!("panels: the figures cannot be painted for a picture of {}x{}", picture[0], picture[1]);
        }
        pane
    }

    fn facts(&mut self, numbers: &Figures, size: [u32; 2], now: Instant, look: &Look) -> Facts {
        let (card, memory, counted) = (render::figures::memory(), Memory::now(), render::figures::counted());
        // (Another picture or size of the panel comes in between, and is no new sample.)
        if self.sampled.is_none_or(|at| now.saturating_duration_since(at) >= EVERY * 9 / 10) {
            self.sampled = Some(now);
            let new = self.counted.replace(counted).and_then(|before| Each::between(&before, &counted));
            self.each = match (self.each, new) {
                (Some(old), Some(new)) => Some(Each { held: std::array::from_fn(|i| old.held[i] + SMOOTH * (new.held[i] - old.held[i])), ..new }),
                (old, new) => new.or(old),
            };
        }
        Facts {
            numbers: numbers.clone(),
            size,
            model: crate::system::model(),
            build: option_env!("XIAOHU_NATIVE_BUILD_ID").unwrap_or("dev"),
            made: render::figures::made(size),
            each: self.each,
            reflex: render::reflex::holds(),
            pipelines: counted.pipelines,
            card,
            kept: render::figures::kept(),
            memory,
            warm: if look.has(Part::Warm) { temps::row(temps::gpu()) } else { None },
            lanes: temps::few_lanes(),
            specs: specs::lines(memory.map_or(0, |m| m.all)),
            cost: self.cost,
        }
    }
}

/// A box in a corner as it was laid there last: what it says, and what it was painted for. The same again costs nothing.
#[derive(Default)]
pub(super) struct Laid(Option<(Panel, Wanted, Arc<Pane>)>);

#[derive(Clone, Copy, Debug, PartialEq)]
struct Wanted {
    bounds: [u32; 4],
    scale: f32,
    corner: [bool; 2],
    ground: f32,
}

impl Laid {
    /// `scale`: how much larger than usual the player wants it; `right`: on which side, unless `look` says it; `ground`: how much its ground covers.
    /// None: there is no room for it.
    fn lay(&mut self, panel: Panel, look: &Look, picture: [u32; 2], scale: f32, right: bool, ground: f32) -> Option<Arc<Pane>> {
        let usual = look.percent.map_or_else(|| brand::corner_scale(picture[1], crate::system::window::shown_dpi()), |percent| percent as f32 / 100.0);
        let wanted = Wanted { bounds: brand::bounds(picture), scale: usual * scale, corner: look.corner.unwrap_or([right, false]), ground };
        if let Some((said, over, pane)) = &self.0
            && (said, over) == (&panel, &wanted)
        {
            return Some(pane.clone());
        }
        let mut fitted = panel.clone();
        let (scale, inset) = grid::fit(&mut fitted, wanted.scale, [wanted.bounds[2], wanted.bounds[3]])?;
        let drawn = grid::raster(&fitted, scale, ground);
        let pane = Arc::new(Pane { at: brand::in_corner(wanted.bounds, drawn.size(), inset, wanted.corner), size: drawn.size(), texels: drawn.texels() });
        self.0 = Some((panel, wanted, pane.clone()));
        Some(pane)
    }
}

#[cfg(test)]
mod tests;
