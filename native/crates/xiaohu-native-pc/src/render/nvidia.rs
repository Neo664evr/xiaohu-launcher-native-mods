//! The forms an NVIDIA card's pack has beside the usual ones, and when a pipeline takes them (`docs/PC_RENDER.md`, "For NVIDIA's cards"). The pack maker
//! says what they are (`xiaohu_native_pack`, `nvidia.rs`).
//!
//! | switch | what | in the translating engine, RTX 4070 |
//! |---|---|---|
//! | `XIAOHU_NATIVE_GROUND_PLANTS` | the ground's grass and small plants: [`GROUND`] | with the next -0.18 ms in the city, about -1.2 in a meadow |
//! | `XIAOHU_NATIVE_BONED_THINGS` | things that hang on bones, vehicles among them: [`BONED`] | see above |
//! | `XIAOHU_NATIVE_LEAVES` | trees and bushes: [`LEAVES`] | -0.21 ms in the city |
//! | `XIAOHU_NATIVE_WIDE_LOADS` | the wide builds: `1` where the engine runs one of ours anyway, `all` also where it runs a translation | -0.35 to -0.5 ms for sixty |
//! | `XIAOHU_NATIVE_PAIR_PACK` | off by itself: 16-bit values two in a number between a mesh and a pixel program | -0.15 ms in the city |
//!
//! All are on by themselves with an NVIDIA card (`0` turns one off) and nothing with another: neither has such a card's pack the forms, nor is one looked for.
//! Which form a pipeline has is part of the name it is kept under, so a switch costs its own pipelines alone.
//!
//! `all` is not the default: the translation has its views in the root signature already, and nobody has measured the two against each other.
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

use super::desc::Stage;
use super::pack::{Code, Pack, Program};
use super::values;

const NVIDIA: u32 = 0x10de;

/// The mesh programs of the ground cover.
const GROUND: [u64; 2] = [0xa6a6_702e_5c2a_8ba9, 0xdf4b_2c77_98c1_4c90];
/// Those of things on one bone a corner, and on up to four.
const BONED: [u64; 2] = [0x0a2e_a81c_a59d_6510, 0x29f7_805f_fefc_2e63];
/// Those of trees and bushes, each with the pixel programs it stands before.
const LEAVES: [(u64, &[u64]); 4] = [
    (0xadc5_c689_b055_2cc2, &[0x64ea_0f34_28db_6a24, WITH_ITS_PAIR]),
    (0x89a6_2261_7919_c92a, &[0x6539_386a_badf_88c7]),
    (0x9037_76ba_469c_8bac, &[0x47ec_4323_5084_505f]),
    (0xfe66_0f2d_6d57_de76, &[0xb0e2_93b1_b8fa_5a77]),
];
/// The one of those pixel programs that does what the translation does, and is there for its pair alone.
const WITH_ITS_PAIR: u64 = 0xd3bf_7d8d_c468_a3d7;
/// The compute programs of ours the pack's usual form is, that have a wide build.
const BASE: [u64; 12] = [
    0x0273_7aba_304c_298a, 0x3adb_6fc8_6da1_1a5b, 0x3d12_1c93_c7f9_a057, 0x47c4_6db3_87f3_0d7e, 0x559d_9f01_84e1_5fe3, 0x5f13_c955_0dc4_ab39,
    0x645f_9200_02a6_a43f, 0xbe1e_7049_f0bd_75d0, 0xbe59_cd59_3738_e557, 0xc446_97c4_f620_d86e, 0xcaf9_6a32_2914_5fa6, 0xe4a9_f58e_3acf_cf7b,
];

/// Which wide builds are taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Wide {
    No,
    Ours,
    All,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Asked {
    ground: bool,
    boned: bool,
    leaves: bool,
    wide: Wide,
    pairs: bool,
}

/// Nothing of it.
const NONE: Asked = Asked { ground: false, boned: false, leaves: false, wide: Wide::No, pairs: false };

