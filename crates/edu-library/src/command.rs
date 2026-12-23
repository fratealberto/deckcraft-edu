//! # command — the library's commands (L2, D-091)
//!
//! - `edu.libraryOpen {root?}`: the presentations under `root` (remembered in the Edu settings
//!   folder, `library.json`), or under the folder remembered last.
//! - `edu.libraryContents {path}`: one presentation's chapters and slide titles, read from its
//!   file (a changed file is read again).
//! - `edu.librarySearch {query, limit?}`: presentations whose name, and slides whose title, hold
//!   every word of `query`.
//! - `edu.librarySaveTree {replace?}`: write the library's order as `library.toml` in the course
//!   folder, to edit by hand (it then orders the library).
//! - `edu.libraryGoTo {path, slide?}`: open the presentation (or bring it forward) and show
//!   `slide`.
//!
//! - `edu.exportLibraryBook {path, format?, lang?, folder?, title?}`: the library (or one folder of
//!   it) as one book, a level-1 chapter per presentation in the library's order (F15, D-093).
//!
//! - `edu.closeOldest {keep}`: close the presentations opened first until `keep` are open
//!   (never the active one nor one with unsaved changes).
//!
//! Paths are relative to the library's folder; `..` is refused.

use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::SystemTime;

use deckcraft_engine::cmd::{CommandSpec, always};
use deckcraft_engine::{EngineError, Session};
use edu_export::lesson::{Lesson, lesson};
use serde_json::{Value, json};

use crate::scan::{self, Deck};

const OPEN: &str = "edu.libraryOpen";
const CONTENTS: &str = "edu.libraryContents";
const SEARCH: &str = "edu.librarySearch";
const GO_TO: &str = "edu.libraryGoTo";
const SAVE: &str = "edu.librarySaveTree";
const BOOK: &str = "edu.exportLibraryBook";
/// Search hits answered when the caller gives no `limit`.
const HITS: usize = 50;
/// The settings file that remembers the library's folder.
const FILE: &str = "library.json";

/// Make the library's commands known.
pub fn register() -> Result<(), &'static str> {
    deckcraft_engine::register_specs(specs)
}

fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec {
            id: OPEN,
            label: "Open Lesson Library",
            menu: &[],
            shortcut: None,
            params: "{root?: course folder (remembered; default: the one remembered)} → {root, decks: [{path, folder, name}], order: library.toml|folders, warning?} (the presentations library.toml in the folder lists, in its order and groups; without it every .deckcraft under the folder, folder by folder in lesson order; desktop only)",
            enabled: always,
            run: open,
            journal: false,
            undoable: false,
        },
        CommandSpec {
            id: CONTENTS,
            label: "Lesson Contents",
            menu: &[],
            shortcut: None,
            params: "{path: presentation, from the library's folder} → {title, chapters: [{title, slides: [{index, title, hidden}]}]} (read from the file, which is not opened)",
            enabled: always,
            run: contents,
            journal: false,
            undoable: false,
        },
        CommandSpec {
            id: SEARCH,
            label: "Search Lessons",
            menu: &[],
            shortcut: None,
            params: "{query, limit?: n (default 50)} → {hits: [{path, name, slide: index|null, title}]} (presentations whose name, then slides whose title, hold every word; reads each presentation once)",
            enabled: always,
            run: search,
            journal: false,
            undoable: false,
        },
        CommandSpec {
            id: SAVE,
            label: "Save Library Tree",
            menu: &[],
            shortcut: None,
            params: "{replace?: bool (default false: an existing library.toml is kept)} → {path, decks} (writes the library as it is listed now to library.toml in the course folder: a group per folder; edit it to reorder, rename groups or leave lessons out)",
            enabled: always,
            run: save_tree,
            journal: true,
            undoable: false,
        },
        CommandSpec {
            id: GO_TO,
            label: "Go to Lesson",
            menu: &[],
            shortcut: None,
            params: "{path: presentation, from the library's folder, slide?: index (default 0)} → {document, slide, path} (opens it, or brings it forward when open, and shows the slide)",
            enabled: always,
            run: go_to,
            journal: true,
            undoable: false,
        },
        CommandSpec {
            id: BOOK,
            label: "Export Library as Book",
            menu: &[],
            shortcut: None,
            params: "{path: the file to write (.pdf, .html, .docx), format?: pdf|html|docx, lang?: language divs to keep (default: the first the notes use), folder?: only the presentations under this library folder, title?: (default: the library folder's name), paper?, orientation?} → {path, format, lessons, headings, floats, missing, pages?, warning?} (desktop; a level-1 chapter per presentation, in the library's order, its notes read as book text, FORMATS §8; figures numbered per chapter)",
            enabled: always,
            run: library_book,
            journal: false,
            undoable: false,
        },
        crate::course::spec(),
        crate::open_limit::spec(),
    ]
    .into_iter()
    .chain(crate::templates::specs())
    .collect()
}

