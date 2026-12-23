//! # command — `edu.importAsciidoc` and `edu.importAsciidocFolder` (F11c, D-083)
//!
//! - `edu.importAsciidoc {path, target?}` reads one lesson, builds it as a new document and
//!   saves it (beside the lesson by default, same name, `.deckcraft`). The new deck stays open.
//! - `edu.importAsciidocFolder {source, target}` imports every `.adoc` under `source` into the
//!   same relative place under `target`, closing each deck once saved. Style files (a folder named
//!   `styles`, names starting with `_`, `README`, notebook checkpoints) are passed over.
//!
//! Neither overwrites a file: a deck already there is reported and left alone.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use deckcraft_engine::cmd::{CommandSpec, always};
use deckcraft_engine::{EngineError, Session};
use serde_json::{Value, json};

use crate::build::{self, Look, Place};
use crate::css::{Sheet, Theme};
use crate::{chapter, parse, pre};

const IMPORT: &str = "edu.importAsciidoc";
const FOLDER: &str = "edu.importAsciidocFolder";
/// Most lessons one folder import reads.
const MAX_LESSONS: usize = 500;
/// Largest lesson read, in bytes.
const MAX_BYTES: u64 = 4 << 20;
/// How far up from the lesson the reveal.js theme and highlighter style are looked for.
const THEME_UP: usize = 5;
/// reveal.js's canvas when the lesson doesn't set one.
const CANVAS: (f64, f64) = (960.0, 700.0);
/// Largest picture downloaded, in bytes.
const MAX_PICTURE: u64 = 20 << 20;
/// Seconds a picture download may take.
const DOWNLOAD_S: u64 = 20;