impl Asked {
    /// By what the environment `says`. `wine`: the wide builds were not measured there, and are taken if they are asked for alone.
    fn of(maker: u32, wine: bool, says: impl Fn(&str) -> Option<String>) -> Asked {
        if maker != NVIDIA {
            return NONE;
        }
        let word = |name: &str| says(name).map(|v| v.trim().to_ascii_lowercase()).unwrap_or_default();
        let on = |name: &str| !matches!(&*word(name), "0" | "off" | "false" | "no");
        Asked {
            ground: on("XIAOHU_NATIVE_GROUND_PLANTS"),
            boned: on("XIAOHU_NATIVE_BONED_THINGS"),
            leaves: on("XIAOHU_NATIVE_LEAVES"),
            wide: match &*word("XIAOHU_NATIVE_WIDE_LOADS") {
                "0" | "off" | "false" | "no" => Wide::No,
                "all" => Wide::All,
                "1" | "on" | "true" | "yes" => Wide::Ours,
                _ if wine => Wide::No,
                _ => Wide::Ours,
            },
            // (Only if it is asked for, until a run has shown the same pictures with it.)
            pairs: matches!(&*word("XIAOHU_NATIVE_PAIR_PACK"), "1" | "on" | "true" | "yes"),
        }
    }

    /// Whether program `hash` stands in the place of the translation; none: it is of no group.
    fn stands(&self, hash: u64) -> Option<bool> {
        let leaves = LEAVES.iter().any(|(mesh, pixels)| *mesh == hash || pixels.contains(&hash));
        if GROUND.contains(&hash) {
            Some(self.ground)
        } else if BONED.contains(&hash) {
            Some(self.boned)
        } else {
            leaves.then_some(self.leaves)
        }
    }

    /// The forms to look for in the place of the usual one, the best first. `behind`: the mesh program in front of a pixel program.
    fn forms(&self, hash: u64, stage: Stage, behind: Option<u64>) -> &'static [u8] {
        if stage == Stage::Quad {
            return &[];
        }
        match self.stands(hash) {
            Some(false) => &[],
            // (Without the mesh program it was made for there is no pair.)
            Some(true) if hash == WITH_ITS_PAIR && behind.is_none_or(|mesh| !is_pair(mesh, hash)) => &[],
            Some(true) if self.wide == Wide::No => &[super::pack::OWN],
            Some(true) => &[super::pack::WIDE, super::pack::OWN],
            None if self.wide == Wide::All || self.wide == Wide::Ours && BASE.contains(&hash) => &[super::pack::WIDE],
            None => &[],
        }
    }
}

/// Whether both are leaves and belong together.
fn is_pair(mesh: u64, pixel: u64) -> bool {
    LEAVES.iter().any(|(m, pixels)| *m == mesh && pixels.contains(&pixel))
}

static ASKED: OnceLock<Asked> = OnceLock::new();
/// Pipelines with one of ours or a wide build, and with a pair, for the log.
static TAKEN: [AtomicU32; 2] = [const { AtomicU32::new(0) }; 2];

/// The maker of the renderer's card is known.
pub(super) fn drawn_with(maker: u32, wine: bool) {
    let asked = *ASKED.get_or_init(|| Asked::of(maker, wine, |name| std::env::var(name).ok()));
    if asked != NONE {
        tracing::info!("PC renderer: for NVIDIA's cards: {asked:?}");
    }
}

/// What the pipelines depend on here, for who notes that all of them are there ([`super::prepare`]). Empty: nothing, as with every other card.
pub(super) fn key() -> Vec<u8> {
    key_of(asked())
}

fn key_of(asked: Asked) -> Vec<u8> {
    if asked == NONE { Vec::new() } else { format!("{asked:?}").into_bytes() }
}

fn asked() -> Asked {
    ASKED.get().copied().unwrap_or(NONE)
}

/// How many pipelines had something of it so far; none: nothing is asked for.
pub(super) fn line() -> Option<String> {
    let [own, pairs] = [0, 1].map(|i| TAKEN[i].load(Relaxed));
    (asked() != NONE).then(|| format!("pipelines with a form for this card: {own} with programs of ours, {pairs} with halves two in a number"))
}

