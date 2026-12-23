//! # templates — the user's own presentation templates (B26, D-107)
//!
//! A template is a presentation file (`.deckcraft`, `.pptx`, `.potx`) in a templates folder: the
//! `templates` folder beside the user's `tools.toml` and the `templates` folder beside the
//! program (a portable copy carries its own). They are listed with DeckCraft's starter templates
//! on the New page and on Home.
//!
//! - `edu.templates` → `{folders, templates: [{name, path}]}`, by name.
//! - `edu.newFromTemplate {path}`: a new, untitled presentation made of the template (its theme,
//!   masters, layouts and slides); saving asks for a name, so the template stays as it is.

use std::path::{Path, PathBuf};

use deckcraft_engine::cmd::{CommandSpec, always};
use deckcraft_engine::{DocState, EngineError, Session};
use serde_json::{Value, json};

pub(crate) const LIST: &str = "edu.templates";
pub(crate) const NEW: &str = "edu.newFromTemplate";
/// Largest template read, in bytes.
const MAX_TEMPLATE: u64 = 256 << 20;
const EXTENSIONS: [&str; 3] = ["deckcraft", "pptx", "potx"];

pub(crate) fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec {
            id: LIST,
            label: "Your Templates",
            menu: &[],
            shortcut: None,
            params: "{} → {folders: [path], templates: [{name, path}]} (presentation files in the `templates` folder beside tools.toml and beside the program; desktop only)",
            enabled: always,
            run: list,
            journal: false,
            undoable: false,
        },
        CommandSpec {
            id: NEW,
            label: "New from Template",
            menu: &[],
            shortcut: None,
            params: "{path: a .deckcraft, .pptx or .potx file} → {document, slides, template} (a new untitled presentation made of the file; the file is not changed)",
            enabled: always,
            run: new_from,
            journal: true,
            undoable: false,
        },
    ]
}

fn bad(cmd: &str, msg: impl std::fmt::Display) -> EngineError {
    EngineError::BadParams { cmd: cmd.into(), msg: msg.to_string() }
}

/// The templates folders, the user's first.
pub fn folders() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = edu_tools::config::user_path().map(|p| p.with_file_name("templates")).into_iter().collect();
    if let Some(dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join("templates"))) {
        out.push(dir);
    }
    out
}

/// The template files in `dirs`, as (name, path), by name; a name in two folders is listed once.
fn found(dirs: &[PathBuf]) -> Vec<(String, PathBuf)> {
    let mut out: Vec<(String, PathBuf)> = Vec::new();
    for dir in dirs {
        let Ok(entries) = std::fs::read_dir(dir) else { continue };
        for path in entries.flatten().map(|e| e.path()) {
            let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
            let Some(name) = path.file_stem().map(|n| n.to_string_lossy().into_owned()) else { continue };
            if path.is_file() && EXTENSIONS.contains(&ext.as_str()) && !out.iter().any(|(n, _)| *n == name) {
                out.push((name, path));
            }
        }
    }
    out.sort_by_key(|(n, _)| n.to_lowercase());
    out
}

fn list(_: &mut Session, _: &Value) -> deckcraft_engine::Result<Value> {
    let dirs = if cfg!(target_arch = "wasm32") { Vec::new() } else { folders() };
    let templates: Vec<Value> = found(&dirs).into_iter().map(|(name, path)| json!({"name": name, "path": path.to_string_lossy()})).collect();
    Ok(json!({"folders": dirs.iter().map(|d| d.to_string_lossy()).collect::<Vec<_>>(), "templates": templates}))
}

fn new_from(s: &mut Session, p: &Value) -> deckcraft_engine::Result<Value> {
    let path =
        p.get("path").and_then(Value::as_str).filter(|v| !v.trim().is_empty()).ok_or_else(|| bad(NEW, "`path` (a template file) is required"))?;
    deckcraft_engine::file_access::check_read(path).map_err(|e| bad(NEW, e))?;
    let file = Path::new(path);
    let size = std::fs::metadata(file).map_err(|e| bad(NEW, format!("{path}: {e}")))?.len();
    if size > MAX_TEMPLATE {
        return Err(bad(NEW, format!("{path} is larger than 256 MB")));
    }
    let bytes = std::fs::read(file).map_err(|e| bad(NEW, format!("{path}: {e}")))?;
    let name = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let doc = deckcraft_engine::cmd::file::open_presentation(&name, &bytes)?;
    let slides = doc.slides.len();
    let title = s.next_untitled();
    let i = s.add_document(DocState::new(doc, None, title));
    Ok(json!({"document": i, "slides": slides, "template": file.file_stem().map(|n| n.to_string_lossy())}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_template_makes_an_untitled_presentation_and_stays_as_it_is() {
        let dir = std::env::temp_dir().join(format!("edu-templates-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        s.execute("slide.new", &json!({})).unwrap();
        let file = dir.join("Course.deckcraft");
        s.execute("file.saveAs", &json!({"path": file.to_string_lossy()})).unwrap();
        std::fs::write(dir.join("notes.txt"), "not a template").unwrap();
        let before = std::fs::read(&file).unwrap();
        let listed = found(std::slice::from_ref(&dir));
        assert_eq!(listed.len(), 1, "{listed:?}");
        let r = new_from(&mut s, &json!({"path": listed[0].1.to_string_lossy()})).unwrap();
        assert_eq!(r["slides"], 2);
        assert!(s.active().is_some_and(|d| d.path.is_none()), "untitled: saving asks for a name");
        assert_eq!(std::fs::read(&file).unwrap(), before, "the template is not changed");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