pub(crate) fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec {
            id: IMPORT,
            label: "Import AsciiDoc Lesson",
            menu: &[],
            shortcut: None,
            params: "{path: .adoc lesson, target?: .deckcraft to write (default: beside the lesson, same name; never overwritten), attributes?: {name: value} (as Asciidoctor's -a, e.g. {\"mystyle\": \"\"}; .asciidoctorconfig files in the lesson's folder and above are read first), download_pictures?: bool (default true: pictures on the web are downloaded and put in the deck; false keeps them as links), aspect?: \"canvas\" | \"16:9\" | \"16:10\" | \"w:h\" (default canvas: the slides have the reveal.js canvas's shape; a wider ratio makes wider slides with the content centred and the background across, as reveal.js shows the lesson on such a screen), docs?: bool | env (default true: cvhelp/pyhelp/pydoc blocks are looked up, as edu.importDocs, with the tools.toml environment marked Default Python, else the first of the user's environments that has the module, which runs that interpreter; a name picks one environment; false leaves a note), chapters?: bool | [{path, lang}] (default true: chapter files beside the lesson, ita.adoc/it.adoc → it and eng.adoc/en.adoc → en, are merged into the slides' notes in book syntax: each section goes to the slide showing its pictures or with its title; the slide's own notes go in a ::: speaker div; slide pictures are labelled img#n), assets?: [folder | {from, to, link?: bool}] (folders of the lesson, or absolute, copied into the deck's folder first, files already there kept; the deck's code files, launch buttons and book pictures then point inside its own folder; with link, or link_assets: true for all, a link to the folder or file is made instead (a symbolic link, on Windows else a junction), copied when no link can be made), env?: environment or logical name (tools.toml [aliases]) its code blocks and launch buttons run in, search?: [folder] (a file the lesson names and that is not found beside it is looked for in these folders by its name, and used where it is)} → {path, title, slides, elements: {kind: n}, skipped: [{line, what}], missing: [file], failed: [step], shrunk: [slide (scale)], theme: file|null, chapters: [{path, lang, sections, slides}], copied: n, linked: n} (a new document, left open, laid out as the lesson's reveal.js theme and styles show it; no code of the lesson is run, only the documentation lookups above; desktop only)",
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
            params: "{source: folder of .adoc lessons, target: folder for the decks (same tree), attributes?: {name: value}, download_pictures?: bool, aspect?: ratio, docs?: bool | env} → {decks: [{lesson, path, slides, skipped, missing, failed, shrunk}], existing: [path], errors: [{lesson, error}]} (desktop only)",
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

/// `attributes: {name: value}` (a value may be `true` or empty: defined, no value).
fn attributes(cmd: &str, p: &Value) -> deckcraft_engine::Result<BTreeMap<String, String>> {
    match p.get("attributes") {
        None | Some(Value::Null) => Ok(BTreeMap::new()),
        Some(Value::Object(m)) => Ok(m
            .iter()
            .filter(|(_, v)| !matches!(v, Value::Bool(false) | Value::Null))
            .map(|(k, v)| (k.clone(), v.as_str().map_or_else(|| if v.is_boolean() { String::new() } else { v.to_string() }, str::to_string)))
            .collect()),
        Some(_) => Err(bad(cmd, "`attributes` must be an object of names and values")),
    }
}

/// Attributes set by `.asciidoctorconfig` files (the convention of Asciidoctor's editor
/// plugins) in the lesson's folder and the folders above it, the nearest winning; then `given`.
fn configured(lesson_dir: &Path, given: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let dirs: Vec<&Path> = lesson_dir.ancestors().take(THEME_UP).collect();
    for dir in dirs.into_iter().rev() {
        for name in [".asciidoctorconfig", ".asciidoctorconfig.adoc"] {
            let Some(text) = read_css(&dir.join(name)) else { continue };
            for line in text.lines() {
                let Some((name, value)) = line.trim().strip_prefix(':').and_then(|r| r.split_once(':')) else { continue };
                if name.is_empty() || name.contains(char::is_whitespace) {
                    continue;
                }
                match name.strip_suffix('!').or_else(|| name.strip_prefix('!')) {
                    Some(unset) => out.remove(unset),
                    None => out.insert(name.to_string(), value.trim().to_string()),
                };
            }
        }
    }
    out.extend(given.iter().map(|(k, v)| (k.clone(), v.clone())));
    out
}

/// The first of `names` found in `start` or a folder above it (a leading `/` or `../` is read
/// from each folder too: reveal.js paths are relative to the published page).
fn find_up(start: &Path, names: &[String]) -> Option<PathBuf> {
    for dir in start.ancestors().take(THEME_UP) {
        for name in names {
            let plain = name.trim_start_matches('/');
            let stripped: PathBuf = Path::new(plain).components().filter(|c| !matches!(c, std::path::Component::ParentDir)).collect();
            for p in [dir.join(plain), dir.join(stripped)] {
                if p.is_file() {
                    return Some(p);
                }
            }
        }
    }
    None
}

fn read_css(path: &Path) -> Option<String> {
    (std::fs::metadata(path).ok()?.len() <= MAX_BYTES).then(|| std::fs::read_to_string(path).ok()).flatten()
}

/// The lesson's look: the reveal.js theme its attributes name, then its own `<style>` CSS; the
/// theme file found, if any.
fn look_of(src: &pre::Source, lesson_dir: &Path) -> (Look, Option<PathBuf>) {
    let attr = |name: &str| src.attrs.get(name).map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
    let number = |name: &str| attr(name).and_then(|v| v.parse::<f64>().ok()).filter(|n| *n > 0.0);
    let canvas = (number("revealjs_width").unwrap_or(CANVAS.0), number("revealjs_height").unwrap_or(CANVAS.1));
    let mut sheet = Sheet::default();
    let dir = attr("revealjsdir").unwrap_or_else(|| "reveal.js".into());
    let name = attr("revealjs_theme").unwrap_or_else(|| "black".into());
    let theme_file = find_up(lesson_dir, &[format!("{dir}/dist/theme/{name}.css"), format!("{dir}/css/theme/{name}.css")]);
    if let Some((css, file)) = theme_file.as_ref().and_then(|f| Some((read_css(f)?, f))) {
        sheet.add(&css, file.parent().unwrap_or(lesson_dir));
    }
    for (css, base) in &src.css {
        sheet.add(css, base);
    }
    // Highlighted code on the highlighter theme's background: dark unless it says light.
    let dark = attr("highlightjs-theme")
        .and_then(|t| find_up(lesson_dir, &[t]))
        .and_then(|f| read_css(&f))
        .and_then(|css| {
            let mut hl = Sheet::default();
            hl.add(&css, lesson_dir);
            let bg = hl.get(".hljs", "background").or_else(|| hl.get(".hljs", "background-color"))?;
            crate::css::color(&bg)
        })
        .is_none_or(|[r, g, b]| 0.299 * f64::from(r) + 0.587 * f64::from(g) + 0.114 * f64::from(b) < 128.0);
    let mut theme = Theme::of(&sheet, canvas, dark);
    if let Some(m) = attr("revealjs_margin").and_then(|v| v.parse::<f64>().ok()).filter(|m| (0.0..1.0).contains(m)) {
        theme.margin = m;
    }
    let db = deckcraft_fonts::FontDb::global();
    let has = |f: &str| db.has_family(f);
    let first = |stack: &str| stack.split(',').next().unwrap_or_default().trim().trim_matches(['"', '\'']).to_string();
    let main = Theme::family(&theme.main_font, &has).unwrap_or_else(|| first(&theme.main_font));
    let heading = Theme::family(&theme.heading_font, &has).unwrap_or_else(|| main.clone());
    (Look { theme, sheet, main, heading, aspect: None }, theme_file)
}

/// Import `lesson` into `target`: read, build in a new document, save. The document stays open.
/// What the import commands take besides their paths.
struct Options {
    /// Attributes as given to Asciidoctor (`-a`).
    given: BTreeMap<String, String>,
    /// Pictures on the web are downloaded into the deck.
    download: bool,
    /// The Python environments documentation blocks may be looked up with, best first.
    docs: Vec<String>,
    /// Width over height of the slides (`None`: the lesson's canvas).
    aspect: Option<f64>,
    /// Chapter files merged into the notes: `None` finds them beside the lesson.
    chapters: Option<Vec<(PathBuf, String)>>,
    /// Folders (or files) copied, or linked, into the deck's folder first (from, relative to the
    /// lesson, or absolute; to, inside the deck's folder; whether a link, D-105).
    assets: Vec<Asset>,
    /// The environment its code blocks and launch buttons name.
    env: Option<String>,
    /// Folders files not found beside the lesson are looked for in, by name.
    search: Vec<PathBuf>,
}

/// Files and bytes an asset copy takes at most.
const MAX_ASSET_FILES: usize = 20_000;
const MAX_ASSET_BYTES: u64 = 2 << 30;

/// A folder or file of the lesson put in the deck's folder.
#[derive(Clone, Debug)]
struct Asset {
    from: PathBuf,
    to: PathBuf,
    /// A link to it instead of a copy (D-105).
    link: bool,
}

/// `assets: ["imgs", {from, to, link?}]`; `link_assets: true` links them all.
fn assets(cmd: &str, p: &Value) -> deckcraft_engine::Result<Vec<Asset>> {
    let Some(list) = p.get("assets").filter(|v| !v.is_null()) else { return Ok(Vec::new()) };
    let all = match p.get("link_assets") {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(_) => return Err(bad(cmd, "`link_assets` must be true or false")),
    };
    let list = list.as_array().ok_or_else(|| bad(cmd, "`assets` must be a list of folders or {from, to}"))?;
    let inside = |to: &Path| !to.as_os_str().is_empty() && to.components().all(|c| matches!(c, std::path::Component::Normal(_)));
    list.iter()
        .map(|a| {
            let (from, to, link) = match a {
                Value::String(f) => (PathBuf::from(f), PathBuf::from(f), all),
                Value::Object(_) => match (a.get("from").and_then(Value::as_str), a.get("to").and_then(Value::as_str)) {
                    (Some(f), Some(t)) => (PathBuf::from(f), PathBuf::from(t), a.get("link").and_then(Value::as_bool).unwrap_or(all)),
                    _ => return Err(bad(cmd, "an asset {from, to} needs both")),
                },
                _ => return Err(bad(cmd, "`assets` must be a list of folders or {from, to}")),
            };
            if !inside(&to) {
                return Err(bad(cmd, format!("asset `{}` must go to a folder inside the deck's folder", to.display())));
            }
            Ok(Asset { from, to, link })
        })
        .collect()
}

/// Copy the folder `from` into `to`, keeping files already there; `left` counts down the files
/// and bytes allowed. Links are not followed.
fn copy_tree(from: &Path, to: &Path, left: &mut (usize, u64)) -> std::io::Result<usize> {
    let mut copied = 0;
    std::fs::create_dir_all(to)?;
    let mut entries: Vec<_> = std::fs::read_dir(from)?.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let kind = e.file_type()?;
        let name = e.file_name();
        if name.to_string_lossy().starts_with('.') || name == "__pycache__" {
            continue;
        }
        let dest = to.join(&name);
        if kind.is_dir() {
            copied += copy_tree(&e.path(), &dest, left)?;
        } else if kind.is_file() && !dest.exists() {
            let size = e.metadata()?.len();
            if left.0 == 0 || size > left.1 {
                return Err(std::io::Error::other("the assets are larger than an import copies"));
            }
            std::fs::copy(e.path(), &dest)?;
            *left = (left.0 - 1, left.1 - size);
            copied += 1;
        }
    }
    Ok(copied)
}