/// The program in the place of the usual form of `hash`, if one is asked for and the pack has it.
pub(super) fn program(pack: &Pack, hash: u64, stage: Stage, behind: Option<u64>) -> Option<Program> {
    program_of(asked(), pack, hash, stage, behind)
}

/// A pipeline is made with the first and the pixel program, or both, in such a form, or in the forms of a pair.
pub(super) fn takes(own: bool, pair: bool) {
    for (count, one) in TAKEN.iter().zip([own, pair]) {
        count.fetch_add(u32::from(one), Relaxed);
    }
}

fn program_of(asked: Asked, pack: &Pack, hash: u64, stage: Stage, behind: Option<u64>) -> Option<Program> {
    asked.forms(hash, stage, behind).iter().find_map(|&form| match pack.beside(hash, stage, form)? {
        Ok(program) => Some(program),
        Err(why) => {
            tracing::warn!("PC renderer: a form for this card: {why}");
            None
        }
    })
}

/// Two programs in forms that hand less on between them.
pub(super) struct Pair {
    pub(super) codes: [Code; 2],
    /// The whole forms that bind what the codes do, and stand in for them if the driver refuses the pair; none: the usual one does.
    pub(super) stands: [Option<Program>; 2],
}

/// The forms of a mesh and a pixel program for a pair of them, if there are such that belong together.
pub(super) fn pair(pack: &Pack, mesh: u64, pixel: u64) -> Option<Pair> {
    pair_of(asked(), pack, mesh, pixel)
}

fn pair_of(asked: Asked, pack: &Pack, mesh: u64, pixel: u64) -> Option<Pair> {
    use super::pack::{OWN, OWN_PAIR, PACKED};
    // (A program of a group that is off is the translation. The wide builds have no forms for pairs: those were not compared.)
    let own = |hash: u64, stage| pack.beside(hash, stage, OWN).filter(|_| asked.stands(hash) == Some(true)).and_then(Result::ok);
    let stands = [own(mesh, Stage::Mesh), own(pixel, Stage::Pixel)];
    let (forms, words) = match (stands[0].is_some(), stands[1].is_some()) {
        // Two of the leaves' go by their own switch.
        (true, true) if is_pair(mesh, pixel) => ([OWN_PAIR, OWN_PAIR], false),
        _ if !asked.pairs => return None,
        // (The leaves' pair builds are of another form than the words of a translation.)
        (true, false) if GROUND.contains(&mesh) || BONED.contains(&mesh) => ([OWN_PAIR, PACKED], true),
        (false, false) => ([PACKED, PACKED], true),
        _ => return None,
    };
    // Words lie by the values the title has between the two. Names and columns alone do not tell: of two other lists the words may look the same.
    if words {
        let [a, b] = [pack.layout(mesh, Stage::Mesh, forms[0])?, pack.layout(pixel, Stage::Pixel, forms[1])?];
        if a.is_empty() || a != b {
            return None;
        }
    }
    let codes = [pack.code_beside(mesh, Stage::Mesh, forms[0])?, pack.code_beside(pixel, Stage::Pixel, forms[1])?];
    let fits = values::misfit(&values::handed_on(&codes[0]).ok()?, &values::taken(&codes[1]).ok()?, true).is_none();
    fits.then_some(Pair { codes, stands })
}

#[cfg(test)]
mod tests {
    use super::super::bindings::tests::{Data, MESH, PIXEL};
    use super::super::pack::tests::pack;
    use super::super::pack::{OWN, OWN_PAIR, PACKED, WIDE};
    use super::super::values::tests::{container, value};
    use super::*;

    fn says(all: &'static [(&str, &str)]) -> Asked {
        Asked::of(NVIDIA, false, |name| all.iter().find(|a| a.0 == name).map(|a| a.1.to_owned()))
    }

