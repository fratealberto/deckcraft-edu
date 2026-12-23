//! # command — `edu.lessonModel`, `edu.exportLessonFolder`, `edu.exportLessonHtml`, `edu.exportBook`
//! and `edu.exportLessonPdf` (the book as PDF, kept for scripts written before `edu.exportBook`)

use deckcraft_engine::cmd::{CommandSpec, has_doc};
use deckcraft_engine::{EngineError, Result, Session};
use serde_json::{Value, json};

use crate::lesson::lesson;

const MODEL: &str = "edu.lessonModel";
const FOLDER: &str = "edu.exportLessonFolder";
const HTML: &str = "edu.exportLessonHtml";
const PDF: &str = "edu.exportLessonPdf";
const BOOK: &str = "edu.exportBook";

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
        CommandSpec {
            id: PDF,
            label: "Export Lesson as Book PDF",
            menu: &[],
            shortcut: None,
            params: "{path: the .pdf to write, paper?: a4|letter|legal|a3 (default a4), orientation?: portrait|landscape, deck?: also save the laid-out pages as this .deckcraft, to touch up by hand} → {path, pages, slides, cited, unset: [{source, reason}], warning?} (desktop; the lesson as chapters: a level-1 heading per section-header slide or chapter, a level-2 heading per other visible slide, its notes; a notes paragraph naming an element label (code#1, fig#2…) is followed by that element, a slide whose notes name none shows its picture first; a bookmark per page)",
            enabled: has_doc,
            run: book_pdf,
            journal: false,
            undoable: false,
        },
        CommandSpec {
            id: BOOK,
            label: "Export Lesson as Book",
            menu: &[],
            shortcut: None,
            params: "{path: the file to write (.pdf, .html, .docx), format?: pdf|html|docx (default: from the extension), lang?: the notes' language divs to keep (it, en…; default: the first the notes use), paper?, orientation? (PDF and Word), deck? (PDF: also save the laid-out pages)} → {path, format, headings, floats, missing: [label or file], pages? (PDF), unset?, warning?} (desktop; the notes read as book text, FORMATS §8: headings, numbered figures, listings, tables and boxes placed with `![Caption](@label)` and cited with `@label`; HTML writes a folder beside the page for its pictures)",
            enabled: has_doc,
            run: export_book,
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

/// The book formats.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Pdf,
    Html,
    Docx,
}

impl Format {
    /// `name`, or else the extension of `path`.
    pub fn of(name: Option<&str>, path: &str) -> Option<Format> {
        let ext = std::path::Path::new(path).extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase);
        match name.map(str::to_ascii_lowercase).or(ext).as_deref() {
            Some("pdf") => Some(Format::Pdf),
            Some("html" | "htm") => Some(Format::Html),
            Some("docx" | "word") => Some(Format::Docx),
            _ => None,
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn name(self) -> &'static str {
        match self {
            Format::Pdf => "pdf",
            Format::Html => "html",
            Format::Docx => "docx",
        }
    }
}

/// Paper size in points from `paper` and `orientation` parameters.
pub fn paper(cmd: &str, p: &Value) -> Result<(f64, f64)> {
    let paper = p.get("paper").and_then(Value::as_str).unwrap_or("a4");
    let landscape = match p.get("orientation").and_then(Value::as_str).unwrap_or("portrait") {
        "portrait" => false,
        "landscape" => true,
        other => return Err(bad(cmd, format!("orientation “{other}” isn't portrait or landscape"))),
    };
    deckcraft_engine::pdf::paper_size(paper, landscape).ok_or_else(|| bad(cmd, format!("paper “{paper}” isn't one of a4, letter, legal, a3")))
}

