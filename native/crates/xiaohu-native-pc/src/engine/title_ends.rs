//! Places where the title ends the game, or stands still for good, over something its own code does
//! not look at: `XIAOHU_NATIVE_TITLE_ENDS`. By default all of the guards are in; `0` leaves all of them
//! out, names with commas between them put only those in ([`GUARDS`]).
//!
//! Each was found and explained by other projects, from what their players met on PCs: more frames
//! a second than on the console, threads that lose their processor for a while, mods. Each place was
//! read again in the title's code here before it was written down. Every guard compares all the code
//! it goes by first and changes nothing when a byte differs. None changes what happens while the
//! title's own code goes well.

mod lost_entity;
mod missing_parts;
mod phase_ring;
mod vehicle_places;

use xiaohu_native_loader::DetourError;

const SWITCH: &str = "XIAOHU_NATIVE_TITLE_ENDS";

/// A place in the title and the code that stands there.
struct Site {
    at: usize,
    code: &'static [u8],
}

struct Guard {
    /// Its name in the switch and in the log.
    name: &'static str,
    /// What can happen without it.
    ends: &'static str,
    /// All the code it goes by.
    sites: &'static [Site],
    /// Puts it in the image at the address given.
    ///
    /// # Safety
    /// The image is mapped there for good, `sites` were just compared in it, and none of the title's
    /// code runs yet.
    place: unsafe fn(usize) -> Result<(), DetourError>,
}

const GUARDS: &[Guard] = &[
    vehicle_places::GUARD,
    lost_entity::GUARD,
    missing_parts::MODEL,
    missing_parts::INTERIOR,
    missing_parts::PAGE,
    missing_parts::CHILD,
    phase_ring::GUARD,
];

/// What `text` says as a switch word: on, off, or none of them (an empty one included).
fn on_off(text: &str) -> Option<bool> {
    let is = |words: [&str; 4]| words.iter().any(|word| text.trim().eq_ignore_ascii_case(word));
    if is(["1", "on", "true", "yes"]) {
        Some(true)
    } else {
        is(["0", "off", "false", "no"]).then_some(false)
    }
}

/// `text` without the spaces and the quotes around it, which some shells leave there.
fn bare(text: &str) -> &str {
    let text = text.trim();
    text.strip_prefix('"').and_then(|text| text.strip_suffix('"')).unwrap_or(text).trim()
}

/// Whether a guard with a switch of its own is left out by it: only an off word does that.
pub(super) fn left_out(switch: &str) -> bool {
    std::env::var(switch).is_ok_and(|value| on_off(bare(&value)) == Some(false))
}

/// Whether the guard `name` is asked for by the switch's value.
fn wanted(value: Option<&str>, name: &str) -> bool {
    let value = bare(value.unwrap_or_default());
    if value.is_empty() {
        return true;
    }
    match on_off(value) {
        Some(on) => on,
        None => value.split(',').any(|word| word.trim().eq_ignore_ascii_case(name)),
    }
}

/// The words of the switch's value that name no guard. For the log: a name written wrong does nothing, and a
/// run is wasted before anybody sees it.
fn unknown(value: &str) -> Vec<&str> {
    let value = bare(value);
    if on_off(value).is_some() {
        return Vec::new();
    }
    let known = |word: &str| GUARDS.iter().any(|guard| guard.name.eq_ignore_ascii_case(word));
    value.split(',').map(str::trim).filter(|word| !word.is_empty() && !known(word)).collect()
}

/// The first of `sites` whose code is another in the image at `base`.
///
/// # Safety
/// The image is mapped at `base` and holds every site.
unsafe fn other_code(base: usize, sites: &[Site]) -> Option<usize> {
    let is = |site: &Site| {
        let at = base.wrapping_add(site.at) as *const u8;
        // SAFETY: inside the image, by contract.
        unsafe { std::slice::from_raw_parts(at, site.code.len()) == site.code }
    };
    sites.iter().find(|site| !is(site)).map(|site| site.at)
}

/// Puts the guards asked for in. One line in the log for each.
///
/// # Safety
/// `base` is the mapped title image of the build known here ([`crate::title::BUILD`]), never unmapped; no title
/// thread runs yet.
pub(super) unsafe fn install(base: usize) {
    let value = std::env::var(SWITCH).ok();
    for word in value.as_deref().map(unknown).unwrap_or_default() {
        tracing::warn!("title ends: {SWITCH} names no guard \"{word}\"");
    }
    for guard in GUARDS {
        if !wanted(value.as_deref(), guard.name) {
            tracing::info!("title ends: {} is left as the title has it ({SWITCH})", guard.name);
            continue;
        }
        // SAFETY: inside the code of the retail image, by its hash.
        if let Some(at) = unsafe { other_code(base, guard.sites) } {
            tracing::warn!("title ends: {}: title+{at:#x} is not the code expected, left as it is", guard.name);
            continue;
        }
        // SAFETY: the sites were just compared; no title thread runs yet, by contract.
        match unsafe { (guard.place)(base) } {
            Ok(()) => tracing::info!("title ends: {} is guarded ({})", guard.name, guard.ends),
            Err(e) => tracing::warn!("title ends: {}: left as the title has it: {e}", guard.name),
        }
    }
}

