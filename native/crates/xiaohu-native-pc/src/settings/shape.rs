//! How large a picture the engine makes, and how large the one is the window is for: `resolution`, `aspect_ratio` and `supersampling` together.
//! From Xiaohu Native's `picture.rs` and `supersample.rs` (GPL-3.0-or-later).
use xiaohu_native_game::settings::{SETTINGS, TITLE_SIZES, Target, size_of, title_lists};

type Size = (u32, u32);

/// The engine's largest picture on either console. With supersampling it makes this one or none: at sizes between a window's and this one Xiaohu Native's
/// players had it stop as it began (3200x1800, 2880x1620, 2400x1350).
const LARGEST: Size = (3840, 2160);
const LARGEST_ON_SMALL: Size = (2560, 1440);

/// Of these the row `aspect_ratio` makes one, by its place in the row: at 1080, 1440 and 2160 lines.
const RESHAPED: [(Size, [Option<Size>; 5]); 3] = [
    // (16:10, 21:9, 32:9, 4:3, 3:2.)
    ((1920, 1080), [Some((1920, 1200)), Some((2560, 1080)), Some((3840, 1080)), Some((1440, 1080)), None]),
    ((2560, 1440), [Some((2304, 1440)), Some((3440, 1440)), Some((5120, 1440)), Some((1920, 1440)), Some((2160, 1440))]),
    ((3840, 2160), [Some((3840, 2400)), Some((5120, 2160)), None, None, None]),
];

/// Whether the row can give this size another shape.
pub(crate) fn can_be_reshaped(size: Size) -> bool {
    RESHAPED.iter().any(|(of, _)| *of == size)
}

/// Whether both have one shape, to three parts in a hundred: a screen "of 21:9" is 2.33, 2.37, 2.39 or 2.4 times as wide as high.
fn alike(a: Size, b: Size) -> bool {
    let (x, y) = (u64::from(a.0) * u64::from(b.1), u64::from(b.0) * u64::from(a.1));
    x.max(y) * 100 <= x.min(y) * 103
}

/// The picture that fills the player's screen, where nobody chose a size or a shape. `size`: what is drawn otherwise, by the launcher's mode or the screen.
/// On a screen of 16:9 it stays as it is. On a wider one the picture has as many lines and is wider, on one less wide it is as wide and has more, as far
/// as there is such a size and the screen shows it; else it stays, between black bars. `most`: so many pixels on a small card.
pub(super) fn filling(size: Size, screen: Size, most: Option<u64>) -> Size {
    let pixels = |(w, h): Size| u64::from(w) * u64::from(h);
    if screen.0 == 0 || screen.1 == 0 || alike(size, screen) {
        return size;
    }
    let wider = u64::from(screen.0) * u64::from(size.1) > u64::from(size.0) * u64::from(screen.1);
    let all = SETTINGS.iter().filter(|s| matches!(s.target, Target::OutputSize { .. })).flat_map(|s| s.choices).map(|c| size_of(c.value));
    let fit = all
        .filter(|&of| alike(of, screen) && of.0 <= screen.0 && of.1 <= screen.1)
        .filter(|of| if wider { of.1 <= size.1 } else { of.0 <= size.0 })
        .filter(|&of| most.is_none_or(|most| pixels(of) <= most));
    fit.max_by_key(|&of| pixels(of)).unwrap_or(size)
}

/// The shape's name in the row, for a picture that is not 16:9.
pub(super) fn name(size: Size) -> Option<&'static str> {
    [("16:10", (16, 10)), ("21:9", (64, 27)), ("32:9", (32, 9)), ("4:3", (4, 3)), ("3:2", (3, 2))].into_iter().find(|&(_, of)| alike(size, of)).map(|(name, _)| name)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Shape {
    /// What the engine makes.
    pub(super) output: Size,
    /// What the window is for if that is smaller.
    pub(super) smaller: Option<Size>,
}

/// The picture for the size the player chose, another shape for it (0: none) and how much larger the engine is to make it. `small`: the engine has
/// the smaller console's settings. What was asked for and cannot be is said.
pub(super) fn shape(chosen: Size, aspect: usize, factor: f64, small: bool) -> (Shape, Option<String>) {
    let plain = |output| Shape { output, smaller: None };
    let row = aspect.checked_sub(1).filter(|&i| i < 5);
    let (size, mut why) = match (row, RESHAPED.iter().find(|(of, _)| *of == chosen)) {
        (None, _) => (chosen, None),
        (Some(i), Some((_, shapes))) => match shapes[i] {
            Some(size) => (size, None),
            None => (chosen, Some(format!("there is no picture of that aspect ratio at {}x{}", chosen.0, chosen.1))),
        },
        (Some(_), None) => (chosen, Some("the size that was chosen has a shape of its own, and another aspect ratio is there for 1920x1080, 2560x1440 and 3840x2160".to_owned())),
    };
    if factor <= 1.0 {
        return (plain(size), why);
    }
    let largest = if small { LARGEST_ON_SMALL } else { LARGEST };
    let (w, h) = size;
    if u64::from(w) * 9 != u64::from(h) * 16 {
        why = Some(format!("supersampling needs a picture of 16:9, not {w}x{h}"));
    } else if h >= largest.1 {
        why = Some(format!("supersampling: {w}x{h} is as large as the engine's pictures get"));
    } else if f64::from(h) * factor < f64::from(largest.1) {
        let needs = f64::from(largest.1) / f64::from(h);
        why = Some(format!("supersampling by {factor}: the engine makes no picture between {w}x{h} and {}x{}, which takes {needs:.2}", largest.0, largest.1));
    } else {
        return (Shape { output: largest, smaller: Some(size) }, why);
    }
    (plain(size), why)
}