/// Chapter files beside a lesson and their languages (`ita.adoc` → it).
const CHAPTER_FILES: [(&str, &str); 4] = [("ita.adoc", "it"), ("it.adoc", "it"), ("eng.adoc", "en"), ("en.adoc", "en")];

fn is_chapter_file(path: &Path) -> bool {
    path.file_name().is_some_and(|n| CHAPTER_FILES.iter().any(|(f, _)| n.eq_ignore_ascii_case(f)))
}

/// The one lesson in `dir` that is not a chapter file, if there is exactly one: its chapters are
/// its own. With several (`P1.adoc`, `P2.adoc`), whose chapter is whose is not known.
fn sole_lesson(dir: &Path) -> Option<PathBuf> {
    let mut found = std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file() && !is_chapter_file(p) && p.file_name().is_some_and(|n| is_lesson(Path::new(n))));
    let one = found.next()?;
    found.next().is_none().then_some(one)
}

/// The chapter files found beside `lesson` when it is the only lesson in its folder.
fn chapters_beside(lesson: &Path) -> Vec<(PathBuf, String)> {
    let dir = lesson.parent().unwrap_or(Path::new("."));
    if is_chapter_file(lesson) || sole_lesson(dir).is_none() {
        return Vec::new();
    }
    CHAPTER_FILES.iter().map(|(f, l)| (dir.join(f), l.to_string())).filter(|(p, _)| p.is_file() && p.file_name() != lesson.file_name()).collect()
}

