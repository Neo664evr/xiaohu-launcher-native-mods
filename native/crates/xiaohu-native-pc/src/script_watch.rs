//! Two small things done with the game's own script functions, after each of its script updates ([`crate::scripthook`]): whether a cutscene plays,
//! which frame generation asks, and the game's controls that keys hold ([`xiaohu_native_input::Host`]). Nothing here changes how the game plays.
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use crate::scripthook::{self, Native};

const PLAYER_PED_ID: Native = Native { rva: 0x450_4480, hash: 0x6471_f11f_f69d_8a77 };
const SET_CONTROL_VALUE_NEXT_FRAME: Native = Native { rva: 0x4bd_5e70, hash: 0x045c_4fa1_175d_a798 };
const IS_CUTSCENE_PLAYING: Native = Native { rva: 0x4bf_56c0, hash: 0x5729_0336_25ed_a6f2 };

/// Whether the functions are the ones known.
static CONTROLS: AtomicBool = AtomicBool::new(false);
static CUTSCENES: AtomicBool = AtomicBool::new(false);

/// After [`scripthook::install`].
pub(crate) fn install() {
    CONTROLS.store(scripthook::check(&[SET_CONTROL_VALUE_NEXT_FRAME]), Ordering::Relaxed);
    CUTSCENES.store(scripthook::check(&[PLAYER_PED_ID, IS_CUTSCENE_PLAYING]), Ordering::Relaxed);
    let (controls, cutscenes) = (CONTROLS.load(Ordering::Relaxed), CUTSCENES.load(Ordering::Relaxed));
    if !(controls && cutscenes) {
        tracing::warn!("script functions: keys work the game's controls: {controls}; cutscenes are known: {cutscenes}");
    }
    if controls || cutscenes {
        scripthook::each_update(turn);
    }
}

fn turn() {
    cutscene_poll();
    held_controls_turn();
}

/// Calls `n`, which was found to be the one known.
fn call(n: Native, args: &[u64]) -> [u64; 4] {
    // SAFETY: only from `turn`, on the script thread after its update, and the function's hash matched in `install`.
    unsafe { scripthook::call(n, args) }
}

// ---- Cutscenes ---------------------------------------------------------------------------------------------------------------------------

/// Somebody wants to know when a cutscene plays, and whether one does.
static WATCHED: AtomicBool = AtomicBool::new(false);
static PLAYS: AtomicBool = AtomicBool::new(false);

/// Whether a cutscene plays, looked up four times a second from the first time anybody asks.
pub(crate) fn cutscene_plays() -> bool {
    WATCHED.store(true, Ordering::Relaxed);
    PLAYS.load(Ordering::Relaxed)
}

/// Of the script that runs: its number, and what the title keeps of a number.
const SCRIPT_NUMBER: (usize, &str) = (0x4f6_1f00, "65 48 8B 04 25 58 00 00 00 48 8B 00 48 8B 90 78 14 00 00 31 C0 48 85 D2 75 03 89 01 C3");
const SCRIPT_OF: (usize, &str) = (0x4f6_1f30, "56 48 83 EC 20 85 C9 75 08 31 C0 48 83 C4 20");
/// The title's cutscene question, whose beginning asks the two above and reads through what they give without a look.
const CUTSCENE_ASKED: (usize, &str) =
    (0x1d7_b380, "41 57 41 56 56 57 55 53 48 83 EC 68 48 83 3D 4C 17 C7 08 00 B0 01 0F 85 3B 5A 00 00 48 8D 74 24 64 48 89 F1 E8 57 6B 1E 03 8B 0E E8 80 6B 1E 03 8B 88 48 02 00 00");
/// Where it finds a cutscene without them, if there is one.
const CUTSCENE_THERE: usize = 0xa9e_cae0;

/// Reads `T` from the title's memory; `None` when it can't be read.
fn read<T: Copy + Default>(at: usize) -> Option<T> {
    if at < 0x10000 {
        return None;
    }
    let (mut value, mut got) = (T::default(), 0usize);
    // SAFETY: a read of our own process; a bad address only fails.
    let ok = unsafe {
        windows_sys::Win32::System::Diagnostics::Debug::ReadProcessMemory(
            windows_sys::Win32::System::Threading::GetCurrentProcess(),
            at as *const _,
            (&raw mut value).cast(),
            size_of::<T>(),
            &mut got,
        )
    };
    (ok != 0 && got == size_of::<T>()).then_some(value)
}

