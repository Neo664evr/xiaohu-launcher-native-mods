//! Shift pressed five times (sprinting), the right Shift held down, or Num Lock held down opens the window of Windows' Sticky Keys, Filter Keys or
//! Toggle Keys and takes the game off the screen. The three *shortcuts* are set aside while the game's window is in front, and put back when it is
//! left or the game ends. A feature the player uses stays on as it is, and what the player's profile keeps is never written: what a session that was
//! ended from outside could not put back is mended by the next one, or by signing out. (From Classic's `modules/front.rs`, GPL-3.0-or-later.)
//!
//! `XIAOHU_NATIVE_ACCESS_KEYS_GUARD=0`: left to Windows.
use std::sync::atomic::{AtomicBool, Ordering::*};
use std::sync::{Mutex, Once, OnceLock, TryLockError};

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_SZ, RegGetValueW};
use windows_sys::Win32::UI::WindowsAndMessaging as wm;
use windows_sys::core::w;

use super::tasks::lock;

/// The largest of the three structures (`FILTERKEYS`), in words: its size, its flags, and what else it has.
type Settings = [u32; 6];

/// `*KF_*ON`: the player uses the feature.
const IN_USE: u32 = 0x1;
/// `*KF_HOTKEYACTIVE`: the shortcut works.
const SHORTCUT: u32 = 0x4;
/// `*KF_CONFIRMHOTKEY`: the shortcut asks before it turns the feature on.
const SHORTCUT_ASKS: u32 = 0x8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Feature {
    Sticky,
    Toggle,
    Filter,
}

const FEATURES: [Feature; 3] = [Feature::Sticky, Feature::Toggle, Feature::Filter];

impl Feature {
    /// The size of its structure.
    fn bytes(self) -> u32 {
        match self {
            Feature::Sticky | Feature::Toggle => 8,
            Feature::Filter => 24,
        }
    }
}

/// The keyboard features of this session of Windows.
trait Keyboard {
    fn read(&self, feature: Feature) -> Option<Settings>;
    fn write(&self, feature: Feature, settings: Settings) -> bool;
    /// The flags the player's profile keeps, which a session starts with.
    fn saved_flags(&self, feature: Feature) -> Option<u32>;
}

fn without_shortcut(mut settings: Settings) -> Settings {
    settings[1] &= !(SHORTCUT | SHORTCUT_ASKS);
    settings
}

/// What is to be put back once the window is left (nothing: the feature is left alone). A session without the shortcut whose saved flags have it, and
/// differ in nothing else, is what a game that was ended from outside left behind: the saved flags are put back then.
fn to_put_back(now: Settings, saved: Option<u32>) -> Option<Settings> {
    if now[1] & IN_USE != 0 {
        return None;
    }
    if now[1] & SHORTCUT != 0 {
        return Some(now);
    }
    let saved = saved.filter(|&flags| flags & SHORTCUT != 0 && flags & !(SHORTCUT | SHORTCUT_ASKS) == now[1])?;
    let mut before = now;
    before[1] = saved;
    Some(before)
}

/// What is put back once the window is left.
struct Front {
    held: [Option<Settings>; 3],
}

impl Front {
    /// The window came to the front. True if a shortcut waits from now on.
    fn came(&mut self, keyboard: &impl Keyboard) -> bool {
        let mut any = false;
        for (feature, held) in FEATURES.into_iter().zip(&mut self.held) {
            if held.is_some() {
                continue;
            }
            let Some(now) = keyboard.read(feature) else { continue };
            let Some(before) = to_put_back(now, keyboard.saved_flags(feature)) else { continue };
            let quiet = without_shortcut(now);
            if quiet == now || keyboard.write(feature, quiet) {
                *held = Some(before);
                any = true;
            }
        }
        any
    }

    /// Puts back what was set aside, unless the player changed the feature in the meantime.
    fn left(&mut self, keyboard: &impl Keyboard) {
        for (feature, held) in FEATURES.into_iter().zip(&mut self.held) {
            let Some(before) = held.take() else { continue };
            if keyboard.read(feature) == Some(without_shortcut(before)) {
                keyboard.write(feature, before);
            }
        }
    }
}

static FRONT: Mutex<Front> = Mutex::new(Front { held: [None; 3] });
/// The game ends: nothing is set aside any more.
static OVER: AtomicBool = AtomicBool::new(false);

fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    // (The tests of the window leave the keyboard of the PC they run on alone.)
    !cfg!(test)
        && *ON.get_or_init(|| {
            let asked = std::env::var("XIAOHU_NATIVE_ACCESS_KEYS_GUARD").unwrap_or_default();
            !matches!(asked.trim().to_ascii_lowercase().as_str(), "0" | "off" | "false" | "no")
        })
}

/// This session of Windows.
struct Windows;

impl Keyboard for Windows {
    fn read(&self, feature: Feature) -> Option<Settings> {
        let ask = match feature {
            Feature::Sticky => wm::SPI_GETSTICKYKEYS,
            Feature::Toggle => wm::SPI_GETTOGGLEKEYS,
            Feature::Filter => wm::SPI_GETFILTERKEYS,
        };
        let mut settings: Settings = [0; 6];
        settings[0] = feature.bytes();
        // SAFETY: the structure is words only, its first one is its size, and the room is that of the largest one.
        let done = unsafe { wm::SystemParametersInfoW(ask, feature.bytes(), settings.as_mut_ptr().cast(), 0) };
        (done != 0).then_some(settings)
    }

    fn write(&self, feature: Feature, mut settings: Settings) -> bool {
        let set = match feature {
            Feature::Sticky => wm::SPI_SETSTICKYKEYS,
            Feature::Toggle => wm::SPI_SETTOGGLEKEYS,
            Feature::Filter => wm::SPI_SETFILTERKEYS,
        };
        // SAFETY: as in `read`; the last 0: for this session of Windows only, nothing is saved.
        unsafe { wm::SystemParametersInfoW(set, feature.bytes(), settings.as_mut_ptr().cast(), 0) != 0 }
    }

    fn saved_flags(&self, feature: Feature) -> Option<u32> {
        let key = match feature {
            Feature::Sticky => w!("Control Panel\\Accessibility\\StickyKeys"),
            Feature::Toggle => w!("Control Panel\\Accessibility\\ToggleKeys"),
            Feature::Filter => w!("Control Panel\\Accessibility\\Keyboard Response"),
        };
        let mut text = [0u16; 16];
        let mut bytes = size_of_val(&text) as u32;
        // SAFETY: it writes at most so many bytes, a nought at the end included.
        let failed = unsafe {
            RegGetValueW(HKEY_CURRENT_USER, key, w!("Flags"), RRF_RT_REG_SZ, std::ptr::null_mut(), text.as_mut_ptr().cast(), &mut bytes)
        };
        if failed != 0 {
            return None;
        }
        let end = text.iter().position(|&c| c == 0).unwrap_or(text.len());
        String::from_utf16_lossy(&text[..end]).trim().parse().ok()
    }
}

/// What a message says about the window that got it: it came to the front, or was left.
fn says(message: u32, wparam: usize) -> Option<bool> {
    match message {
        // (The high word: the window is put away, whatever the low one says.)
        wm::WM_ACTIVATE => Some(wparam & 0xFFFF != 0 && (wparam >> 16) & 0xFFFF == 0),
        wm::WM_SETFOCUS => Some(true),
        wm::WM_NCDESTROY => Some(false),
        _ => None,
    }
}

/// A message of the game's window.
pub(super) fn message(window: HWND, message: u32, wparam: usize) {
    match says(message, wparam) {
        Some(true) if on() => came(window),
        Some(false) if on() => lock(&FRONT).left(&Windows),
        _ => {}
    }
}

/// The game's window may be in front: also to be said once it is made, for its first messages come before anybody here sees any.
pub(super) fn came(window: HWND) {
    // SAFETY: a plain question.
    if !on() || OVER.load(Acquire) || window != unsafe { wm::GetForegroundWindow() } {
        return;
    }
    if lock(&FRONT).came(&Windows) {
        static SAID: Once = Once::new();
        SAID.call_once(|| {
            tracing::info!("window: Windows' shortcuts for Sticky Keys (Shift five times), Filter Keys and Toggle Keys wait while the game is in front (XIAOHU_NATIVE_ACCESS_KEYS_GUARD=0: left to Windows)");
        });
    }
}

