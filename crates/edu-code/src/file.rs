//! # file — reading a file-backed block's source (F2, FORMATS.md §1)
//!
//! ## What it does
//! A file-backed block stores a path relative to the deck's folder, a selection and a hash of the
//! selected text. [`resolve`] finds the file and picks the selection, in this order:
//! 1. the stored path;
//! 2. **relink**: a file with the same name under the deck's folder (a lesson folder moved or
//!    copied with its `src/`) that still has the selection;
//! 3. otherwise the block keeps its snapshot (its `text`) and the caller reports the file missing.
//!
//! [`hash`] fingerprints a text, so a file changed since the snapshot (drift) and a block edited
//! on the slide (local edits) can be told apart.
//!
//! ## Libraries used and why
//! - `sha2`: SHA-256, already in the dependency graph (craft-automation).
//! - `deckcraft_engine::io::read_file`: every read is checked against the automation roots
//!   (`deckcraft-cli mcp`), and in the web build it reports that files aren't reachable.
//!
//! ## Rust concepts used here
//! - `#[cfg(not(target_arch = "wasm32"))]` compiles the folder search only for desktop builds; the
//!   web build gets a version that finds nothing.
//! - `Path::components()` walks a path piece by piece, which makes a relative path without string
//!   tricks.
//!
//! ## Upstream touch points
//! - `deckcraft_engine::io::read_file`, `deckcraft_engine::file_access::check_read`.

use std::path::{Component, Path, PathBuf};

use sha2::{Digest, Sha256};

use crate::kind::Source;
use crate::source::{self, Select};

/// A source found and read.
#[derive(Clone, Debug, PartialEq)]
pub struct Resolved {
    /// The path to store: relative to the deck's folder when the deck has one.
    pub path: String,
    /// The selected text.
    pub text: String,
    pub hash: String,
    /// Found by relinking, not at the stored path.
    pub relinked: bool,
}

/// Why a source couldn't be read.
#[derive(Clone, Debug, PartialEq)]
pub enum Unresolved {
    /// No readable file at the path, and none to relink to.
    Missing(String),
    /// The file is there but the selection isn't (a renamed region), or it isn't text.
    Selection(String),
}

impl std::fmt::Display for Unresolved {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Unresolved::Missing(m) | Unresolved::Selection(m) => f.write_str(m),
        }
    }
}

/// `sha256:<hex>` of `text`.
pub fn hash(text: &str) -> String {
    let digest = Sha256::digest(text.as_bytes());
    let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
    format!("sha256:{hex}")
}

/// The folder of the deck saved at `deck`.
pub fn deck_dir(deck: Option<&str>) -> Option<PathBuf> {
    deck.and_then(|d| Path::new(d).parent()).map(Path::to_path_buf)
}

/// `path` as the file system reads it: relative paths are taken from the deck's folder.
pub fn full(dir: Option<&Path>, path: &str) -> PathBuf {
    let p = Path::new(path);
    match dir {
        Some(dir) if p.is_relative() => dir.join(p),
        _ => p.to_path_buf(),
    }
}

/// `path` written relative to `dir` with `/`, or as it is when that isn't possible.
pub fn relative(dir: Option<&Path>, path: &Path) -> String {
    let as_text = |p: &Path| p.to_string_lossy().replace('\\', "/");
    let Some(dir) = dir else { return as_text(path) };
    if !path.is_absolute() || !dir.is_absolute() {
        return as_text(path);
    }
    let (a, b): (Vec<Component>, Vec<Component>) = (dir.components().collect(), path.components().collect());
    let same = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    if same == 0 {
        return as_text(path);
    }
    let mut out = PathBuf::new();
    for _ in same..a.len() {
        out.push("..");
    }
    for c in &b[same..] {
        out.push(c.as_os_str());
    }
    as_text(&out)
}

fn read(path: &Path, select: &Select) -> Result<String, Unresolved> {
    let shown = path.display().to_string();
    let bytes = deckcraft_engine::io::read_file(&shown).map_err(Unresolved::Missing)?;
    let text = String::from_utf8(bytes).map_err(|_| Unresolved::Selection(format!("{shown} is not a UTF-8 text file")))?;
    source::extract(&text, select).map_err(|e| Unresolved::Selection(format!("{shown}: {e}")))
}