/// Whether the image has `pattern` (hex bytes) at `rva`.
fn code_at(rva: usize, pattern: &str) -> bool {
    let base = scripthook::base();
    let is = |(i, byte): (usize, &str)| u8::from_str_radix(byte, 16).is_ok_and(|wanted| read::<u8>(base + rva + i) == Some(wanted));
    base != 0 && pattern.split_whitespace().enumerate().all(is)
}

/// Whether the title's cutscene question can be asked now, on the script thread: while the world loads the title keeps nothing of the script
/// that runs, and the question reads through nought.
fn cutscene_can_be_asked() -> bool {
    static FITS: OnceLock<bool> = OnceLock::new();
    if !FITS.get_or_init(|| [SCRIPT_NUMBER, SCRIPT_OF, CUTSCENE_ASKED].iter().all(|&(rva, code)| code_at(rva, code))) {
        return false;
    }
    let base = scripthook::base();
    if read::<u64>(base + CUTSCENE_THERE).is_some_and(|there| there != 0) {
        return true;
    }
    // SAFETY: the title's functions, seen above to be these; the thread is the one it asks them on itself.
    unsafe {
        let number: extern "win64" fn(*mut u32) = std::mem::transmute(base + SCRIPT_NUMBER.0);
        let of: extern "win64" fn(u32) -> usize = std::mem::transmute(base + SCRIPT_OF.0);
        let mut script = 0u32;
        number(&mut script);
        of(script) != 0
    }
}

/// The look, on the script thread, as `call` needs.
fn cutscene_poll() {
    if !WATCHED.load(Ordering::Relaxed) || !CUTSCENES.load(Ordering::Relaxed) {
        return;
    }
    static LAST: Mutex<Option<Instant>> = Mutex::new(None);
    let now = Instant::now();
    {
        let mut last = LAST.lock().unwrap_or_else(PoisonError::into_inner);
        if last.is_some_and(|at| now.duration_since(at) < Duration::from_millis(250)) {
            return;
        }
        *last = Some(now);
    }
    // (Before the world is there the title's function reads through a pointer it does not have yet, and the game ends.)
    let there = crate::render::frames::world_drawn() && call(PLAYER_PED_ID, &[])[..2] != [0, 0];
    PLAYS.store(there && cutscene_can_be_asked() && call(IS_CUTSCENE_PLAYING, &[])[0] & 0xff != 0, Ordering::Relaxed);
}

// ---- Controls that keys hold -------------------------------------------------------------------------------------------------------------

/// The input poll's latest list of the game's controls that keys hold, and when it wrote it.
static HELD: Mutex<(Vec<u32>, Option<Instant>)> = Mutex::new((Vec::new(), None));
/// A list older than this is a poll that stopped (the mouse let go, the menu open): dropped.
const STALE: Duration = Duration::from_millis(100);

/// Whether keys can work the game's controls (the script update hooked, its control function found).
pub(crate) fn controls_ready() -> bool {
    CONTROLS.load(Ordering::Relaxed)
}

/// From the input poll: the controls keys hold now (empty: none).
pub(crate) fn hold_controls(controls: &[u32]) {
    let mut held = HELD.lock().unwrap_or_else(PoisonError::into_inner);
    if controls.is_empty() && held.0.is_empty() {
        return;
    }
    held.0.clear();
    held.0.extend_from_slice(controls);
    held.1 = Some(Instant::now());
}

/// The controls to hold at `now`: none once the poll's list is stale.
fn controls_to_hold(held: &(Vec<u32>, Option<Instant>), now: Instant) -> &[u32] {
    match held.1 {
        Some(at) if now.duration_since(at) < STALE => &held.0,
        _ => &[],
    }
}

/// Holds each control a key holds for the next frame (on the script thread).
fn held_controls_turn() {
    if !controls_ready() {
        return;
    }
    let held = HELD.lock().unwrap_or_else(PoisonError::into_inner);
    for &control in controls_to_hold(&held, Instant::now()) {
        call(SET_CONTROL_VALUE_NEXT_FRAME, &[0, u64::from(control), u64::from(1.0f32.to_bits())]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn held_controls_drop_once_the_poll_stops() {
        let now = Instant::now();
        let held = (vec![0x63a0_d258], Some(now));
        assert_eq!(controls_to_hold(&held, now + Duration::from_millis(20)), &[0x63a0_d258]);
        assert!(controls_to_hold(&held, now + STALE).is_empty());
        assert!(controls_to_hold(&(vec![1], None), now).is_empty());
    }

    #[test]
    fn nothing_is_called_before_its_function_is_found() {
        assert!(!controls_ready() && !cutscene_plays());
        turn();
        assert!(!cutscene_plays());
    }
}