impl Options {
    fn of(cmd: &str, p: &Value) -> deckcraft_engine::Result<Options> {
        let download = match p.get("download_pictures") {
            None | Some(Value::Null) => true,
            Some(Value::Bool(b)) => *b,
            Some(_) => return Err(bad(cmd, "`download_pictures` must be true or false")),
        };
        // Documentation runs the user's own interpreters, never one the lesson names (D-089): the
        // Default Python first, then the others until one has the module (D-101); `docs: false`
        // leaves notes, a name picks one environment.
        let docs = match p.get("docs") {
            None | Some(Value::Null) | Some(Value::Bool(true)) => docs_envs(),
            Some(Value::Bool(false)) => Vec::new(),
            Some(Value::String(env)) if !env.trim().is_empty() => vec![env.trim().to_string()],
            Some(_) => return Err(bad(cmd, "`docs` must be true, false or a Python environment's name")),
        };
        let aspect = match p.get("aspect").and_then(Value::as_str).map(str::trim) {
            None | Some("") | Some("canvas") => None,
            Some(a) => {
                let (w, h) = a
                    .split_once(':')
                    .and_then(|(w, h)| Some((w.trim().parse::<f64>().ok()?, h.trim().parse::<f64>().ok()?)))
                    .ok_or_else(|| bad(cmd, format!("`aspect` must be \"canvas\" or a ratio like \"16:9\", not `{a}`")))?;
                if !(w > 0.0 && h > 0.0 && (0.5..=4.0).contains(&(w / h))) {
                    return Err(bad(cmd, format!("`aspect` {a} is not a screen's shape")));
                }
                Some(w / h)
            }
        };
        let search: Vec<PathBuf> = match p.get("search") {
            None | Some(Value::Null) => Vec::new(),
            Some(Value::Array(a)) => a.iter().filter_map(Value::as_str).map(PathBuf::from).collect(),
            Some(_) => return Err(bad(cmd, "`search` must be a list of folders")),
        };
        for d in &search {
            deckcraft_engine::file_access::check_read(&d.to_string_lossy()).map_err(|e| bad(cmd, e))?;
        }
        let env = p.get("env").and_then(Value::as_str).map(str::trim).filter(|e| !e.is_empty()).map(str::to_string);
        let chapters = match p.get("chapters") {
            None | Some(Value::Null) | Some(Value::Bool(true)) => None,
            Some(Value::Bool(false)) => Some(Vec::new()),
            Some(Value::Array(list)) => Some(
                list.iter()
                    .map(|c| match (c.get("path").and_then(Value::as_str), c.get("lang").and_then(Value::as_str)) {
                        (Some(path), Some(lang)) if !lang.trim().is_empty() => Ok((PathBuf::from(path), lang.trim().to_lowercase())),
                        _ => Err(bad(cmd, "each of `chapters` needs a `path` and a `lang`")),
                    })
                    .collect::<deckcraft_engine::Result<Vec<_>>>()?,
            ),
            Some(_) => return Err(bad(cmd, "`chapters` must be true, false or a list of {path, lang}")),
        };
        Ok(Options { given: attributes(cmd, p)?, download, docs, aspect, chapters, assets: assets(cmd, p)?, env, search })
    }
}

