//! What an NVIDIA card's pack has beside the usual programs, each under a form of its own ([`super::PACKED`] to [`super::WIDE`]): the usual ones stay
//! as they are, and the renderer has a switch for each group (`render/nvidia.rs`). No other card's pack has any of it.
//!
//! * **Ours** (`shaders/nvidia`, from the translating engine, GPL-3.0-or-later): the ground's plants, things on bones and the leaves. They were
//!   measured on an RTX 4070 there. They take their views from the heap by the numbers in the tables, as the older ones in `shaders/replace` do, so each
//!   has binding data of its own.
//! * **Wide builds** (`build_support/wide_loads.rs`): the same program with its raw views out of a table over the whole heap and with reads that name
//!   their alignment, which this maker's cards run up to four times as fast. For programs whose two builds were proved the same on data.
//! * **Pairs** that hand their 16-bit values on two in a number (`emit/pair_pack.rs`).
//!
//! Whatever does not fit the translation it stands for is left out, and the list of what is missing says why; the usual program runs.
use std::collections::HashSet;
use std::sync::{LazyLock, Mutex};

use xiaohu_native_shader::emit::{self, HostShader, USER_ZERO, handed, pair_pack};
use xiaohu_native_shader::{Container, FourCC, HwStage, NativeProgram, RootType};

use super::{Made, Missing, OWN, OWN_PAIR, PACKED, Stage, USUAL, WIDE, bindings, bound, by_program, each, guarded, native, ours, too_much};

include!(concat!(env!("OUT_DIR"), "/nvidia.rs"));

static PROGRAMS: LazyLock<Vec<Own>> = LazyLock::new(|| programs(include_bytes!(concat!(env!("OUT_DIR"), "/nvidia.bin"))));

/// A line of `shaders/nvidia/programs.txt`, compiled.
struct Own {
    hash: u64,
    stage: &'static str,
    /// Its pair build hands on what a translated pixel program with halves two in a number takes; else what another one of ours does.
    words: bool,
    /// The dword of `b0, space0` it takes the host's nought from. With something else there it would read other tables than its own.
    zero: Option<u32>,
    code: Option<&'static [u8]>,
    pair: Option<&'static [u8]>,
    wide: Option<&'static [u8]>,
}

/// What has to be known of all programs of the game before the first is made.
pub(crate) struct Around<'a> {
    /// The pixel programs that may stand behind a mesh program ([`super::behind_meshes`]).
    behind: &'a HashSet<u64>,
    /// The values of the pairs that are worth a packed form: those two programs of the game have, one handing them on and one taking them.
    tight: HashSet<Vec<pair_pack::Value>>,
}

impl<'a> Around<'a> {
    pub(crate) fn look(containers: &[(u64, &[u8])], behind: &'a HashSet<u64>, threads: usize) -> std::io::Result<Self> {
        let found = Mutex::new([HashSet::new(), HashSet::new()]);
        let look = |n: usize| {
            let container = containers[n].1;
            let outputs = match guarded(|| native(container)).map(|native| native.stage) {
                Ok(HwStage::Ms) => true,
                Ok(HwStage::Ps) => false,
                _ => return,
            };
            // (One that hands on too much has pairs of another kind already.)
            if outputs && too_much(container).unwrap_or(true) {
                return;
            }
            if let Ok(Some(values)) = guarded(|| pair_pack::worth(container, outputs).map_err(|e| e.to_string())) {
                found.lock().unwrap_or_else(|e| e.into_inner())[usize::from(outputs)].insert(values);
            }
        };
        each(containers.len(), threads, &look, &|_| ())?;
        let [taken, mut tight] = found.into_inner().unwrap_or_else(|e| e.into_inner());
        tight.retain(|values| taken.contains(values));
        Ok(Self { behind, tight })
    }

    /// The further forms of program `hash`, whose usual ones are `usual`.
    pub(crate) fn beside(&self, hash: u64, container: &[u8], usual: &[Result<Made, Missing>]) -> Vec<Result<Made, Missing>> {
        let Some(first) = usual.iter().flatten().find(|m| m.form == USUAL && m.stage != Stage::Quad) else { return Vec::new() };
        let stage = first.stage;
        let missing = |what: &str, why: String| Missing { hash, stage: Some(stage), why: format!("{what}, for NVIDIA's cards: {why}") };
        let behind = self.behind.contains(&hash);
        let made = |code: Vec<u8>, bindings: Vec<u8>, form: u8| Made { hash, stage, bindings, code, ours: false, form };
        let mut out = Vec::new();

        let packed = self.packed(hash, container, first, behind).map(|one| one.map(|(code, layout)| made(code, layout, PACKED)));
        if let Some(own) = PROGRAMS.iter().find(|o| o.hash == hash && o.stage == name(stage)) {
            let host = || guarded(|| by_program(hash, || emit::with_unknown_rows(behind, || bound(false, || emit::translate(container)))).map_err(|e| e.to_string()));
            for (code, form) in [(own.code, OWN), (own.wide, WIDE)] {
                if let Some(code) = code {
                    let one = guarded(|| native(container)).and_then(|native| own.in_place(code, &native, stage, first, host, form == WIDE)).map(|(code, bindings)| made(code, bindings, form));
                    // (The wide build of one that traces is nothing for a card that does not.)
                    out.extend(one.map(Some).or_else(|why| if why.is_empty() { Ok(None) } else { Err(missing(if form == WIDE { "the wide build" } else { "ours" }, why)) }).transpose());
                }
            }
            if let Some(pair) = own.pair {
                let translated = packed.as_ref().and_then(|p| p.as_ref().ok());
                out.push(own.half(pair, translated, stage).map(|layout| made(pair.to_vec(), layout, OWN_PAIR)).map_err(|why| missing("ours for a pair", why)));
            }
        }
        out.extend(packed.map(|p| p.map_err(|why| missing("halves two in a number", why))));
        out
    }