/// The library (or its `folder`) as one book: each presentation read, turned into its chapter
/// and dropped before the next, so only the book is held at once.
fn library_book(_: &mut Session, p: &Value) -> deckcraft_engine::Result<Value> {
    let to = p.get("path").and_then(Value::as_str).filter(|t| !t.is_empty()).ok_or_else(|| bad(BOOK, "`path` must name the file to write"))?;
    let format = edu_export::Format::of(p.get("format").and_then(Value::as_str), to)
        .ok_or_else(|| bad(BOOK, "`format` must be pdf, html or docx (or the path's extension one of them)"))?;
    let paper = edu_export::paper(BOOK, p)?;
    let root = root(BOOK)?;
    let folder = p.get("folder").and_then(Value::as_str).unwrap_or("").trim_matches('/').to_string();
    if Path::new(&folder).components().any(|c| !matches!(c, Component::Normal(_))) {
        return Err(bad(BOOK, "`folder` must be a folder inside the library"));
    }
    let decks: Vec<Deck> = scan::list(&root)
        .decks
        .into_iter()
        .filter(|d| folder.is_empty() || d.folder == folder || d.folder.starts_with(&format!("{folder}/")))
        .collect();
    if decks.is_empty() {
        return Err(bad(BOOK, "no presentation in that part of the library"));
    }
    let lang = p.get("lang").and_then(Value::as_str).filter(|l| !l.is_empty()).map(str::to_string);
    let title = p.get("title").and_then(Value::as_str).filter(|t| !t.trim().is_empty()).map(str::to_string).unwrap_or_else(|| {
        let name = if folder.is_empty() { root.file_name() } else { Path::new(&folder).file_name() };
        name.map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
    });
    let mut book = edu_export::model::Book { title: title.clone(), ..Default::default() };
    for (k, deck) in decks.iter().enumerate() {
        let file = root.join(&deck.path);
        let doc = read_file(&file).map_err(|e| bad(BOOK, format!("{}: {e}", deck.path)))?;
        let l = lesson(&doc, &deck.name);
        let opts = edu_export::model::Options { lang: lang.clone(), shift: 1, base: file.parent().map(Path::to_path_buf), chapter: k };
        let part = edu_export::model::Part { doc: &doc, lesson: &l, base: opts.base.clone() };
        let chapter = edu_export::model::build_all(&title, &[part], &opts);
        // The first lesson that keeps a language decides it for the rest.
        if lang.is_none() && book.lang.is_none() {
            book.lang = chapter.lang;
        }
        book.blocks.extend(chapter.blocks);
        for m in chapter.missing {
            book.missing.push(format!("{}: {m}", deck.name));
        }
    }
    if book.lang.is_none() {
        book.lang = lang;
    }
    write(to, &book, format, paper, decks.len())
}

#[cfg(not(target_arch = "wasm32"))]
fn write(to: &str, book: &edu_export::model::Book, format: edu_export::Format, paper: (f64, f64), lessons: usize) -> deckcraft_engine::Result<Value> {
    let mut answer = edu_export::write_book(BOOK, book, to, format, paper, None)?;
    answer["lessons"] = json!(lessons);
    Ok(answer)
}

#[cfg(target_arch = "wasm32")]
fn write(_: &str, _: &edu_export::model::Book, _: edu_export::Format, _: (f64, f64), _: usize) -> deckcraft_engine::Result<Value> {
    Err(bad(BOOK, "the web build can't write files: export the book from the desktop app"))
}

fn bad(cmd: &str, msg: impl std::fmt::Display) -> EngineError {
    EngineError::BadParams { cmd: cmd.into(), msg: msg.to_string() }
}

/// The settings file, beside the user's `tools.toml`.
fn settings_file() -> Option<PathBuf> {
    edu_tools::config::user_path().and_then(|p| p.parent().map(|d| d.join(FILE)))
}

