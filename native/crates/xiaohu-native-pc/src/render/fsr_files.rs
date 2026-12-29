//! Where AMD's files for FSR are looked for, which the player has: this program brings none.
//!
//! In this order: the folder `XIAOHU_NATIVE_FSR_PATH` names, which the launcher sets to the one its `Get-AMD-FSR.cmd` fills; `fsr` beside this program; `fsr`
//! beside `xiaohu-native.exe`, which is one folder above `native`, where it puts this program; and, for a start without the launcher, the folder
//! `Get-AMD-FSR.cmd` fills in the Xiaohu folder, which is two above that. The first with what it takes is it. Nothing is fetched here.
use std::path::{Path, PathBuf};

use super::{LIBRARY, UPSCALER};

/// What it takes to make a picture larger.
const USED: [&str; 2] = [LIBRARY, UPSCALER];

/// Where Intel's for its frame generation are looked for: the same places, by other names.
pub(in super::super) fn places_of_intels() -> Vec<Place> {
    use super::super::xess::{LATENCY, PART};
    const FILES: [&str; 2] = [PART, LATENCY];
    let program = std::env::current_exe().ok().and_then(|exe| exe.parent().map(PathBuf::from));
    beside(Place { what: "XIAOHU_NATIVE_XESS_PATH", folder: of("XIAOHU_NATIVE_XESS_PATH"), files: &FILES }, "xess", program.as_deref())
}

/// A folder to look in, what it is, and the files it has to have.
pub(in super::super) struct Place {
    what: &'static str,
    folder: Option<PathBuf>,
    files: &'static [&'static str],
}

fn of(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from)
}

/// The Xiaohu Native folder: `xiaohu-native.exe` sets `XIAOHU_NATIVE_HOME` where the player has moved it.
pub(in super::super) fn home() -> Option<PathBuf> {
    xiaohu_native_core::config::home()
}

pub(super) fn places() -> Vec<Place> {
    let program = std::env::current_exe().ok().and_then(|exe| exe.parent().map(PathBuf::from));
    all(of("XIAOHU_NATIVE_FSR_PATH"), program.as_deref())
}

fn all(named: Option<PathBuf>, program: Option<&Path>) -> Vec<Place> {
    let mut all = beside(Place { what: "XIAOHU_NATIVE_FSR_PATH", folder: named, files: &USED }, "fsr", program);
    // (`<Xiaohu>\target\native\native`.)
    let is = |folder: &Path, name: &str| folder.file_name().is_some_and(|is| is.eq_ignore_ascii_case(name));
    let above = program.filter(|p| is(p, "native")).and_then(Path::parent).filter(|p| is(p, "native")).and_then(Path::parent).filter(|p| is(p, "target"));
    if let Some(xiaohu) = above.and_then(Path::parent) {
        all.push(Place { what: "from Get-AMD-FSR.cmd", folder: Some(xiaohu.join(r"amd-sdk\FidelityFX\bin")), files: &USED });
    }
    all
}

/// The folder that is `named`, those called `folder` beside the program and beside `xiaohu-native.exe`.
fn beside(named: Place, folder: &str, program: Option<&Path>) -> Vec<Place> {
    let files = named.files;
    let above = program.filter(|p| p.file_name().is_some_and(|name| name.eq_ignore_ascii_case("native"))).and_then(Path::parent);
    let mut all = vec![named, Place { what: "beside the program", folder: program.map(|p| p.join(folder)), files }];
    if let Some(above) = above {
        all.push(Place { what: "beside xiaohu-native.exe", folder: Some(above.join(folder)), files });
    }
    all
}

/// The first folder with its files, and in words those before it that are there without them; or in words where it was looked for.
pub(in super::super) fn first(places: &[Place]) -> Result<(PathBuf, String), String> {
    let (mut looked, mut passed) = (Vec::new(), Vec::new());
    for Place { what, folder, files } in places {
        let Some(folder) = folder else {
            looked.push(format!("{what} (not set)"));
            continue;
        };
        let lacks: Vec<_> = files.iter().copied().filter(|file| !folder.join(file).is_file()).collect();
        if lacks.is_empty() {
            return Ok((folder.clone(), passed.join(", ")));
        }
        if folder.is_dir() {
            passed.push(format!("{} ({what}: lacks {})", folder.display(), lacks.join(" and ")));
            looked.extend(passed.last().cloned());
        } else {
            looked.push(format!("{} ({what}: no such folder)", folder.display()));
        }
    }
    Err(looked.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(folder: &Path, files: &[&str]) {
        std::fs::create_dir_all(folder).unwrap();
        files.iter().for_each(|f| std::fs::write(folder.join(f), b"x").unwrap());
    }

    #[test]
    fn the_first_folder_with_all_it_takes_is_it() {
        let root = std::env::temp_dir().join(format!("xiaohu-native-fsr-files-{}", std::process::id()));
        let (program, named) = (root.join("xiaohu-native").join("native"), root.join("named"));
        let (beside, above) = (program.join("fsr"), root.join("xiaohu-native").join("fsr"));
        let look = |named: Option<&PathBuf>| first(&all(named.cloned(), Some(&program)));
        // Nowhere: it says every place.
        let said = look(None).unwrap_err();
        assert!(said.starts_with("XIAOHU_NATIVE_FSR_PATH (not set)"), "{said}");
        for folder in [&beside, &above] {
            assert!(said.contains(&format!("{} (", folder.display())), "{said}");
        }
        // One of the two is not enough.
        put(&above, &[LIBRARY]);
        let said = look(None).unwrap_err();
        assert!(said.contains(&format!("lacks {UPSCALER}")), "{said}");
        put(&above, &USED);
        assert_eq!(look(None), Ok((above.clone(), String::new())));
        // From the last to the first; one with the loader alone is passed by, and named.
        for (folder, next) in [(&beside, &above), (&named, &beside)] {
            let given = (folder == &named).then_some(&named);
            put(folder, &[LIBRARY]);
            let (found, passed) = look(given).unwrap();
            assert_eq!(&found, next);
            assert!(passed.contains(&folder.display().to_string()) && passed.contains(UPSCALER), "{passed}");
            put(folder, &USED);
            assert_eq!(look(given), Ok((folder.clone(), String::new())));
        }
        // Only `native` has xiaohu-native.exe above it.
        assert_eq!(all(None, Some(&root)).len(), 2);
        assert_eq!(all(None, Some(&program)).len(), 3);
        // In a Xiaohu folder the one `Get-AMD-FSR.cmd` fills, last.
        let xiaohu = root.join("a folder");
        let program = xiaohu.join(r"target\native\native");
        let fetched = xiaohu.join(r"amd-sdk\FidelityFX\bin");
        put(&fetched, &USED);
        assert_eq!(all(None, Some(&program)).len(), 4);
        assert_eq!(first(&all(None, Some(&program))), Ok((fetched, String::new())));
        std::fs::remove_dir_all(&root).unwrap();
    }
}