    /// The translation with its 16-bit values two in a number, and its [`layout`]; none where that is not worth it.
    fn packed(&self, hash: u64, container: &[u8], usual: &Made, behind: bool) -> Option<Result<(Vec<u8>, Vec<u8>), String>> {
        let outputs = usual.stage == Stage::Mesh;
        if usual.ours || !(outputs || usual.stage == Stage::Pixel) {
            return None;
        }
        let values = guarded(|| pair_pack::worth(container, outputs).map_err(|e| e.to_string())).ok()??;
        if !self.tight.contains(&values) {
            return None;
        }
        let make = || {
            let native = guarded(|| native(container))?;
            let translate = || by_program(hash, || emit::with_unknown_rows(behind, || bound(true, || emit::translate(container))));
            let host = pair_pack::with(|| guarded(|| translate().map_err(|e| e.to_string())))?;
            // (What it binds stands with the usual form.)
            if bindings::written(&host, &native, &[])? != usual.bindings {
                return Err("it binds something else than the usual form".to_owned());
            }
            Ok((host.dxil, layout(&values)))
        };
        Some(make())
    }
}

/// Says by which values the words of a form lie. It stands beside the form's code, where others have their binding data, and the renderer puts two
/// together only if they say the same.
fn layout(values: &[pair_pack::Value]) -> Vec<u8> {
    let mut all = blake3::Hasher::new();
    for (name, index, columns, kind, half) in values {
        all.update(name.as_bytes()).update(&[0]).update(&index.to_le_bytes()).update(&[*columns, *kind, u8::from(*half)]);
    }
    all.finalize().as_bytes()[..8].to_vec()
}

/// The columns a finished mesh program may write of each value of its own.
fn written(code: &[u8]) -> Result<Vec<(String, u32, u8)>, String> {
    let c = Container::parse(code).map_err(|e| e.to_string())?;
    let part = c.part(FourCC::OSG1).ok_or("it hands nothing on")?.data;
    let short = "its list of what it hands on is cut short";
    let word = |at: usize| part.get(at..at + 4).map(|b| u32::from_le_bytes(b.try_into().expect("four"))).ok_or(short);
    let first = word(4)? as usize;
    let mut out = Vec::new();
    for at in (0..word(0)? as usize).map(|i| first + 32 * i) {
        let name = part.get(word(at + 4)? as usize..).and_then(|s| s.split(|&b| b == 0).next()).ok_or(short)?;
        // (Behind the columns it has: those it never writes.)
        let [columns, never, ..] = word(at + 24)?.to_le_bytes();
        if word(at + 12)? == 0 {
            out.push((String::from_utf8_lossy(name).to_ascii_lowercase(), word(at + 8)?, (columns & !never) >> columns.trailing_zeros().min(3)));
        }
    }
    Ok(out)
}

/// The values of its own a finished program hands on or takes.
fn values(code: &[u8], outputs: bool) -> Result<Vec<handed::Value>, String> {
    handed::declared(code, outputs).map_err(|e| e.to_string())
}