/// Another picture is shown.
pub(crate) fn frame() {
    lost_entity::tell();
}

/// `jmp` to `address`, wherever it stands: no register and no flag is touched.
fn jump_to(address: usize) -> [u8; 14] {
    let mut code = [0xFF, 0x25, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    code[6..].copy_from_slice(&(address as u64).to_le_bytes());
    code
}

/// Whether the `times`-th time is said in the log: the 1st, 2nd, 4th, 8th...
fn said(times: u64) -> bool {
    times.is_power_of_two()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_guard_is_left_out_only_when_that_is_asked_for() {
        for unsaid in [None, Some(""), Some(" ")] {
            assert!(GUARDS.iter().all(|guard| wanted(unsaid, guard.name)), "{unsaid:?}");
        }
        for off in [Some("0"), Some(" off "), Some("something"), Some("\"0\"")] {
            assert!(GUARDS.iter().all(|guard| !wanted(off, guard.name)), "{off:?}");
        }
        for on in ["1", "on", " YES ", "\"1\""] {
            assert!(GUARDS.iter().all(|guard| wanted(Some(on), guard.name)), "{on:?}");
        }
        for guard in GUARDS {
            let one = format!("nothing, {} ", guard.name.to_uppercase());
            for other in GUARDS {
                assert_eq!(wanted(Some(&one), other.name), other.name == guard.name);
            }
            assert_eq!(unknown(&one), ["nothing"]);
        }
        assert!(unknown("1").is_empty() && unknown("").is_empty());
    }

    #[test]
    fn the_names_differ_and_are_words_of_the_switch() {
        for (n, guard) in GUARDS.iter().enumerate() {
            assert!(!guard.name.contains([',', ' ', '"']) && !guard.sites.is_empty());
            assert!(GUARDS[..n].iter().all(|other| other.name != guard.name));
        }
    }

    #[test]
    fn one_other_byte_leaves_the_title_alone() {
        static SITES: [Site; 2] = [Site { at: 2, code: &[7, 8] }, Site { at: 9, code: &[5] }];
        let mut image = [0u8; 16];
        image[2..4].copy_from_slice(&[7, 8]);
        image[9] = 5;
        // SAFETY: this test's own memory, which holds both.
        let other = |image: &[u8; 16]| unsafe { other_code(image.as_ptr() as usize, &SITES) };
        assert_eq!(other(&image), None);
        image[9] = 6;
        assert_eq!(other(&image), Some(9));
        image[3] = 0;
        assert_eq!(other(&image), Some(2));
    }

    /// A piece of the title's address space, for tests that run the title's own instructions with a
    /// guard in them.
    #[cfg(windows)]
    pub(super) struct Image {
        pub(super) base: usize,
        pages: usize,
    }

    #[cfg(windows)]
    impl Image {
        /// `sites` and `more` at their places, from the first to the last; `int3` between them.
        pub(super) fn of(sites: &[Site], more: &[(usize, &[u8])]) -> Self {
            use windows_sys::Win32::System::Memory::{
                MEM_COMMIT, MEM_RESERVE, PAGE_EXECUTE_READWRITE, VirtualAlloc,
            };
            let places: Vec<(usize, &[u8])> =
                sites.iter().map(|s| (s.at, s.code)).chain(more.iter().copied()).collect();
            let first = places.iter().map(|p| p.0).min().unwrap() & !0xFFFF;
            let end = places.iter().map(|p| p.0 + p.1.len()).max().unwrap();
            let len = end - first;
            // SAFETY: new memory for this test.
            let pages = unsafe {
                VirtualAlloc(std::ptr::null(), len, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE)
            } as usize;
            assert_ne!(pages, 0);
            // SAFETY: the memory just taken.
            unsafe { std::ptr::write_bytes(pages as *mut u8, 0xCC, len) };
            for &(at, code) in &places {
                // SAFETY: inside the memory just taken.
                unsafe {
                    std::ptr::copy_nonoverlapping(code.as_ptr(), (pages + at - first) as *mut u8, code.len());
                }
            }
            Self { base: pages.wrapping_sub(first), pages }
        }

        /// The address of the title's `at`.
        pub(super) fn at(&self, at: usize) -> usize {
            self.base.wrapping_add(at)
        }
    }

    #[cfg(windows)]
    impl Drop for Image {
        fn drop(&mut self) {
            use windows_sys::Win32::System::Memory::{MEM_RELEASE, VirtualFree};
            // SAFETY: taken in `of`; the test is through with it.
            unsafe { VirtualFree(self.pages as *mut _, 0, MEM_RELEASE) };
        }
    }
}
