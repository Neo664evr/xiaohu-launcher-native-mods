//! How full everything is of which there is only so much: one line of the log a minute ("limits: "), and a warning for what is nearly full.
//!
//! A long game ends at the first of these that fills, and minutes before that nothing shows it. So the line has them all with how many there are: each as
//! `name now/there are (most)`, behind that the counts of what happens when one is full. They are for whoever compares the lines of a run: what climbs from
//! one to the next without end will fill.
use std::fmt::Write;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// So often the line comes.
const OFTEN: Duration = Duration::from_secs(60);

/// One thing of which there are `of`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Limit {
    pub(super) name: &'static str,
    pub(super) now: u64,
    pub(super) most: u64,
    pub(super) of: u64,
    /// From so many on it is worth a warning.
    pub(super) near: u64,
}

impl Limit {
    /// `most`: the most there were at a time. Eight of ten are near the end.
    pub(super) fn new(name: &'static str, now: u64, most: u64, of: u64) -> Limit {
        Limit { name, now, most: most.max(now), of, near: (of / 10 * 8).max(1) }
    }

    /// One that is full as a rule, and does no harm so.
    pub(super) fn may_be_full(self) -> Limit {
        Limit { near: u64::MAX, ..self }
    }

    /// One of which nearly all are taken as a rule: only the last one counts.
    pub(super) fn to_the_last(self) -> Limit {
        Limit { near: self.of.max(1), ..self }
    }
}

/// Whether a minute has passed since it last said so (the first time: since it was first asked).
pub(super) fn due(now: Instant) -> bool {
    static SINCE: Mutex<Option<Instant>> = Mutex::new(None);
    passed(&mut SINCE.lock().unwrap_or_else(|e| e.into_inner()), now)
}

fn passed(since: &mut Option<Instant>, now: Instant) -> bool {
    let began = *since.get_or_insert(now);
    let over = now.saturating_duration_since(began) >= OFTEN;
    if over {
        *since = Some(now);
    }
    over
}

/// The line; and what is near its end now, for the warning (none: nothing is).
pub(super) fn lines(all: &[Limit], counts: &[(&'static str, u64)]) -> (String, Option<String>) {
    let mut line = String::from("limits:");
    let mut near = String::new();
    for l in all {
        let _ = write!(line, " {} {}/{} ({});", l.name, l.now, l.of, l.most);
        if l.now >= l.near {
            let _ = write!(near, "{}{} {} of {}", if near.is_empty() { "limits: nearly full: " } else { ", " }, l.name, l.now, l.of);
        }
    }
    line.push_str(" counts:");
    for (n, (name, count)) in counts.iter().enumerate() {
        let _ = write!(line, "{} {name} {count}", if n == 0 { "" } else { "," });
    }
    (line, (!near.is_empty()).then_some(near))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_has_each_with_its_limit_and_warns_of_the_nearly_full() {
        let all = [Limit::new("a", 5, 7, 100), Limit::new("b", 80, 3, 100), Limit::new("c", 100, 100, 100).may_be_full(), Limit::new("d", 99, 99, 100).to_the_last()];
        let (line, near) = lines(&all, &[("lost", 2), ("waited", 0)]);
        assert_eq!(line, "limits: a 5/100 (7); b 80/100 (80); c 100/100 (100); d 99/100 (99); counts: lost 2, waited 0");
        assert_eq!(near.as_deref(), Some("limits: nearly full: b 80 of 100"));
        let (_, near) = lines(&[all[1], Limit::new("d", 100, 0, 100).to_the_last()], &[]);
        assert_eq!(near.as_deref(), Some("limits: nearly full: b 80 of 100, d 100 of 100"));
        // What is not there yet is not full.
        assert_eq!(lines(&[Limit::new("none", 0, 0, 0), Limit::new("none", 0, 0, 0).to_the_last()], &[]).1, None);
    }

    #[test]
    fn it_comes_once_a_minute() {
        let (began, mut since) = (Instant::now(), None);
        let at = [0, 59, 60, 61, 119, 120, 400, 401].map(|s| passed(&mut since, began + Duration::from_secs(s)));
        assert_eq!(at, [false, false, true, false, false, true, true, false]);
    }
}