impl Own {
    /// `code` with what it binds, by the translation `host` makes. An error of no words: it is nothing for this card.
    fn in_place(
        &self,
        code: &[u8],
        native: &NativeProgram,
        stage: Stage,
        usual: &Made,
        host: impl FnOnce() -> Result<HostShader, String>,
        wide: bool,
    ) -> Result<(Vec<u8>, Vec<u8>), String> {
        let (mut host, structures) = match ours::of(self.hash, native.stage).filter(|_| self.code.is_none()) {
            // The wide build of the one in `shaders/replace` that the usual form is, with the structures its rays go through.
            Some(own) => {
                if own.is_without_rays() {
                    return Err(String::new());
                }
                own.put_into(host().or_else(|why| own.interface(native).map_err(|e| format!("{why}; {e}")))?)?
            }
            None => (ours::in_place(host()?, code)?, Vec::new()),
        };
        host.dxil = code.to_vec();
        if let Some(at) = self.zero
            && !host.user_data.iter().any(|u| u.index == at && u.root == RootType::Other(USER_ZERO))
        {
            return Err(format!("it takes the host's nought from word {at}, which the translation does not have there"));
        }
        // What goes from one program to the other has to have the names and columns of the translation's.
        if matches!(stage, Stage::Mesh | Stage::Pixel) {
            let outputs = stage == Stage::Mesh;
            let (own, title) = (values(code, outputs)?, values(&usual.code, outputs)?);
            let (wanted, there) = if outputs { (&title, &own) } else { (&own, &title) };
            if let Some(v) = wanted.iter().find(|v| !there.contains(v)) {
                return Err(format!("a value between the two programs is another one: {v:?}"));
            }
        }
        let mut bindings = bindings::written(&host, native, &structures)?;
        if wide {
            bindings::with_heap_views(&mut bindings)?;
        }
        Ok((host.dxil, bindings))
    }

    /// Whether `pair` binds nothing that [`Self::code`] does not, with whose binding data it runs, and hands on what `translated`, the translation of
    /// that form, does. Then its [`layout`], or nothing for the pair build of a leaf: two of those are put together by a list.
    fn half(&self, pair: &[u8], translated: Option<&Made>, stage: Stage) -> Result<Vec<u8>, String> {
        ours::binds_within(pair, self.code.ok_or("it has no form that stands alone")?)?;
        if !self.words {
            return Ok(Vec::new());
        }
        let translated = translated.ok_or("the translation has no such form to compare it with")?;
        let outputs = stage == Stage::Mesh;
        let (own, title) = (values(pair, outputs)?, values(&translated.code, outputs)?);
        if let Some(v) = title.iter().find(|v| !own.contains(v)) {
            return Err(format!("the translation hands on {v:?}, and ours does not"));
        }
        let own = written(pair)?;
        for (name, index, columns) in written(&translated.code)? {
            if !own.iter().any(|o| o.0 == name && o.1 == index && columns & !o.2 == 0) {
                return Err(format!("the translation writes columns {columns:#06b} of {name}{index}, and ours does not"));
            }
        }
        Ok(translated.bindings.clone())
    }
}

fn name(stage: Stage) -> &'static str {
    match stage {
        Stage::Mesh => "mesh",
        Stage::Pixel => "pixel",
        Stage::Compute => "compute",
        Stage::Vertex | Stage::Quad => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_line_is_there_once_and_has_what_its_group_needs() {
        let mut seen = HashSet::new();
        for o in PROGRAMS.iter() {
            assert!(seen.insert((o.hash, o.stage)), "{:016x} twice", o.hash);
            // One that stands in a place has its own code; the others are there for their wide builds.
            assert!(o.code.is_some() || o.wide.is_some() && o.pair.is_none(), "{:016x}", o.hash);
            assert_eq!(o.zero.is_some(), o.stage != "compute", "{:016x}", o.hash);
            for code in [o.code, o.pair, o.wide].into_iter().flatten() {
                assert!(code.starts_with(b"DXBC"));
            }
        }
        assert_eq!(PROGRAMS.iter().filter(|o| o.code.is_some()).count(), 13);
    }

    /// Every pair build of ours runs with the binding data of the one that stands alone.
    #[test]
    fn a_pair_build_of_ours_binds_what_the_other_does() {
        for o in PROGRAMS.iter() {
            if let Some(pair) = o.pair {
                assert_eq!(ours::binds_within(pair, o.code.unwrap()), Ok(()), "{:016x}", o.hash);
            }
        }
        let [a, b] = [PROGRAMS.iter().find(|o| o.stage == "mesh").unwrap(), PROGRAMS.iter().find(|o| o.stage == "compute").unwrap()];
        assert!(ours::binds_within(a.code.unwrap(), b.wide.unwrap()).is_err());
    }

    /// Any difference between two lists of values is another layout.
    #[test]
    fn a_layout_is_of_all_values() {
        let list = |half: bool, columns: u8, index: u32| vec![("color".to_owned(), 0, 4, 9, true), ("texcoord".to_owned(), index, columns, 9, half)];
        let all = [list(true, 4, 0), list(false, 4, 0), list(true, 3, 0), list(true, 4, 1)].map(|l| layout(&l));
        assert!(all.iter().all(|l| l.len() == 8) && (0..4).all(|i| (0..i).all(|j| all[i] != all[j])));
        assert_eq!(layout(&list(true, 4, 0)), all[0]);
    }

    /// Our mesh programs for a pair hand their words on in the elements a translation puts them in.
    #[test]
    fn a_pair_build_of_ours_has_words() {
        for o in PROGRAMS.iter().filter(|o| o.words) {
            let values = format!("{:?}", values(o.pair.expect("a pair build"), true).unwrap()).to_ascii_lowercase();
            assert!(values.contains("halves"), "{:016x}: {values}", o.hash);
        }
    }
}
