//! # command — `edu.lessonModel` and `edu.exportLessonFolder`

use deckcraft_engine::cmd::{CommandSpec, has_doc};
use deckcraft_engine::{EngineError, Result, Session};
use serde_json::{Value, json};

use crate::lesson::lesson;

const MODEL: &str = "edu.lessonModel";
const FOLDER: &str = "edu.exportLessonFolder";
const HTML: &str = "edu.exportLessonHtml";

pub(crate) fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec {
            id: MODEL,
            label: "Lesson Model",
            menu: &[],
            shortcut: None,
            params: "{} → {title, chapters: [{title, slides: [{index, title, notes, hidden, elements: [{id, kind, name, files?}]}]}], files: [path]} (chapters are the sections; slides outside any section form a first chapter named after the lesson)",
            enabled: has_doc,
            run: model,
            journal: false,
            undoable: false,
        },
        CommandSpec {
            id: FOLDER,
            label: "Export Lesson Folder",
            menu: &[],
            shortcut: None,
            params: "{path: a new or empty folder} → {folder, deck, copied: [path], missing?: [path], outside?: [path]} (desktop; the saved presentation as it is now, plus the files its Edu elements use at the same relative paths; paths outside the deck's folder are listed, not copied)",
            enabled: has_doc,
            run: folder,
            journal: false,
            undoable: false,
        },
        CommandSpec {
            id: HTML,
            label: "Export Lesson as Web Page",
            menu: &[],
            shortcut: None,
            params: "{path: a new or empty folder, scale?: slide picture pixels per point (default 1.5)} → {folder, index, slides, unset: [{source, reason}], warning?} (desktop; index.html with contents, each visible slide's picture, its notes as text with formulas, its code blocks highlighted with a Copy button and its Markdown and documentation text; code runs only in the desktop app)",
            enabled: has_doc,
            run: html,
            journal: false,
            undoable: false,
        },
    ]
}

fn bad(cmd: &str, msg: impl std::fmt::Display) -> EngineError {
    EngineError::BadParams { cmd: cmd.into(), msg: msg.to_string() }
}

fn model(s: &mut Session, _: &Value) -> Result<Value> {
    let d = s.doc()?;
    let l = lesson(&d.doc, &d.title());
    let files = l.files();
    let mut answer = serde_json::to_value(&l).map_err(|e| bad(MODEL, e))?;
    answer["files"] = json!(files);
    Ok(answer)
}

#[cfg(not(target_arch = "wasm32"))]
fn folder(s: &mut Session, p: &Value) -> Result<Value> {
    use std::path::Path;
    let to = p.get("path").and_then(Value::as_str).filter(|t| !t.is_empty()).ok_or_else(|| bad(FOLDER, "`path` must name a folder"))?;
    let d = s.doc()?;
    let deck_path = d.path.as_deref().ok_or_else(|| bad(FOLDER, "save the presentation first: its files are found from its folder"))?;
    let deck = Path::new(deck_path);
    let from = deck.parent().ok_or_else(|| bad(FOLDER, "the presentation's folder is unknown"))?;
    // PowerPoint files stay PowerPoint; anything else is written as a .deckcraft.
    let format = match deck.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).as_deref() {
        Some(f @ ("pptx" | "potx" | "ppsx")) => f.to_string(),
        _ => "deckcraft".to_string(),
    };
    let stem = deck.file_stem().and_then(|n| n.to_str()).unwrap_or("lesson");
    let bytes = deckcraft_engine::cmd::file::save_bytes(&d.doc, &format)?;
    let files = lesson(&d.doc, &d.title()).files();
    let packed = crate::folder::pack(&bytes, &format!("{stem}.{format}"), from, &files, Path::new(to)).map_err(|e| bad(FOLDER, e))?;
    serde_json::to_value(packed).map_err(|e| bad(FOLDER, e))
}

#[cfg(target_arch = "wasm32")]
fn folder(_: &mut Session, _: &Value) -> Result<Value> {
    Err(bad(FOLDER, "the web build can't write folders: export the lesson folder from the desktop app"))
}

#[cfg(not(target_arch = "wasm32"))]
fn html(s: &mut Session, p: &Value) -> Result<Value> {
    use std::path::Path;
    let to = p.get("path").and_then(Value::as_str).filter(|t| !t.is_empty()).ok_or_else(|| bad(HTML, "`path` must name a folder"))?;
    let scale = p.get("scale").and_then(Value::as_f64).unwrap_or(1.5);
    if !(0.25..=4.0).contains(&scale) {
        return Err(bad(HTML, "`scale` must be between 0.25 and 4"));
    }
    let d = s.doc()?;
    let lesson = lesson(&d.doc, &d.title());
    let colors = edu_core::settings::Context::of(&d.doc).ok().and_then(|cx| cx.colors);
    let page = crate::html::page(&lesson, &d.doc, colors);
    let to = Path::new(to);
    crate::folder::fresh(to).map_err(|e| bad(HTML, e))?;
    std::fs::create_dir_all(to.join("slides")).map_err(|e| bad(HTML, e))?;
    let shown: Vec<usize> = lesson.chapters.iter().flat_map(|c| &c.slides).filter(|s| !s.hidden).map(|s| s.index).collect();
    for &i in &shown {
        let (png, ..) = deckcraft_engine::cmd::file::render_png(&d.doc, i, scale, false);
        std::fs::write(to.join(crate::html::picture_name(i)), png).map_err(|e| bad(HTML, e))?;
    }
    let index = to.join("index.html");
    std::fs::write(&index, &page.html).map_err(|e| bad(HTML, e))?;
    let unset: Vec<Value> = page.unset.iter().map(|(source, reason)| json!({"source": source, "reason": reason})).collect();
    let mut answer = json!({"folder": to.display().to_string(), "index": index.display().to_string(), "slides": shown.len(), "unset": unset});
    if let Some((source, reason)) = page.unset.first() {
        answer["warning"] = json!(format!("{} formula(s) in the notes shown as source; first: ${source}$: {reason}", page.unset.len()));
    }
    Ok(answer)
}

#[cfg(target_arch = "wasm32")]
fn html(_: &mut Session, _: &Value) -> Result<Value> {
    Err(bad(HTML, "the web build can't write folders: export the web page from the desktop app"))
}