    /// Whatever is said, no form is looked for with another maker's card: its pipelines are those of the usual forms, byte for byte.
    #[test]
    fn another_makers_card_has_nothing_of_it() {
        for maker in [0x1002, 0x8086, 0x1414, 0] {
            assert_eq!(Asked::of(maker, false, |_| Some("1".to_owned())), NONE);
            assert_eq!(Asked::of(maker, true, |_| Some("all".to_owned())), NONE);
        }
        assert!(key_of(NONE).is_empty() && key_of(says(&[])) != key_of(says(&[("XIAOHU_NATIVE_LEAVES", "0")])) && key_of(says(&[])) == key_of(says(&[("XIAOHU_NATIVE_LEAVES", "1")])));
        let every = GROUND.into_iter().chain(BONED).chain(BASE).chain(LEAVES.iter().flat_map(|(m, p)| p.iter().copied().chain([*m])));
        for hash in every {
            for stage in [Stage::Mesh, Stage::Pixel, Stage::Compute, Stage::Quad] {
                assert!(NONE.forms(hash, stage, Some(LEAVES[0].0)).is_empty());
            }
        }
    }

    #[test]
    fn a_switch_is_for_its_group_alone() {
        let (grass, thing, tree, light) = (GROUND[0], BONED[0], LEAVES[0].0, BASE[0]);
        let forms = |a: Asked| [(grass, Stage::Mesh), (thing, Stage::Mesh), (tree, Stage::Mesh), (light, Stage::Compute), (7, Stage::Compute)].map(|(h, s)| a.forms(h, s, None).to_vec());
        let (own, wide): (Vec<u8>, Vec<u8>) = (vec![WIDE, OWN], vec![WIDE]);
        assert_eq!(forms(says(&[])), [own.clone(), own.clone(), own.clone(), wide.clone(), vec![]]);
        assert_eq!(forms(says(&[("XIAOHU_NATIVE_GROUND_PLANTS", "0")])), [vec![], own.clone(), own.clone(), wide.clone(), vec![]]);
        assert_eq!(forms(says(&[("XIAOHU_NATIVE_LEAVES", " off ")])), [own.clone(), own.clone(), vec![], wide.clone(), vec![]]);
        assert_eq!(forms(says(&[("XIAOHU_NATIVE_WIDE_LOADS", "0")])), [vec![OWN], vec![OWN], vec![OWN], vec![], vec![]]);
        assert_eq!(forms(says(&[("XIAOHU_NATIVE_WIDE_LOADS", "all"), ("XIAOHU_NATIVE_BONED_THINGS", "no")])), [own.clone(), vec![], own.clone(), wide.clone(), wide]);
        // With the quad mask it is always the translation's; and the one that is there for its pair stands behind its mesh program alone.
        assert!(says(&[]).forms(LEAVES[1].1[0], Stage::Quad, Some(LEAVES[1].0)).is_empty());
        assert!(says(&[]).forms(WITH_ITS_PAIR, Stage::Pixel, Some(7)).is_empty() && says(&[]).forms(WITH_ITS_PAIR, Stage::Pixel, None).is_empty());
        assert_eq!(says(&[]).forms(WITH_ITS_PAIR, Stage::Pixel, Some(tree)), [WIDE, OWN]);
    }

    #[test]
    fn under_wine_the_wide_builds_have_to_be_asked_for() {
        let wide = |said: Option<&str>| Asked::of(NVIDIA, true, |name| said.filter(|_| name == "XIAOHU_NATIVE_WIDE_LOADS").map(str::to_owned)).wide;
        assert_eq!([None, Some(""), Some("1"), Some("all"), Some("0")].map(wide), [Wide::No, Wide::No, Wide::Ours, Wide::All, Wide::No]);
    }