/// The game ends, by a crash too: the shortcuts are back. It waits for nobody.
pub(super) fn ends() {
    OVER.store(true, Release);
    let mut front = match FRONT.try_lock() {
        Ok(front) => front,
        Err(TryLockError::Poisoned(front)) => front.into_inner(),
        Err(TryLockError::WouldBlock) => return,
    };
    front.left(&Windows);
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};

    use super::*;

    /// Windows 11 as it is installed: all three shortcuts work, none of the features is on.
    const NEW: [u32; 3] = [510, 62, 126];
    const QUIET: [u32; 3] = [498, 50, 114];

    struct Pc {
        now: RefCell<[Settings; 3]>,
        saved: [u32; 3],
        writes: Cell<u32>,
        refuses: bool,
    }

    fn a_pc(flags: [u32; 3], saved: [u32; 3]) -> (Pc, Front) {
        let now = [[8, flags[0], 0, 0, 0, 0], [8, flags[1], 0, 0, 0, 0], [24, flags[2], 1000, 1000, 500, 0]];
        (Pc { now: RefCell::new(now), saved, writes: Cell::new(0), refuses: false }, Front { held: [None; 3] })
    }

    impl Pc {
        fn flags(&self) -> [u32; 3] {
            self.now.borrow().map(|settings| settings[1])
        }
    }

    impl Keyboard for Pc {
        fn read(&self, feature: Feature) -> Option<Settings> {
            Some(self.now.borrow()[feature as usize])
        }

        fn write(&self, feature: Feature, settings: Settings) -> bool {
            if !self.refuses {
                self.writes.set(self.writes.get() + 1);
                self.now.borrow_mut()[feature as usize] = settings;
            }
            !self.refuses
        }

        fn saved_flags(&self, feature: Feature) -> Option<u32> {
            Some(self.saved[feature as usize])
        }
    }

    #[test]
    fn the_shortcuts_wait_in_front_and_are_back_behind() {
        let (pc, mut front) = a_pc(NEW, NEW);
        let before = *pc.now.borrow();
        assert!(front.came(&pc));
        assert_eq!(pc.flags(), QUIET);
        assert_eq!(pc.now.borrow()[2][2..], before[2][2..], "the times of Filter Keys stay");
        assert!(!front.came(&pc), "told twice: activated, then given the focus");
        front.left(&pc);
        assert_eq!(*pc.now.borrow(), before);
        front.left(&pc);
        assert_eq!(pc.writes.get(), 6);
    }

    #[test]
    fn a_feature_in_use_and_a_shortcut_turned_off_stay_as_they_are() {
        let flags = [510 | IN_USE, 50, 126 | IN_USE];
        let (pc, mut front) = a_pc(flags, flags);
        assert!(!front.came(&pc));
        front.left(&pc);
        assert_eq!((pc.flags(), pc.writes.get()), (flags, 0));
    }

    #[test]
    fn what_the_player_changes_meanwhile_stays() {
        let (pc, mut front) = a_pc(NEW, NEW);
        front.came(&pc);
        pc.now.borrow_mut()[0][1] = QUIET[0] | IN_USE;
        front.left(&pc);
        assert_eq!(pc.flags(), [QUIET[0] | IN_USE, NEW[1], NEW[2]]);
    }

    #[test]
    fn what_a_killed_session_left_behind_is_mended_by_the_next() {
        let (pc, mut front) = a_pc(QUIET, NEW);
        front.came(&pc);
        assert_eq!((pc.flags(), pc.writes.get()), (QUIET, 0));
        front.left(&pc);
        assert_eq!(pc.flags(), NEW);
        let now = [8, QUIET[0], 0, 0, 0, 0];
        assert_eq!(to_put_back(now, Some(NEW[0] & !0x10)), None, "more than the shortcut differs: not ours");
        assert_eq!(to_put_back(now, None), None);
    }

    #[test]
    fn a_refusal_of_windows_holds_nothing() {
        let (mut pc, mut front) = a_pc(NEW, NEW);
        pc.refuses = true;
        assert!(!front.came(&pc));
        assert_eq!(front.held, [None; 3]);
    }

    #[test]
    fn the_messages_that_count() {
        assert_eq!([says(wm::WM_ACTIVATE, 1), says(wm::WM_ACTIVATE, 2), says(wm::WM_SETFOCUS, 0)], [Some(true); 3]);
        assert_eq!([says(wm::WM_ACTIVATE, 0), says(wm::WM_ACTIVATE, 0x1_0001), says(wm::WM_NCDESTROY, 0)], [Some(false); 3]);
        assert_eq!(says(wm::WM_KEYDOWN, 0x10), None);
    }

    #[test]
    fn windows_answers_for_all_three_with_the_sizes_asked() {
        for feature in FEATURES {
            let settings = Windows.read(feature).expect("an answer");
            assert_eq!(settings[0], feature.bytes(), "{feature:?}");
        }
    }
}
