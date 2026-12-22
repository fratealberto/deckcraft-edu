//! # folder — the lesson folder (F11, FORMATS.md §5)
//!
//! [`pack`] writes a deck and the files its elements use into a new folder, each file at the same
//! path relative to the deck as before, so the copy works without rewriting a path. A path that
//! leaves the deck's folder (`../shared/x.py`, `/abs/x.py`) can't keep its meaning inside the new
//! folder: it is reported, not copied. Nothing existing is overwritten or deleted.

use std::path::{Component, Path};

use serde::Serialize;

/// What [`pack`] did.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Packed {
    pub folder: String,
    /// The deck written into the folder.
    pub deck: String,
    pub copied: Vec<String>,
    /// Files no longer at their path.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub missing: Vec<String>,
    /// Paths outside the deck's folder, left out.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub outside: Vec<String>,
}

/// Whether `path` stays inside the folder it is relative to.
pub fn inside(path: &str) -> bool {
    let p = Path::new(path);
    !path.is_empty() && p.components().all(|c| matches!(c, Component::Normal(_) | Component::CurDir))
}

/// Write `deck` (its bytes, under `deck_name`) and the `files` (relative to `from`) into `to`,
/// which must not exist yet or be empty.
#[cfg(not(target_arch = "wasm32"))]
pub fn pack<'a>(deck: &[u8], deck_name: &str, from: &Path, files: impl IntoIterator<Item = &'a String>, to: &Path) -> Result<Packed, String> {
    let shown = |p: &Path| p.display().to_string();
    fresh(to)?;
    let deck_path = to.join(deck_name);
    std::fs::write(&deck_path, deck).map_err(|e| format!("can't write {}: {e}", shown(&deck_path)))?;
    let mut packed = Packed { folder: shown(to), deck: shown(&deck_path), ..Packed::default() };
    for file in files {
        if !inside(file) {
            packed.outside.push(file.clone());
            continue;
        }
        let source = from.join(file);
        if !source.is_file() {
            packed.missing.push(file.clone());
            continue;
        }
        let target = to.join(file);
        if let Some(dir) = target.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("can't create {}: {e}", shown(dir)))?;
        }
        std::fs::copy(&source, &target).map_err(|e| format!("can't copy {file}: {e}"))?;
        packed.copied.push(file.clone());
    }
    Ok(packed)
}

/// Create `to`, which must not exist yet or be empty: an export never overwrites or deletes.
#[cfg(not(target_arch = "wasm32"))]
pub fn fresh(to: &Path) -> Result<(), String> {
    let shown = to.display();
    if to.exists() {
        let mut entries = std::fs::read_dir(to).map_err(|e| format!("can't read {shown}: {e}"))?;
        if entries.next().is_some() {
            return Err(format!("{shown} is not empty: choose a new or empty folder"));
        }
    }
    std::fs::create_dir_all(to).map_err(|e| format!("can't create {shown}: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_paths_below_the_deck_folder_are_inside() {
        for p in ["src/a.py", "./demo/run.py", "a.py"] {
            assert!(inside(p), "{p}");
        }
        for p in ["../shared/a.py", "/abs/a.py", "src/../../a.py", ""] {
            assert!(!inside(p), "{p}");
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn a_pack_copies_files_at_their_relative_paths_and_refuses_a_folder_in_use() {
        let root = std::env::temp_dir().join(format!("edu-export-pack-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let from = root.join("lesson");
        std::fs::create_dir_all(from.join("src")).unwrap();
        std::fs::write(from.join("src/a.py"), "print(1)\n").unwrap();
        let files = ["src/a.py", "src/gone.py", "../shared/b.py"].map(String::from);
        let to = root.join("out");
        let p = pack(b"deck", "l.deckcraft", &from, &files, &to).unwrap();
        assert_eq!((p.copied, p.missing, p.outside), (vec![files[0].clone()], vec![files[1].clone()], vec![files[2].clone()]));
        assert_eq!(std::fs::read_to_string(to.join("src/a.py")).unwrap(), "print(1)\n");
        assert!(to.join("l.deckcraft").is_file());
        assert!(pack(b"deck", "l.deckcraft", &from, &files, &to).is_err(), "a folder with files is not reused");
        let _ = std::fs::remove_dir_all(&root);
    }
}