/// The user's environment marked Default Python, if any.
fn docs_envs() -> Vec<String> {
    edu_tools::config::load().map(|t| t.docs_envs(&edu_tools::platform::host())).unwrap_or_default()
}

/// Pictures on the web (and slide backgrounds) downloaded into a temporary folder, each address
/// once, and named by their file there; an address that fails stays (a link) and is listed.
fn download_pictures(doc: &mut parse::Doc, failed: &mut Vec<String>) {
    use std::hash::{Hash, Hasher};
    let dir = std::env::temp_dir().join("deckcraft-edu-web");
    let mut local = |url: &str| -> Option<String> {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        url.hash(&mut h);
        let ext = url
            .split(['?', '#'])
            .next()
            .and_then(|u| u.rsplit_once('.'))
            .map(|(_, e)| e.to_ascii_lowercase())
            .filter(|e| e.len() <= 4 && e.bytes().all(|b| b.is_ascii_alphanumeric()));
        let file = dir.join(format!("{:016x}.{}", h.finish(), ext.as_deref().unwrap_or("img")));
        if file.is_file() {
            return Some(file.to_string_lossy().into_owned());
        }
        let got = edu_tools::web::get(url, MAX_PICTURE, std::time::Duration::from_secs(DOWNLOAD_S)).and_then(|bytes| {
            // Only pictures: a web page in their place (a sign-in, a missing file) is refused.
            let svg = bytes.get(..bytes.len().min(4096)).is_some_and(|b| String::from_utf8_lossy(b).contains("<svg"));
            if image::guess_format(&bytes).is_err() && !svg {
                return Err("not a picture".to_string());
            }
            std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&file, &bytes)).map_err(|e| e.to_string())
        });
        match got {
            Ok(()) => Some(file.to_string_lossy().into_owned()),
            Err(why) => {
                failed.push(format!("{url} ({why})"));
                None
            }
        }
    };
    for slide in &mut doc.slides {
        if let Some(bg) = slide.background.as_mut().filter(|b| edu_tools::web::is_url(b))
            && let Some(file) = local(bg)
        {
            *bg = file;
        }
        for item in slide.boxes.iter_mut().flat_map(|b| b.items.iter_mut()) {
            if let parse::Item::Picture { path, .. } = item
                && edu_tools::web::is_url(path)
                && let Some(file) = local(path)
            {
                *path = file;
            }
        }
    }
}

