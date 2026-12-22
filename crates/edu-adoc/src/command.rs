//! # command — `edu.importAsciidoc` and `edu.importAsciidocFolder` (F11c, D-083)
//!
//! - `edu.importAsciidoc {path, target?}` reads one lesson, builds it as a new document and
//!   saves it (beside the lesson by default, same name, `.deckcraft`). The new deck stays open.
//! - `edu.importAsciidocFolder {source, target}` imports every `.adoc` under `source` into the
//!   same relative place under `target`, closing each deck once saved. Style files (a folder named
//!   `styles`, names starting with `_`, `README`, notebook checkpoints) are passed over.
//!
//! Neither overwrites a file: a deck already there is reported and left alone.

use std::path::{Path, PathBuf};

use deckcraft_engine::cmd::{CommandSpec, always};
use deckcraft_engine::{EngineError, Session};
use serde_json::{Value, json};

use crate::build::{self, Place};
use crate::parse;

const IMPORT: &str = "edu.importAsciidoc";
const FOLDER: &str = "edu.importAsciidocFolder";
/// Most lessons one folder import reads.
const MAX_LESSONS: usize = 500;
/// Largest lesson read, in bytes.
const MAX_BYTES: u64 = 4 << 20;

pub(crate) fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec {
            id: IMPORT,
            label: "Import AsciiDoc Lesson",
            menu: &[],
            shortcut: None,
            params: "{path: .adoc lesson, target?: .deckcraft to write (default: beside the lesson, same name; never overwritten)} → {path, title, slides, elements: {kind: n}, skipped: [{line, what}], missing: [file], failed: [step]} (a new document, left open; nothing in the lesson is run; desktop only)",
            enabled: always,
            run: import,
            journal: true,
            undoable: false,
        },
        CommandSpec {
            id: FOLDER,
            label: "Import AsciiDoc Folder",
            menu: &[],
            shortcut: None,
            params: "{source: folder of .adoc lessons, target: folder for the decks (same tree)} → {decks: [{lesson, path, slides, skipped, missing, failed}], existing: [path], errors: [{lesson, error}]} (desktop only)",
            enabled: always,
            run: folder,
            journal: true,
            undoable: false,
        },
    ]
}

fn bad(cmd: &str, msg: impl std::fmt::Display) -> EngineError {
    EngineError::BadParams { cmd: cmd.into(), msg: msg.to_string() }
}

fn path_param(cmd: &str, p: &Value, key: &str) -> deckcraft_engine::Result<Option<PathBuf>> {
    match p.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) if !s.trim().is_empty() => Ok(Some(PathBuf::from(s.trim()))),
        Some(_) => Err(bad(cmd, format!("`{key}` must be a path"))),
    }
}

fn absolute(p: &Path) -> PathBuf {
    std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf())
}

/// Import `lesson` into `target`: read, build in a new document, save. The document stays open.
fn import_one(s: &mut Session, cmd: &str, lesson: &Path, target: &Path) -> deckcraft_engine::Result<Value> {
    deckcraft_engine::file_access::check_read(&lesson.to_string_lossy()).map_err(|e| bad(cmd, e))?;
    let size = std::fs::metadata(lesson).map_err(|e| bad(cmd, format!("{}: {e}", lesson.display())))?.len();
    if size > MAX_BYTES {
        return Err(bad(cmd, format!("{} is larger than {} MB", lesson.display(), MAX_BYTES >> 20)));
    }
    let text = std::fs::read_to_string(lesson).map_err(|e| bad(cmd, format!("{}: {e}", lesson.display())))?;
    if target.exists() {
        return Err(bad(cmd, format!("{} exists already: choose another target", target.display())));
    }
    let doc = parse::parse(&text);
    let lesson_dir = absolute(lesson.parent().unwrap_or(Path::new(".")));
    let deck_dir = absolute(target.parent().unwrap_or(Path::new(".")));
    std::fs::create_dir_all(&deck_dir).map_err(|e| bad(cmd, format!("{}: {e}", deck_dir.display())))?;
    let images = doc.attrs.get("imagesdir").filter(|d| !d.contains('{')).map(|d| lesson_dir.join(d));
    s.execute("file.new", &json!({}))?;
    // Saved first, so file-backed blocks and launch buttons have a folder to be relative to.
    s.execute("file.saveAs", &json!({"path": target.to_string_lossy()}))?;
    let report = build::build(s, &doc, &Place { lesson_dir, deck_dir, images });
    s.execute("file.save", &json!({}))?;
    let skipped: Vec<Value> = doc.skipped.iter().map(|k| json!({"line": k.line, "what": k.what})).collect();
    Ok(json!({
        "path": target.to_string_lossy(),
        "title": doc.title,
        "slides": report.slides,
        "elements": report.elements,
        "skipped": skipped,
        "missing": report.missing,
        "failed": report.failed,
    }))
}

