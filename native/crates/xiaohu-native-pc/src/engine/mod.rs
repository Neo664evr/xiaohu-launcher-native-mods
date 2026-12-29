//! What is changed in the engine itself, apart from the functions that reached for the console (those are [`crate::render`]'s, [`crate::system`]'s
//! and the sound's): mistakes of its own that a PC brings out, sizes it has for one screen only, and what the player's settings ask of it.
//!
//! All of it is of one build of the game. Every change compares the bytes it replaces first; one that does not fit stops the start, for then the
//! program is not the one these tables are of.
use std::sync::atomic::AtomicUsize;

use xiaohu_native_game::hooks::{Function, Hooks};

mod bare_vehicle;
mod bedside;
pub mod budget;
pub mod car_detail;
mod console_only;
pub mod crowds;
pub mod cutscene_bars;
pub mod finer;
pub mod effects;
mod fast_sim;
pub mod first_person;
mod full_pool;
mod instance_list;
pub(crate) mod jobs;
mod lock_loop;
pub mod map_cursor;
pub(crate) mod object_room;
mod one_shot;
pub(crate) mod order;
pub(crate) mod parts;
mod photos;
mod queue_turn;
pub mod rain;
mod rain_range;
mod ranges;
pub(crate) mod ray_ahead;
mod ray_scene;
mod record_guard;
mod record_room;
mod reflection_tiles;
mod requests;
pub mod shapes;
mod save_wait;
mod shared_shader;
mod small;
mod stale_job;
mod tables;
mod textures;
pub mod threads;
pub(crate) mod threads_async;
pub(crate) mod title_ends;
mod uploads;
pub mod view_angle;
mod wait_events;
mod weather;
mod weathers;
pub mod wide_interface;

pub use small::leave_out_levels;

/// Where the engine has its functions and data.
pub fn places() -> Result<&'static Hooks, String> {
    xiaohu_native_game::hooks::hooks(crate::title::BUILD).ok_or_else(|| "the engine: no table for this build of the game".into())
}

/// What a table must have for this build.
fn known<T>(entry: Option<T>, what: &str) -> Result<T, String> {
    entry.ok_or_else(|| format!("the engine: {what} is not in the table for this build"))
}

/// Puts `ours` before a function of the engine's, which can be called through `original` from then on.
///
/// # Safety
/// `f` is of the program mapped at `base`, of which nothing runs yet, and `ours` has the function's signature.
unsafe fn before(base: usize, f: &Function, ours: usize, original: &AtomicUsize, what: &str) -> Result<(), String> {
    // SAFETY: by contract; the bytes are compared.
    unsafe { xiaohu_native_loader::detour(base + f.rva, f.entry, f.rip_relative, ours, original) }.map_err(|e| format!("the engine: {what} at +{:#x}: {e}", f.rva))
}

/// Changes some bytes of the engine's code.
///
/// # Safety
/// `rva` is in the program mapped at `base`, and nobody runs that code now.
unsafe fn change(base: usize, rva: usize, old: &[u8], new: &[u8], what: &str) -> Result<(), String> {
    // SAFETY: by contract; the bytes are compared.
    unsafe { xiaohu_native_loader::patch(base + rva, old, new) }.map_err(|e| format!("the engine: {what} at +{rva:#x}: {e}"))
}

/// The same for what only keeps the engine from an error of its own, and on which nothing else of ours rests. Where a mod has changed the place already
/// (some mend the same errors), its change stays, and the game starts.
///
/// # Safety
/// As [`change`].
unsafe fn mend(base: usize, rva: usize, old: &[u8], new: &[u8], what: &str) -> Result<(), String> {
    // SAFETY: by contract; the bytes are compared.
    match unsafe { xiaohu_native_loader::patch(base + rva, old, new) } {
        Err(xiaohu_native_loader::DetourError::OtherCode(_)) => {
            tracing::warn!("the engine: {what}: something, a mod perhaps, has changed the place at +{rva:#x} before us; that stays, ours is left out");
            Ok(())
        }
        done => done.map_err(|e| format!("the engine: {what} at +{rva:#x}: {e}")),
    }
}

/// The calling thread's block of the program's thread-local data (nought: it has none).
pub(crate) fn thread_block() -> usize {
    let array: usize;
    // SAFETY: the thread's own pointer to its array of blocks.
    unsafe { std::arch::asm!("mov {}, gs:[0x58]", out(reg) array, options(nostack, readonly, preserves_flags)) };
    match xiaohu_native_loader::title_tls_index() {
        // SAFETY: the array has a place for every module with such data.
        Some(slot) if array != 0 => unsafe { ((array + slot as usize * 8) as *const usize).read() },
        _ => 0,
    }
}

/// Puts all of them in place.
///
/// # Safety
/// The program of this build ([`crate::title::BUILD`]) is mapped at `base` and nothing of it runs yet; the settings are loaded.
pub unsafe fn install(base: usize) -> Result<(), String> {
    let hooks = places()?;
    // SAFETY: by contract.
    unsafe {
        ranges::install(base, hooks)?;
        tables::install(base, hooks)?;
        textures::install(base)?;
        small::install(base, hooks)?;
        jobs::install(base)?;
        order::install(base, hooks)?;
        effects::install(base)?;
        first_person::install(base, hooks)?;
        view_angle::install(base)?;
        crowds::install(base, hooks)?;
        car_detail::install(base, hooks)?;
        rain_range::install(base, hooks)?;
        reflection_tiles::install(base, hooks)?;
        weathers::install(base)?;
        requests::install(base)?;
        uploads::install(base)?;
        object_room::install(base)?;
        shared_shader::install(base)?;
    }
    // (What saves the processor work and may be missing: none of it ends the start.)
    // SAFETY: by contract.
    unsafe {
        ray_scene::install(base);
        ray_ahead::install(base);
        lock_loop::install(base);
        queue_turn::install(base);
        one_shot::install(base);
        console_only::install(base);
    }
    cutscene_bars::install(base);
    // SAFETY: by contract.
    unsafe { finer::install(base) };
    // SAFETY: by contract.
    unsafe { photos::install(base) };
    // (Ends of the game players met, kept from happening.)
    record_guard::install(crate::title::BUILD, base);
    record_room::install(crate::title::BUILD, base);
    instance_list::install(crate::title::BUILD, base);
    // SAFETY: by contract.
    unsafe {
        wait_events::install(base);
        title_ends::install(base);
        stale_job::install(base);
        full_pool::install(base);
        bare_vehicle::install(base);
        save_wait::install(base);
    }
    // SAFETY: all engine sites are still idle. Abort startup on a partial installation.
    unsafe { fast_sim::install(base)? };
    // (These two only if they are asked for: `XIAOHU_NATIVE_WEATHER_FIX=1`, `XIAOHU_NATIVE_RAIN_FIX=1` or the setting.)
    weather::install(base);
    rain::install(base, weather::installed());
    tracing::info!("the engine: every change is in place");
    Ok(())
}