/// The folder remembered last.
fn remembered() -> Option<PathBuf> {
    let text = std::fs::read_to_string(settings_file()?).ok()?;
    let v: Value = serde_json::from_str(&text).ok()?;
    v["root"].as_str().filter(|r| !r.is_empty()).map(PathBuf::from)
}

fn remember(root: &Path) -> Result<(), String> {
    let Some(file) = settings_file() else { return Ok(()) };
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    std::fs::write(&file, json!({"root": root.to_string_lossy()}).to_string()).map_err(|e| format!("{}: {e}", file.display()))
}

/// The library's folder: the one remembered, which must still be a folder.
pub fn library_root() -> Result<PathBuf, String> {
    let root = remembered().ok_or("no lesson library is open: choose the course folder in the Lessons pane (edu.libraryOpen)")?;
    if !root.is_dir() {
        return Err(format!("the library's folder {} is gone", root.display()));
    }
    Ok(root)
}

fn root(cmd: &str) -> deckcraft_engine::Result<PathBuf> {
    library_root().map_err(|e| bad(cmd, e))
}

/// `rel` under the library's folder: a presentation there, never above it.
fn deck_path(cmd: &str, p: &Value) -> deckcraft_engine::Result<PathBuf> {
    let rel = p.get("path").and_then(Value::as_str).filter(|v| !v.trim().is_empty()).ok_or_else(|| bad(cmd, "`path` is required"))?;
    let rel = Path::new(rel.trim());
    if rel.is_absolute() || rel.components().any(|c| !matches!(c, Component::Normal(_))) {
        return Err(bad(cmd, "`path` must be a presentation inside the library's folder"));
    }
    let full = root(cmd)?.join(rel);
    deckcraft_engine::file_access::check_read(&full.to_string_lossy()).map_err(|e| bad(cmd, e))?;
    if !full.is_file() {
        return Err(bad(cmd, format!("{} is not in the library", rel.display())));
    }
    Ok(full)
}

fn open(_: &mut Session, p: &Value) -> deckcraft_engine::Result<Value> {
    let root = match p.get("root").and_then(Value::as_str).map(str::trim).filter(|r| !r.is_empty()) {
        Some(r) => {
            let r = PathBuf::from(r);
            deckcraft_engine::file_access::check_read(&r.to_string_lossy()).map_err(|e| bad(OPEN, e))?;
            if !r.is_dir() {
                return Err(bad(OPEN, format!("{} is not a folder", r.display())));
            }
            remember(&r).map_err(|e| bad(OPEN, e))?;
            r
        }
        None => root(OPEN)?,
    };
    let mut answer = serde_json::to_value(scan::list(&root)).map_err(|e| bad(OPEN, e))?;
    answer["root"] = json!(root.to_string_lossy());
    Ok(answer)
}

fn save_tree(_: &mut Session, p: &Value) -> deckcraft_engine::Result<Value> {
    let root = root(SAVE)?;
    let file = root.join(scan::TREE);
    let replace = p.get("replace").and_then(Value::as_bool).unwrap_or(false);
    if file.exists() && !replace {
        return Err(bad(SAVE, format!("{} exists already (edit it, or pass replace: true)", file.display())));
    }
    deckcraft_engine::file_access::check_write(&file.to_string_lossy()).map_err(|e| bad(SAVE, e))?;
    let decks = scan::list(&root).decks;
    let text = scan::tree_text(&decks).map_err(|e| bad(SAVE, e))?;
    std::fs::write(&file, text).map_err(|e| bad(SAVE, format!("{}: {e}", file.display())))?;
    Ok(json!({"path": file.to_string_lossy(), "decks": decks.len()}))
}

/// Read presentations, by file and its time of change.
type Cache = HashMap<PathBuf, (Option<SystemTime>, Lesson)>;
static READ: Mutex<Option<Cache>> = Mutex::new(None);

/// The lesson in `file`, read again only when the file changed.
fn read(cmd: &str, file: &Path) -> deckcraft_engine::Result<Lesson> {
    let changed = std::fs::metadata(file).and_then(|m| m.modified()).ok();
    let mut cache = READ.lock().unwrap_or_else(PoisonError::into_inner);
    let cache = cache.get_or_insert_with(HashMap::new);
    if let Some((when, l)) = cache.get(file)
        && *when == changed
    {
        return Ok(l.clone());
    }
    let loaded = read_file(file).map_err(|e| bad(cmd, format!("{}: {e}", file.display())))?;
    let title = file.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let l = lesson(&loaded, &title);
    cache.insert(file.to_path_buf(), (changed, l.clone()));
    Ok(l)
}