/// Write `book` to `to` as `format`; `deck` (PDF) also saves the laid-out pages.
#[cfg(not(target_arch = "wasm32"))]
pub fn write_book(cmd: &str, book: &crate::model::Book, to: &str, format: Format, paper: (f64, f64), deck: Option<&str>) -> Result<Value> {
    deckcraft_engine::file_access::check_write(to).map_err(|e| bad(cmd, e))?;
    let headings = book.blocks.iter().filter(|b| matches!(b, crate::model::Block::Heading { .. })).count();
    let floats = book.blocks.iter().filter(|b| matches!(b, crate::model::Block::Float(_))).count();
    let mut answer = json!({"path": to, "format": format.name(), "headings": headings, "floats": floats, "missing": book.missing});
    let unset = match format {
        Format::Pdf => {
            let (pages, report) = crate::book::book(book, paper)?;
            std::fs::write(to, crate::book::pdf(&pages, &book.title)?).map_err(|e| bad(cmd, format!("{to}: {e}")))?;
            if let Some(deck) = deck.filter(|t| !t.is_empty()) {
                deckcraft_engine::file_access::check_write(deck).map_err(|e| bad(cmd, e))?;
                let bytes = deckcraft_engine::cmd::file::save_bytes(&pages, "deckcraft")?;
                std::fs::write(deck, bytes).map_err(|e| bad(cmd, format!("{deck}: {e}")))?;
            }
            answer["pages"] = json!(report.pages);
            answer["slides"] = json!(report.slides);
            answer["cited"] = json!(report.cited);
            report.unset
        }
        Format::Html => {
            let page_path = std::path::Path::new(to);
            let stem = page_path.file_stem().and_then(|n| n.to_str()).unwrap_or("book");
            let folder = format!("{stem}_files");
            let page = crate::html::book_page(book, &folder, None);
            if !page.files.is_empty() {
                let dir = page_path.with_file_name(&folder);
                std::fs::create_dir_all(&dir).map_err(|e| bad(cmd, format!("{}: {e}", dir.display())))?;
                for (name, bytes) in &page.files {
                    std::fs::write(dir.join(name), bytes).map_err(|e| bad(cmd, format!("{name}: {e}")))?;
                }
                answer["folder"] = json!(dir.display().to_string());
            }
            std::fs::write(to, page.html).map_err(|e| bad(cmd, format!("{to}: {e}")))?;
            page.unset
        }
        Format::Docx => {
            let (bytes, unset) = crate::docx::docx(book).map_err(|e| bad(cmd, e))?;
            std::fs::write(to, bytes).map_err(|e| bad(cmd, format!("{to}: {e}")))?;
            unset
        }
    };
    answer["unset"] = json!(unset.iter().map(|(source, reason)| json!({"source": source, "reason": reason})).collect::<Vec<_>>());
    if let Some((source, reason)) = unset.first() {
        answer["warning"] = json!(format!("{} formula(s) shown as source; first: ${source}$: {reason}", unset.len()));
    }
    if let Some(first) = book.missing.first() {
        let more = if book.missing.len() > 1 { format!(" and {} more", book.missing.len() - 1) } else { String::new() };
        let line = format!("the notes name {first}{more}, which the lesson lacks");
        answer["warning"] = json!(match answer["warning"].as_str() {
            Some(w) => format!("{w}; {line}"),
            None => line,
        });
    }
    Ok(answer)
}

/// The open lesson as a book, with the options of `p`.
#[cfg(not(target_arch = "wasm32"))]
fn lesson_book(s: &Session, p: &Value) -> Result<crate::model::Book> {
    let d = s.doc()?;
    let lesson = lesson(&d.doc, &d.title());
    let lang = p.get("lang").and_then(Value::as_str).filter(|l| !l.is_empty()).map(str::to_string);
    let base = d.path.as_deref().and_then(|x| std::path::Path::new(x).parent()).map(std::path::Path::to_path_buf);
    Ok(crate::model::build(&d.doc, &lesson, &crate::model::Options { lang, base, ..Default::default() }))
}

#[cfg(not(target_arch = "wasm32"))]
fn export_book(s: &mut Session, p: &Value) -> Result<Value> {
    let to = p.get("path").and_then(Value::as_str).filter(|t| !t.is_empty()).ok_or_else(|| bad(BOOK, "`path` must name the file to write"))?;
    let format = Format::of(p.get("format").and_then(Value::as_str), to)
        .ok_or_else(|| bad(BOOK, "`format` must be pdf, html or docx (or the path's extension one of them)"))?;
    let paper = paper(BOOK, p)?;
    let book = lesson_book(s, p)?;
    write_book(BOOK, &book, to, format, paper, p.get("deck").and_then(Value::as_str))
}

#[cfg(target_arch = "wasm32")]
fn export_book(_: &mut Session, _: &Value) -> Result<Value> {
    Err(bad(BOOK, "the web build can't write files: export the book from the desktop app"))
}

#[cfg(not(target_arch = "wasm32"))]
fn book_pdf(s: &mut Session, p: &Value) -> Result<Value> {
    let to = p.get("path").and_then(Value::as_str).filter(|t| !t.is_empty()).ok_or_else(|| bad(PDF, "`path` must name the PDF file to write"))?;
    let paper = paper(PDF, p)?;
    let book = lesson_book(s, p)?;
    write_book(PDF, &book, to, Format::Pdf, paper, p.get("deck").and_then(Value::as_str))
}

#[cfg(target_arch = "wasm32")]
fn book_pdf(_: &mut Session, _: &Value) -> Result<Value> {
    Err(bad(PDF, "the web build can't write files: export the book from the desktop app"))
}