    /// Both programs of a pair or neither, and only two that fit.
    #[test]
    fn a_pair_is_taken_whole() {
        let words = |part, n| container(part, &[value("halves", 0, 1, n)]);
        let (mesh, pixel) = (Data::of(MESH).written(), Data::of(PIXEL).written());
        let (grass, tree, leaf) = (GROUND[0], LEAVES[0].0, LEAVES[0].1[0]);
        let mut programs = vec![
            (1, 4, 0, mesh.clone(), b"m".to_vec()),
            (1, 4, PACKED, vec![1; 8], words(b"OSG1", 0xf)),
            (2, 2, 0, pixel.clone(), b"p".to_vec()),
            (2, 2, PACKED, vec![1; 8], words(b"ISG1", 0xf)),
            // Of another width, and one without the form.
            (3, 2, 0, pixel.clone(), b"q".to_vec()),
            (3, 2, PACKED, vec![1; 8], words(b"ISG1", 0b1)),
            // One whose words look the same and lie by other values, and one that does not say by which.
            (5, 2, 0, pixel.clone(), b"s".to_vec()),
            (5, 2, PACKED, vec![2; 8], words(b"ISG1", 0xf)),
            (6, 2, 0, pixel.clone(), b"t".to_vec()),
            (6, 2, PACKED, vec![], words(b"ISG1", 0xf)),
            (4, 2, 0, pixel.clone(), b"r".to_vec()),
        ];
        for (hash, stage, bindings, part) in [(grass, 4, &mesh, b"OSG1"), (tree, 4, &mesh, b"OSG1"), (leaf, 2, &pixel, b"ISG1")] {
            programs.push((hash, stage, 0, bindings.clone(), b"title's".to_vec()));
            programs.push((hash, stage, OWN, bindings.clone(), b"ours".to_vec()));
            programs.push((hash, stage, WIDE, bindings.clone(), b"ours, wide".to_vec()));
            programs.push((hash, stage, OWN_PAIR, if hash == grass { vec![1; 8] } else { vec![] }, words(part, 0xf)));
        }
        let pack = pack("nvidia", &programs);
        let all = says(&[("XIAOHU_NATIVE_PAIR_PACK", "1")]);
        let there = |asked, mesh, pixel| pair_of(asked, &pack, mesh, pixel).is_some();
        assert!(there(all, 1, 2) && !there(all, 1, 3) && !there(all, 1, 4) && !there(all, 9, 2));
        assert!(!there(all, 1, 5) && !there(all, 1, 6) && !there(all, grass, 5));
        // What stands for a pair binds what its codes do: ours as it is and never its wide build, the usual form where the code is a translation's.
        let stands = |mesh, pixel| pair_of(all, &pack, mesh, pixel).unwrap().stands.map(|p| p.map(|p| p.code.to_vec()));
        assert_eq!((stands(1, 2), stands(grass, 2)), ([None, None], [Some(b"ours".to_vec()), None]));
        assert_eq!(stands(tree, leaf), [Some(b"ours".to_vec()), Some(b"ours".to_vec())]);
        assert!(there(all, grass, 2) && there(all, tree, leaf));
        // A leaf's pair build beside anything else is another form.
        assert!(!there(all, tree, 2) && !there(all, 1, leaf));
        let without = says(&[]);
        assert_eq!(without, says(&[("XIAOHU_NATIVE_PAIR_PACK", "0")]));
        assert!(!there(without, 1, 2) && !there(without, grass, 2) && there(without, tree, leaf));
        // The ground's group is off: its mesh program is the translation, which has no such form in this pack.
        assert!(!there(says(&[("XIAOHU_NATIVE_PAIR_PACK", "1"), ("XIAOHU_NATIVE_GROUND_PLANTS", "0")]), grass, 2));
        assert!(!there(NONE, 1, 2) && program_of(NONE, &pack, grass, Stage::Mesh, None).is_none());
        assert_eq!(&program_of(all, &pack, grass, Stage::Mesh, None).unwrap().code[..], b"ours, wide");
        assert_eq!(&program_of(says(&[("XIAOHU_NATIVE_WIDE_LOADS", "0")]), &pack, grass, Stage::Mesh, None).unwrap().code[..], b"ours");
        assert!(program_of(all, &pack, 1, Stage::Mesh, None).is_none());
    }
}