fn import_one(s: &mut Session, cmd: &str, lesson: &Path, target: &Path, opts: &Options) -> deckcraft_engine::Result<Value> {
    deckcraft_engine::file_access::check_read(&lesson.to_string_lossy()).map_err(|e| bad(cmd, e))?;
    let size = std::fs::metadata(lesson).map_err(|e| bad(cmd, format!("{}: {e}", lesson.display())))?.len();
    if size > MAX_BYTES {
        return Err(bad(cmd, format!("{} is larger than {} MB", lesson.display(), MAX_BYTES >> 20)));
    }
    let text = std::fs::read_to_string(lesson).map_err(|e| bad(cmd, format!("{}: {e}", lesson.display())))?;
    if target.exists() {
        return Err(bad(cmd, format!("{} exists already: choose another target", target.display())));
    }
    let lesson_dir = absolute(lesson.parent().unwrap_or(Path::new(".")));
    let src = pre::expand(&absolute(lesson), &text, &configured(&lesson_dir, &opts.given));
    let mut doc = parse::parse(&src.text);
    let mut unloaded = Vec::new();
    if opts.download {
        download_pictures(&mut doc, &mut unloaded);
    }
    let (mut look, theme_file) = look_of(&src, &lesson_dir);
    look.aspect = opts.aspect;
    let deck_dir = absolute(target.parent().unwrap_or(Path::new(".")));
    std::fs::create_dir_all(&deck_dir).map_err(|e| bad(cmd, format!("{}: {e}", deck_dir.display())))?;
    let images = src.attrs.get("imagesdir").filter(|d| !d.contains('{')).map(|d| lesson_dir.join(d));
    let mut left = (MAX_ASSET_FILES, MAX_ASSET_BYTES);
    let (mut copied, mut linked) = (0, 0);
    for a in &opts.assets {
        let from = lesson_dir.join(&a.from);
        let to = deck_dir.join(&a.to);
        deckcraft_engine::file_access::check_read(&from.to_string_lossy()).map_err(|e| bad(cmd, e))?;
        deckcraft_engine::file_access::check_write(&to.to_string_lossy()).map_err(|e| bad(cmd, e))?;
        if !from.exists() || (!a.link && !from.is_dir()) {
            unloaded.push(from.to_string_lossy().into_owned());
            continue;
        }
        // A link when asked and possible; a folder that cannot be linked is copied.
        if a.link {
            match edu_tools::link::make(&from, &to) {
                Ok(edu_tools::link::Made::Linked) => {
                    linked += 1;
                    continue;
                }
                Ok(edu_tools::link::Made::Kept) => continue,
                Err(_) if from.is_dir() => {}
                Err(e) => return Err(bad(cmd, format!("{}: {e}", to.display()))),
            }
        }
        copied += copy_tree(&from, &to, &mut left).map_err(|e| bad(cmd, format!("{}: {e}", from.display())))?;
    }
    s.execute("file.new", &json!({}))?;
    // Saved first, so file-backed blocks and launch buttons have a folder to be relative to.
    s.execute("file.saveAs", &json!({"path": target.to_string_lossy()}))?;
    let mut report = build::build(
        s,
        &doc,
        &Place {
            lesson_dir,
            deck_dir: deck_dir.clone(),
            images,
            docs: opts.docs.clone(),
            own: !opts.assets.is_empty(),
            env: opts.env.clone(),
            search: opts.search.clone(),
        },
        &look,
    );
    let files = opts.chapters.clone().unwrap_or_else(|| chapters_beside(lesson));
    let merged = merge_chapters(s, cmd, &files, &deck_dir, &opts.given, &mut report)?;
    s.execute("file.save", &json!({}))?;
    report.missing.extend(src.missing);
    report.missing.extend(unloaded);
    let skipped: Vec<Value> = doc.skipped.iter().map(|k| json!({"line": k.line, "what": k.what})).collect();
    Ok(json!({
        "path": target.to_string_lossy(),
        "title": doc.title,
        "slides": report.slides,
        "elements": report.elements,
        "skipped": skipped,
        "missing": report.missing,
        "failed": report.failed,
        "shrunk": report.shrunk,
        "theme": theme_file.map(|f| f.to_string_lossy().to_string()),
        "chapters": merged,
        "copied": copied,
        "linked": linked,
    }))
}