fn import(s: &mut Session, p: &Value) -> deckcraft_engine::Result<Value> {
    if cfg!(target_arch = "wasm32") {
        return Err(bad(IMPORT, "importing a lesson needs the desktop app"));
    }
    let lesson = path_param(IMPORT, p, "path")?.ok_or_else(|| bad(IMPORT, "`path` (an .adoc lesson) is required"))?;
    let target = path_param(IMPORT, p, "target")?.unwrap_or_else(|| lesson.with_extension("deckcraft"));
    import_one(s, IMPORT, &lesson, &target)
}

/// Whether a file under the source folder is a lesson (not a style file, readme or checkpoint).
fn is_lesson(rel: &Path) -> bool {
    let name = rel.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let skipped_dir = rel.components().any(|c| {
        let c = c.as_os_str().to_string_lossy();
        c == "styles" || c.starts_with('.') || c == "build"
    });
    rel.extension().is_some_and(|e| e == "adoc") && !skipped_dir && !name.starts_with('_') && !name.eq_ignore_ascii_case("README.adoc")
}

/// The `.adoc` files under `dir`, relative to `root`, sorted.
fn lessons(root: &Path, dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = entries.flatten().map(|e| e.path()).collect();
    entries.sort();
    for path in entries {
        if out.len() >= MAX_LESSONS {
            return;
        }
        let Ok(rel) = path.strip_prefix(root) else { continue };
        if path.is_dir() {
            let name = rel.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            if !name.starts_with('.') && name != "styles" {
                lessons(root, &path, out);
            }
        } else if is_lesson(rel) {
            out.push(rel.to_path_buf());
        }
    }
}

fn folder(s: &mut Session, p: &Value) -> deckcraft_engine::Result<Value> {
    if cfg!(target_arch = "wasm32") {
        return Err(bad(FOLDER, "importing lessons needs the desktop app"));
    }
    let source = path_param(FOLDER, p, "source")?.ok_or_else(|| bad(FOLDER, "`source` (a folder of lessons) is required"))?;
    let target = path_param(FOLDER, p, "target")?.ok_or_else(|| bad(FOLDER, "`target` (a folder for the decks) is required"))?;
    deckcraft_engine::file_access::check_read(&source.to_string_lossy()).map_err(|e| bad(FOLDER, e))?;
    if !source.is_dir() {
        return Err(bad(FOLDER, format!("{} is not a folder", source.display())));
    }
    let mut found = Vec::new();
    lessons(&source, &source, &mut found);
    let (mut decks, mut existing, mut errors) = (Vec::new(), Vec::new(), Vec::new());
    for rel in found {
        let deck = target.join(&rel).with_extension("deckcraft");
        if deck.exists() {
            existing.push(json!(deck.to_string_lossy()));
            continue;
        }
        match import_one(s, FOLDER, &source.join(&rel), &deck) {
            Ok(r) => {
                decks.push(json!({
                    "lesson": rel.to_string_lossy(), "path": r["path"], "slides": r["slides"],
                    "skipped": r["skipped"].as_array().map_or(0, Vec::len), "missing": r["missing"], "failed": r["failed"],
                }));
                let _ = s.execute("file.close", &json!({}));
            }
            Err(e) => errors.push(json!({"lesson": rel.to_string_lossy(), "error": e.to_string()})),
        }
    }
    Ok(json!({ "decks": decks, "existing": existing, "errors": errors }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn style_files_readmes_and_checkpoints_are_not_lessons() {
        assert!(is_lesson(Path::new("Ch1/1.01.Intro.adoc")));
        for not in ["styles/IIM_style.adoc", "Ch2/_Seasonal.adoc", "README.adoc", "Ch1/.ipynb_checkpoints/a.adoc", "Ch1/a.py"] {
            assert!(!is_lesson(Path::new(not)), "{not}");
        }
    }
}
