//! # scan — the presentations under a course folder, in the course's order

use std::cmp::Ordering;
use std::path::Path;

use serde::Serialize;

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