/// Merge the chapter `files` (path, language) into the notes of the deck just built.
fn merge_chapters(
    s: &mut Session,
    cmd: &str,
    files: &[(PathBuf, String)],
    deck_dir: &Path,
    given: &BTreeMap<String, String>,
    report: &mut build::Report,
) -> deckcraft_engine::Result<Vec<Value>> {
    let mut texts: Vec<Vec<(String, String)>> = vec![Vec::new(); report.made.len()];
    let mut answer = Vec::new();
    // The first chapter's alignment, for a translation with the same sections (whose titles and
    // pictures may not match the slides as the original's do).
    let mut first: Option<Vec<usize>> = None;
    for (path, lang) in files {
        deckcraft_engine::file_access::check_read(&path.to_string_lossy()).map_err(|e| bad(cmd, e))?;
        let Some(text) = std::fs::metadata(path).ok().filter(|m| m.len() <= MAX_BYTES).and_then(|_| std::fs::read_to_string(path).ok()) else {
            report.missing.push(path.to_string_lossy().into_owned());
            continue;
        };
        let dir = absolute(path.parent().unwrap_or(Path::new(".")));
        let src = pre::expand(&absolute(path), &text, &configured(&dir, given));
        let cdoc = parse::parse(&src.text);
        let images = src.attrs.get("imagesdir").filter(|d| !d.contains('{')).map(|d| dir.join(d));
        let place = Place { lesson_dir: dir, deck_dir: deck_dir.to_path_buf(), images, docs: Vec::new(), own: true, env: None, search: Vec::new() };
        let labels = &report.labels;
        let picture = |p: &str, caption: Option<&str>| {
            let caption = caption.unwrap_or_default();
            if let Some(label) = labels.get(&build::file_key(p)) {
                return format!("![{caption}](@{label})");
            }
            match place.find(p, true) {
                // A placement names a file inside the deck's folder (FORMATS §8).
                Some((_, rel)) if !rel.contains("..") && !rel.contains(char::is_whitespace) => format!("![{caption}]({rel})"),
                _ => format!("*Picture:* {caption} (`{p}`)"),
            }
        };
        let code = |item: &parse::Item| build::code_text(&place, item);
        let sections = chapter::sections(&cdoc, &picture, &code);
        let at = match &first {
            Some(f) if f.len() == sections.len() => f.clone(),
            _ => chapter::align(&sections, &report.made),
        };
        first.get_or_insert_with(|| at.clone());
        for (sec, j) in sections.iter().zip(&at) {
            let Some(slot) = texts.get_mut(*j) else { continue };
            match slot.iter_mut().find(|(l, _)| l == lang) {
                Some((_, md)) => {
                    md.push_str("\n\n");
                    md.push_str(&sec.md);
                }
                None => slot.push((lang.clone(), sec.md.clone())),
            }
        }
        let mut slides: Vec<usize> = at.clone();
        slides.dedup();
        answer.push(json!({"path": path.to_string_lossy(), "lang": lang, "sections": sections.len(), "slides": slides.len()}));
    }
    if texts.iter().all(Vec::is_empty) {
        return Ok(answer);
    }
    // Once the chapter is the book's text, every slide's own notes are the speaker's.
    for (j, t) in texts.iter().enumerate() {
        let notes = s.doc().ok().and_then(|d| d.doc.slides.get(j).map(|x| x.notes_text())).unwrap_or_default();
        if t.is_empty() && notes.trim().is_empty() {
            continue;
        }
        let p = json!({"index": j, "text": chapter::merge(&notes, t)});
        if let Err(e) = s.execute("slide.notes", &p) {
            report.failed.push(format!("notes of slide {}: {e}", j + 1));
        }
    }
    Ok(answer)
}

