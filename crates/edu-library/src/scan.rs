//! # scan — the presentations under a course folder, in the course's order
//!
//! Without a `library.toml` in the course folder, every presentation under it is listed, folder
//! by folder in natural order ([`scan`]). With one, its groups and their presentations, in the
//! file's order, are the library ([`list`]); [`tree_text`] writes such a file from a list
//! (FORMATS.md §7, D-091).

use std::cmp::Ordering;
use std::path::{Component, Path};

use serde::{Deserialize, Serialize};

/// The extension of the presentations a library lists.
pub const EXTENSION: &str = "deckcraft";
/// Folders deep a scan goes below the course folder.
const MAX_DEPTH: usize = 8;
/// Presentations a library lists at most.
pub const MAX_DECKS: usize = 5000;

/// One presentation of a library.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Deck {
    /// From the course folder, with `/` between folders.
    pub path: String,
    /// Its folder from the course folder (`""` at the top).
    pub folder: String,
    /// The file name without the extension.
    pub name: String,
}

/// The file in a course folder that orders its library.
pub const TREE: &str = "library.toml";

/// `library.toml`: groups of presentations, in order.
#[derive(Debug, Default, Deserialize, Serialize)]
struct Tree {
    #[serde(default)]
    group: Vec<Group>,
}

#[derive(Debug, Deserialize, Serialize)]
struct Group {
    name: String,
    /// Paths from the course folder, with `/` between folders.
    #[serde(default)]
    decks: Vec<String>,
}

/// The library of a course folder and where its order comes from.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Listing {
    pub decks: Vec<Deck>,
    /// `library.toml` or `folders`.
    pub order: &'static str,
    /// What was wrong with `library.toml`: a file that can't be read (the folders are listed
    /// instead) or presentations it names that are missing (left out).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub warning: Option<String>,
}

/// The library of `root`: as its `library.toml` orders it, else every presentation under it.
pub fn list(root: &Path) -> Listing {
    let file = root.join(TREE);
    let Ok(text) = std::fs::read_to_string(&file) else { return Listing { decks: scan(root), order: "folders", warning: None } };
    let tree: Tree = match toml::from_str(&text) {
        Ok(t) => t,
        Err(e) => {
            let warning = Some(format!("{TREE} can't be read, the folders are listed instead: {}", e.message()));
            return Listing { decks: scan(root), order: "folders", warning };
        }
    };
    let mut decks = Vec::new();
    let mut missing = Vec::new();
    for g in tree.group {
        for path in g.decks {
            let rel = Path::new(&path);
            let inside = !rel.is_absolute() && rel.components().all(|c| matches!(c, Component::Normal(_)));
            if !inside || !root.join(rel).is_file() {
                missing.push(path);
                continue;
            }
            let name = rel.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            if decks.len() < MAX_DECKS {
                decks.push(Deck { path, folder: g.name.clone(), name });
            }
        }
    }
    let warning =
        (!missing.is_empty()).then(|| format!("{TREE} names {} presentation(s) not in the folder, left out: {}", missing.len(), missing.join(", ")));
    Listing { decks, order: TREE, warning }
}

/// `decks` as the text of a `library.toml`: a group per folder, in the list's order.
pub fn tree_text(decks: &[Deck]) -> Result<String, String> {
    let mut tree = Tree::default();
    for d in decks {
        match tree.group.last_mut() {
            Some(g) if g.name == d.folder => g.decks.push(d.path.clone()),
            _ => tree.group.push(Group { name: d.folder.clone(), decks: vec![d.path.clone()] }),
        }
    }
    let body = toml::to_string_pretty(&tree).map_err(|e| e.to_string())?;
    Ok(format!(
        "# The lesson library's order (DeckCraft Edu). Move groups and presentations to reorder them,\n# rename a group, or delete a line to leave a presentation out. Paths are from this folder.\n\n{body}"
    ))
}

/// The presentations under `root`, folder by folder in natural order; hidden folders are skipped.
pub fn scan(root: &Path) -> Vec<Deck> {
    let mut out = Vec::new();
    walk(root, "", 0, &mut out);
    out.sort_by(|a, b| natural(&a.folder, &b.folder).then_with(|| natural(&a.name, &b.name)));
    out
}