#[cfg(not(target_arch = "wasm32"))]
fn read_file(file: &Path) -> Result<deckcraft_engine::model::Presentation, EngineError> {
    deckcraft_engine::cmd::file::read_presentation_file(&file.to_string_lossy()).map(|f| f.doc)
}

#[cfg(target_arch = "wasm32")]
fn read_file(_: &Path) -> Result<deckcraft_engine::model::Presentation, EngineError> {
    Err(EngineError::Other("the lesson library is in the desktop app only".into()))
}

/// The contents a caller needs: chapters and slide titles (no notes, no elements).
fn outline(l: &Lesson) -> Value {
    let chapters: Vec<Value> = l
        .chapters
        .iter()
        .map(|c| {
            let slides: Vec<Value> = c.slides.iter().map(|s| json!({"index": s.index, "title": s.title, "hidden": s.hidden})).collect();
            json!({"title": c.title, "slides": slides})
        })
        .collect();
    json!({"title": l.title, "chapters": chapters})
}

fn contents(_: &mut Session, p: &Value) -> deckcraft_engine::Result<Value> {
    let file = deck_path(CONTENTS, p)?;
    Ok(outline(&read(CONTENTS, &file)?))
}

/// The contents of the library's presentation `rel` (as `edu.libraryContents` answers them),
/// for a caller outside a command (the slide show's Lessons panel).
pub fn contents_of(rel: &str) -> Result<Value, String> {
    let file = deck_path(CONTENTS, &json!({"path": rel})).map_err(|e| e.to_string())?;
    read(CONTENTS, &file).map(|l| outline(&l)).map_err(|e| e.to_string())
}

/// The library's presentations (as `edu.libraryOpen` lists them).
pub fn decks() -> Result<Vec<Deck>, String> {
    library_root().map(|r| scan::list(&r).decks)
}

/// What `edu.librarySearch` answers, for a caller outside a command.
pub fn search_for(query: &str, limit: usize) -> Result<Value, String> {
    search_in(query, limit).map_err(|e| e.to_string())
}

/// Does `text` hold every one of `words` (lower case)?
fn holds(text: &str, words: &[String]) -> bool {
    let text = text.to_lowercase();
    words.iter().all(|w| text.contains(w.as_str()))
}

fn search(_: &mut Session, p: &Value) -> deckcraft_engine::Result<Value> {
    let query = p.get("query").and_then(Value::as_str).unwrap_or_default();
    let limit = p.get("limit").and_then(Value::as_u64).map_or(HITS, |n| usize::try_from(n).unwrap_or(HITS).max(1));
    search_in(query, limit)
}

fn search_in(query: &str, limit: usize) -> deckcraft_engine::Result<Value> {
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    if words.is_empty() {
        return Err(bad(SEARCH, "`query` needs a word"));
    }
    let root = root(SEARCH)?;
    let decks: Vec<Deck> = scan::list(&root).decks;
    let mut hits: Vec<Value> =
        decks.iter().filter(|d| holds(&d.path, &words)).map(|d| json!({"path": d.path, "name": d.name, "slide": null, "title": d.name})).collect();
    for d in &decks {
        if hits.len() >= limit {
            break;
        }
        // A presentation that can't be read has no slides to find.
        let Ok(l) = read(SEARCH, &root.join(&d.path)) else { continue };
        for s in l.chapters.iter().flat_map(|c| &c.slides) {
            if holds(&s.title, &words) {
                hits.push(json!({"path": d.path, "name": d.name, "slide": s.index, "title": s.title}));
            }
        }
    }
    hits.truncate(limit);
    Ok(json!({"hits": hits}))
}

fn go_to(s: &mut Session, p: &Value) -> deckcraft_engine::Result<Value> {
    let file = deck_path(GO_TO, p)?;
    let slide = p.get("slide").and_then(Value::as_u64).unwrap_or(0);
    let opened = s.execute("file.open", &json!({"path": file.to_string_lossy()}))?;
    let count = s.doc()?.doc.slides.len() as u64;
    let slide = slide.min(count.saturating_sub(1));
    if count > 0 {
        s.execute("slide.go", &json!({"index": slide}))?;
    }
    Ok(json!({"document": opened["document"], "slide": slide, "path": file.to_string_lossy()}))
}