fn import(s: &mut Session, p: &Value) -> deckcraft_engine::Result<Value> {
    if cfg!(target_arch = "wasm32") {
        return Err(bad(IMPORT, "importing a lesson needs the desktop app"));
    }
    let lesson = path_param(IMPORT, p, "path")?.ok_or_else(|| bad(IMPORT, "`path` (an .adoc lesson) is required"))?;
    let target = path_param(IMPORT, p, "target")?.unwrap_or_else(|| lesson.with_extension("deckcraft"));
    import_one(s, IMPORT, &lesson, &target, &Options::of(IMPORT, p)?)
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
        } else if is_lesson(rel) && !(is_chapter_file(&path) && sole_lesson(dir).is_some()) {
            // A chapter file beside a lesson is merged into its notes, not a lesson of its own.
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
    let opts = Options::of(FOLDER, p)?;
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
        match import_one(s, FOLDER, &source.join(&rel), &deck, &opts) {
            Ok(r) => {
                decks.push(json!({
                    "lesson": rel.to_string_lossy(), "path": r["path"], "slides": r["slides"],
                    "skipped": r["skipped"].as_array().map_or(0, Vec::len), "missing": r["missing"], "failed": r["failed"], "shrunk": r["shrunk"],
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
    fn asciidoctorconfig_files_set_attributes_the_nearest_and_the_given_ones_winning() {
        let root = std::env::temp_dir().join(format!("edu-adoc-cfg-{}", std::process::id()));
        let lessons = root.join("Lessons/Ch1");
        std::fs::create_dir_all(&lessons).unwrap();
        std::fs::write(root.join(".asciidoctorconfig"), ":mystyle:\n:level: course\n:who: course\n").unwrap();
        std::fs::write(root.join("Lessons/.asciidoctorconfig"), ":level: lessons\n").unwrap();
        let given: BTreeMap<String, String> = [("who".to_string(), "me".to_string())].into();
        let attrs = configured(&lessons, &given);
        let _ = std::fs::remove_dir_all(&root);
        let get = |k: &str| attrs.get(k).map(String::as_str);
        assert_eq!((get("mystyle"), get("level"), get("who")), (Some(""), Some("lessons"), Some("me")));
    }

    #[test]
    fn style_files_readmes_and_checkpoints_are_not_lessons() {
        assert!(is_lesson(Path::new("Ch1/1.01.Intro.adoc")));
        for not in ["styles/IIM_style.adoc", "Ch2/_Seasonal.adoc", "README.adoc", "Ch1/.ipynb_checkpoints/a.adoc", "Ch1/a.py"] {
            assert!(!is_lesson(Path::new(not)), "{not}");
        }
    }
}