fn walk(dir: &Path, rel: &str, depth: usize, out: &mut Vec<Deck>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        if out.len() >= MAX_DECKS {
            return;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        let path = entry.path();
        let joined = if rel.is_empty() { name.clone() } else { format!("{rel}/{name}") };
        if path.is_dir() {
            if depth < MAX_DEPTH {
                walk(&path, &joined, depth + 1, out);
            }
        } else if let Some(stem) = name.strip_suffix(&format!(".{EXTENSION}")) {
            out.push(Deck { path: joined, folder: rel.to_string(), name: stem.to_string() });
        }
    }
}

/// `a` against `b` as people number things: runs of digits by value, the rest ignoring case.
pub fn natural(a: &str, b: &str) -> Ordering {
    pieces(a).cmp(pieces(b)).then_with(|| a.cmp(b))
}

/// A name's pieces: a number, or text in lower case.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Piece {
    Number(u128),
    Text(String),
}

fn pieces(s: &str) -> impl Iterator<Item = Piece> + '_ {
    let mut rest = s;
    std::iter::from_fn(move || {
        let first = rest.chars().next()?;
        let digit = first.is_ascii_digit();
        let end = rest.find(|c: char| c.is_ascii_digit() != digit).unwrap_or(rest.len());
        let (run, tail) = rest.split_at(end);
        rest = tail;
        Some(match run.parse::<u128>() {
            Ok(n) if digit => Piece::Number(n),
            _ => Piece::Text(run.to_lowercase()),
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_sort_as_lessons_are_numbered() {
        let mut names = vec!["2.10.Vision3D", "2.9.Filters", "10.End", "2.01.Light", "Index", "2.99.History"];
        names.sort_by(|a, b| natural(a, b));
        assert_eq!(names, ["2.01.Light", "2.9.Filters", "2.10.Vision3D", "2.99.History", "10.End", "Index"]);
    }

    #[test]
    fn a_saved_tree_orders_the_library_and_a_hand_edit_wins_over_the_folders() {
        let root = std::env::temp_dir().join(format!("edu-library-tree-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for f in ["A/1.deckcraft", "A/2.deckcraft", "B/3.deckcraft"] {
            let p = root.join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, b"").unwrap();
        }
        let scanned = list(&root);
        assert_eq!(scanned.order, "folders");
        std::fs::write(root.join(TREE), tree_text(&scanned.decks).unwrap()).unwrap();
        assert_eq!(list(&root).decks, scanned.decks, "the saved tree lists the same as the folders");
        // Hand edit: B first, renamed; 1 left out; one that doesn't exist; one outside the folder.
        let edited = "[[group]]\nname = \"Second part\"\ndecks = [\"B/3.deckcraft\"]\n\n[[group]]\nname = \"A\"\ndecks = [\"A/2.deckcraft\", \"A/9.deckcraft\", \"../x.deckcraft\"]\n";
        std::fs::write(root.join(TREE), edited).unwrap();
        let l = list(&root);
        let paths: Vec<&str> = l.decks.iter().map(|d| d.path.as_str()).collect();
        assert_eq!(paths, ["B/3.deckcraft", "A/2.deckcraft"]);
        assert_eq!(l.decks[0].folder, "Second part");
        assert!(l.warning.as_deref().is_some_and(|w| w.contains("A/9.deckcraft") && w.contains("../x.deckcraft")), "{l:?}");
        std::fs::write(root.join(TREE), "[[group]\n").unwrap();
        let broken = list(&root);
        assert_eq!((broken.order, broken.decks.len()), ("folders", 3), "a broken file falls back to the folders");
        assert!(broken.warning.is_some());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_course_folder_lists_its_presentations_folder_by_folder_and_skips_hidden_ones() {
        let root = std::env::temp_dir().join(format!("edu-library-scan-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for f in ["Ch2/2.10.b.deckcraft", "Ch2/2.2.a.deckcraft", "Ch10/x.deckcraft", "Ch1/notes.txt", ".git/y.deckcraft", "top.deckcraft"] {
            let p = root.join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, b"").unwrap();
        }
        let paths: Vec<String> = scan(&root).into_iter().map(|d| d.path).collect();
        assert_eq!(paths, ["top.deckcraft", "Ch2/2.2.a.deckcraft", "Ch2/2.10.b.deckcraft", "Ch10/x.deckcraft"]);
        let _ = std::fs::remove_dir_all(&root);
    }
}
