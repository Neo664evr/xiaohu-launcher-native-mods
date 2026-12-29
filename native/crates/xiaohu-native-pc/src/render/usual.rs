//! What runs of the game usually draw with (`docs/PC_RENDER.md`, "Pipelines before play").
//!
//! A start makes what this PC drew with before ([`super::ahead`]). What a run draws with for the first time comes from disk in the middle of play: two
//! walks through the city met 1,100 such pipelines, and all but two of their 45 frames of 35 ms and more stood still for one of them, up to 146 ms.
//! But other runs have been there before. So this program carries what those drew with, with the engine's descriptions: [`LIST`], in the form of
//! [`super::ahead::Drawn`]'s file, first what most of them have. A start makes that too, and the step before play compiles it first
//! ([`super::prepare`]), also on a PC that has no list of the engine's pipelines yet.
//!
//! The list has hashes of the game's programs and the states they draw with, in the one form `xiaohu-native pipeline-list --carry` has; nothing of the
//! programs themselves and nothing of anybody's PC. `XIAOHU_NATIVE_USUAL_LIST=0`: there is none.
use std::collections::HashSet;
use std::sync::OnceLock;

use super::ahead::{self, Wanted, name_of};
use super::compiled::Name;
use crate::system::ram::Ram;

const LIST: &[u8] = include_bytes!("usual.bin");

/// Of the PC's memory so much stays free for the game, and so much a pipeline takes at the most.
const FREE: u64 = 8 << 30;
const EACH: u64 = 512 << 10;
/// So many are made with less free than that, from so many bytes on: play draws with the first of them in any case, and has their memory then, a third of a
/// megabyte each. (A run as on a new player's PC, 12-28: 2,736 drawn with in its first two minutes. In the order the runs before it give, the first 2,560 of
/// the list have 2,543 of those, so 17 would have been made for nothing. All of these runs were in the city.)
const LEAST: [(u64, usize); 4] = [(8 << 30, 3072), (6 << 30, 2560), (4 << 30, 1024), (0, 256)];

fn all() -> &'static [Wanted] {
    static ALL: OnceLock<Vec<Wanted>> = OnceLock::new();
    ALL.get_or_init(|| if crate::system::ram::on("XIAOHU_NATIVE_USUAL_LIST") { ahead::of_file(LIST) } else { Vec::new() })
}

/// Another number for another list. (A start that has none is another one, too.)
pub(super) fn key() -> u64 {
    static KEY: OnceLock<u64> = OnceLock::new();
    *KEY.get_or_init(|| if all().is_empty() { 0 } else { ahead::sum(LIST) })
}

/// Those of the list that are not among `before`, in its order.
pub(super) fn wanted(before: &[Wanted]) -> Vec<Wanted> {
    others(all(), before)
}

fn others(all: &[Wanted], before: &[Wanted]) -> Vec<Wanted> {
    let had: HashSet<Name> = before.iter().map(|(of, quad)| name_of(of, *quad)).collect();
    all.iter().filter(|(of, quad)| !had.contains(&name_of(of, *quad))).cloned().collect()
}

/// How many more than what this PC drew with itself there is room for, with this much memory. (None: Windows does not say.)
pub(super) fn room(ram: Option<Ram>) -> usize {
    // (Memory that is free is of no use where Windows can promise no more of it.)
    let free = ram.map_or(0, |ram| ram.free.min(ram.promise));
    let least = LEAST.iter().find(|(from, _)| free >= *from).map_or(0, |(_, least)| *least);
    ((free.saturating_sub(FREE) / EACH) as usize).max(least)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::ahead::tests::{compute, of, pair};

    #[test]
    fn what_this_pc_did_not_draw_with_itself_comes_in_the_lists_order() {
        let list = [(compute(8), false), (pair(1, 2), true), (pair(1, 2), false), (compute(7), false)].map(|(w, quad)| (of(&w), quad));
        let hashes = |all: Vec<Wanted>| all.iter().map(|(p, quad)| (p.compute.or(p.vertex).unwrap(), *quad)).collect::<Vec<_>>();
        assert_eq!(hashes(others(&list, &[])), [(8, false), (1, true), (1, false), (7, false)]);
        // (One of them only in the other form.)
        assert_eq!(hashes(others(&list, &[(of(&pair(1, 2)), false), (of(&compute(8)), false)])), [(1, true), (7, false)]);
    }

    #[test]
    fn the_list_this_program_carries_is_whole() {
        let all = ahead::of_file(LIST);
        assert!(all.len() > 8000, "{}", all.len());
        // (A record that could not be read would end it early.)
        assert_eq!(ahead::whole(LIST), LIST.len());
        let names: HashSet<Name> = all.iter().map(|(of, quad)| name_of(of, *quad)).collect();
        assert_eq!(names.len(), all.len(), "each once");
        assert!(all.iter().any(|(_, quad)| *quad) && all.iter().any(|(of, _)| of.compute.is_some()) && all.iter().any(|(of, _)| of.mesh.is_some()));
    }

    #[test]
    fn a_pc_with_little_memory_free_makes_fewer() {
        let with = |free: u64, promise: u64| room(Some(Ram { all: 32 << 30, free: free << 30, promise: promise << 30, promises: 64 << 30 }));
        assert_eq!([3, 4, 6, 8, 9, 10, 12].map(|gib| with(gib, 20)), [256, 1024, 2560, 3072, 3072, 4096, 8192]);
        // Windows can promise nobody anything more, whatever is free.
        assert_eq!([with(6, 3), with(12, 2), with(12, 9), room(None)], [256, 256, 3072, 256]);
    }
}