/// The largest of the engine's own sizes that fits in.
pub(super) fn listed((w, h): Size) -> Size {
    if title_lists(w, h) {
        return (w, h);
    }
    let fits = TITLE_SIZES.iter().copied().filter(|&(lw, lh)| lw <= w && lh <= h);
    fits.max_by_key(|&(lw, lh)| u64::from(lw) * u64::from(lh)).unwrap_or((1280, 720))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_size_has_the_shape_and_the_factor_asked_for_if_that_can_be() {
        let at = |chosen, aspect, factor, small| {
            let (s, why) = shape(chosen, aspect, factor, small);
            (s.output, s.smaller, why.is_some())
        };
        assert_eq!(at((2560, 1440), 0, 0.0, false), ((2560, 1440), None, false));
        assert_eq!(at((3440, 1440), 0, 0.0, false), ((3440, 1440), None, false));
        assert_eq!(at((2560, 1440), 2, 0.0, false), ((3440, 1440), None, false));
        assert_eq!(at((2560, 1440), 5, 0.0, false), ((2160, 1440), None, false));
        assert_eq!(at((2560, 1440), 6, 0.0, false), ((2560, 1440), None, false));
        assert_eq!(at((1920, 1080), 2, 0.0, false), ((2560, 1080), None, false));
        assert_eq!(at((2560, 1440), 3, 0.0, true), ((5120, 1440), None, false));
        assert_eq!([1, 2, 3, 4, 5].map(|aspect| at((3840, 2160), aspect, 0.0, false).0), [(3840, 2400), (5120, 2160), (3840, 2160), (3840, 2160), (3840, 2160)]);
        // (A size with a shape of its own keeps it, and that is said.)
        assert_eq!(at((3840, 1600), 1, 0.0, false), ((3840, 1600), None, true));
        // Larger than the window: the engine's largest, or not at all.
        assert_eq!(at((2560, 1440), 0, 1.5, false), ((3840, 2160), Some((2560, 1440)), false));
        assert_eq!(at((2560, 1440), 0, 2.0, false), ((3840, 2160), Some((2560, 1440)), false));
        assert_eq!(at((2560, 1440), 0, 1.25, false), ((2560, 1440), None, true));
        assert_eq!(at((1920, 1080), 0, 2.0, false), ((3840, 2160), Some((1920, 1080)), false));
        assert_eq!(at((1920, 1080), 0, 1.5, true), ((2560, 1440), Some((1920, 1080)), false));
        assert_eq!(at((3840, 2160), 0, 2.0, false), ((3840, 2160), None, true));
        assert_eq!(at((2560, 1440), 1, 2.0, false), ((2304, 1440), None, true));
        assert_eq!([(2560, 1440), (3000, 1600), (800, 600)].map(listed), [(2560, 1440), (2560, 1440), (1280, 720)]);
    }

    #[test]
    fn the_picture_fills_the_screen_with_as_many_lines_as_the_mode_has() {
        let (small, large) = ((1920, 1080), (2560, 1440));
        for (screen, at_small, at_large) in [
            // 16:9: what the mode has.
            ((1920, 1080), small, large),
            ((2560, 1440), small, large),
            ((3840, 2160), small, large),
            ((1366, 768), small, large),
            // Wide ones.
            ((3440, 1440), (2560, 1080), (3440, 1440)),
            ((2560, 1080), (2560, 1080), (2560, 1080)),
            ((3840, 1600), (2560, 1080), (3440, 1440)),
            ((5120, 1440), (3840, 1080), (5120, 1440)),
            ((3840, 1080), (3840, 1080), (3840, 1080)),
            ((5120, 2160), (2560, 1080), (3440, 1440)),
            // Less wide ones.
            ((1920, 1200), (1920, 1200), (1920, 1200)),
            ((2560, 1600), (1920, 1200), (2560, 1600)),
            ((3840, 2400), (1920, 1200), (2560, 1600)),
            ((2880, 1920), small, (2160, 1440)),
            // No size of such a shape: it stays, between bars.
            ((1280, 1024), small, large),
            ((1440, 2560), small, large),
            ((0, 0), small, large),
        ] {
            assert_eq!([filling(small, screen, None), filling(large, screen, None)], [at_small, at_large], "{screen:?}");
        }
        assert_eq!(filling((3840, 2160), (5120, 2160), None), (5120, 2160));
        // On a small card up to 2560x1080, and between bars beyond.
        let most = Some(2560 * 1080);
        assert_eq!([(3440, 1440), (5120, 1440), (2560, 1600)].map(|screen| filling(small, screen, most)), [(2560, 1080), small, (1920, 1200)]);
    }

    #[test]
    fn a_shape_has_the_rows_name() {
        let of = [(1920, 1080), (3440, 1440), (2560, 1080), (3840, 1600), (5120, 1440), (3840, 1080), (1920, 1200), (2160, 1440), (1600, 1200), (3840, 1200)];
        assert_eq!(of.map(name), [None, Some("21:9"), Some("21:9"), Some("21:9"), Some("32:9"), Some("32:9"), Some("16:10"), Some("3:2"), Some("4:3"), None]);
    }
}