/// Find and read `src` for a deck saved at `deck` (see the module notes for the order).
pub fn resolve(deck: Option<&str>, src: &Source) -> Result<Resolved, Unresolved> {
    let dir = deck_dir(deck);
    let at = full(dir.as_deref(), &src.path);
    let done = |path: &Path, text: String, relinked| Resolved { path: relative(dir.as_deref(), path), hash: hash(&text), text, relinked };
    match read(&at, &src.select) {
        Ok(text) => Ok(done(&at, text, false)),
        Err(Unresolved::Missing(why)) => {
            let name = Path::new(&src.path).file_name().map(|n| n.to_os_string());
            let found = match (name, dir.as_deref()) {
                (Some(name), Some(dir)) => same_name(dir, &name).into_iter().find_map(|p| read(&p, &src.select).ok().map(|t| (p, t))),
                _ => None,
            };
            found.map(|(p, text)| done(&p, text, true)).ok_or(Unresolved::Missing(why))
        }
        Err(other) => Err(other),
    }
}

/// Folders the relink search never enters.
#[cfg(not(target_arch = "wasm32"))]
const SKIP: [&str; 4] = ["target", "node_modules", "__pycache__", "venv"];

/// Files named `name` under `dir` (four levels at most, hidden and build folders skipped,
/// automation roots respected), nearest first.
#[cfg(not(target_arch = "wasm32"))]
fn same_name(dir: &Path, name: &std::ffi::OsStr) -> Vec<PathBuf> {
    const DEPTH: usize = 4;
    const MAX_ENTRIES: usize = 5000;
    let mut found = Vec::new();
    let mut level = vec![dir.to_path_buf()];
    let mut seen = 0;
    for _ in 0..=DEPTH {
        let mut next = Vec::new();
        for folder in level {
            if deckcraft_engine::file_access::check_read(&folder.display().to_string()).is_err() {
                continue;
            }
            let Ok(entries) = std::fs::read_dir(&folder) else { continue };
            for entry in entries.flatten() {
                seen += 1;
                if seen > MAX_ENTRIES {
                    return found;
                }
                let path = entry.path();
                let file_name = entry.file_name();
                let hidden = file_name.to_string_lossy().starts_with('.');
                match entry.file_type() {
                    Ok(t) if t.is_dir() && !hidden && !SKIP.iter().any(|s| file_name == *s) => next.push(path),
                    Ok(t) if t.is_file() && file_name == name => found.push(path),
                    _ => {}
                }
            }
        }
        level = next;
    }
    found
}

#[cfg(target_arch = "wasm32")]
fn same_name(_dir: &Path, _name: &std::ffi::OsStr) -> Vec<PathBuf> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Map;

    fn src(path: &str, select: Select) -> Source {
        Source { path: path.into(), select, hash: None, other: Map::new() }
    }

    #[test]
    fn relative_paths_climb_out_of_the_deck_folder_when_needed() {
        let dir = Path::new("/lessons/week1");
        assert_eq!(relative(Some(dir), Path::new("/lessons/week1/src/a.py")), "src/a.py");
        assert_eq!(relative(Some(dir), Path::new("/lessons/shared/b.py")), "../shared/b.py");
        assert_eq!(relative(None, Path::new("/x/y.py")), "/x/y.py");
    }

    #[test]
    fn a_file_next_to_the_deck_is_read_and_a_moved_one_is_relinked() {
        let root = std::env::temp_dir().join(format!("edu-file-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("src/deep")).unwrap();
        let deck = root.join("lesson.deckcraft").display().to_string();
        std::fs::write(root.join("src/a.py"), "#region r\nx = 1\n#endregion\n").unwrap();
        let region = Select::Region { region: "r".into() };

        let found = resolve(Some(&deck), &src("src/a.py", region.clone())).unwrap();
        assert_eq!((found.path.as_str(), found.text.as_str(), found.relinked), ("src/a.py", "x = 1\n", false));
        assert_eq!(found.hash, hash("x = 1\n"));

        std::fs::rename(root.join("src/a.py"), root.join("src/deep/a.py")).unwrap();
        let moved = resolve(Some(&deck), &src("src/a.py", region.clone())).unwrap();
        assert_eq!((moved.path.as_str(), moved.relinked), ("src/deep/a.py", true));

        std::fs::write(root.join("src/deep/a.py"), "y = 2\n").unwrap();
        assert!(matches!(resolve(Some(&deck), &src("src/deep/a.py", region.clone())), Err(Unresolved::Selection(_))));
        std::fs::remove_file(root.join("src/deep/a.py")).unwrap();
        assert!(matches!(resolve(Some(&deck), &src("src/a.py", region)), Err(Unresolved::Missing(_))));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn equal_texts_hash_equally_and_any_change_shows() {
        assert_eq!(hash("a\n"), hash("a\n"));
        assert_ne!(hash("a\n"), hash("a \n"));
        assert!(hash("").starts_with("sha256:"));
    }
}
