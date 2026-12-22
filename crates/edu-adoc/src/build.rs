//! # build — a parsed lesson made into a deck with the usual commands (F11c, D-083)
//!
//! [`layout`] decides where each item goes (a pure function, tested alone); [`build`] creates
//! the deck in the session: one slide per lesson slide (title-only layout, or section header
//! for a `==` slide that holds nothing), a section per `==`, speaker notes, and the items as
//! Edu elements. Files the lesson names (pictures, source files, programs) are looked for
//! beside the lesson, in its `imgs/` folder and in the folders above it (reveal.js lessons ran
//! from their course root); the deck refers to them by paths relative to its own folder.
//!
//! ## Rust concepts used here
//! - `Path::components()` compares paths part by part, so a relative path is built without a
//!   string search.

use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

use deckcraft_engine::Session;
use serde_json::{Value, json};

use crate::parse::{Doc, Item, Slide};

/// Margins and gaps on the slide, in points.
const MARGIN: f64 = 36.0;
const TOP: f64 = 110.0;
const GAP: f64 = 10.0;
const LAUNCH_H: f64 = 40.0;
/// How far up from the lesson's folder a file is looked for.
const UP: usize = 3;

/// What the import did, for the answer.
#[derive(Debug, Default)]
pub struct Report {
    pub slides: usize,
    pub elements: BTreeMap<&'static str, usize>,
    /// Files named by the lesson but not found.
    pub missing: Vec<String>,
    /// Steps that failed, with the slide's title.
    pub failed: Vec<String>,
}

/// The share of a column an item asks for, and whether its height is fixed.
fn weight(item: &Item) -> (f64, bool) {
    match item {
        Item::Text(t) => (t.lines().map(|l| 1.0 + (l.len() / 90) as f64).sum::<f64>().clamp(2.0, 16.0), false),
        Item::Code { text, .. } => ((text.lines().count() as f64 * 0.8).clamp(2.0, 14.0), false),
        Item::CodeFile { .. } => (8.0, false),
        Item::Picture { .. } | Item::Diagram { .. } => (9.0, false),
        Item::Docs { .. } => (3.0, false),
        Item::Launch { .. } => (LAUNCH_H, true),
    }
}

/// Each item's rectangle `[x, y, w, h]` on a `w`×`h` slide: pictures floated right go in a right
/// column, everything else stacks under the title in reading order, sharing the height by weight.
pub fn layout(items: &[Item], w: f64, h: f64) -> Vec<[f64; 4]> {
    let right: Vec<bool> = items.iter().map(|i| matches!(i, Item::Picture { right: true, .. })).collect();
    let two = right.iter().any(|r| *r) && right.iter().any(|r| !r);
    let full = w - 2.0 * MARGIN;
    let (left_w, right_w) = if two { (full * 0.55 - GAP / 2.0, full * 0.45 - GAP / 2.0) } else { (full, full) };
    let mut out = vec![[0.0; 4]; items.len()];
    for column_right in [false, true] {
        let members: Vec<usize> = (0..items.len()).filter(|&k| (two && right[k]) == column_right).collect();
        if members.is_empty() {
            continue;
        }
        let x = if column_right && two { MARGIN + left_w + GAP } else { MARGIN };
        let cw = if column_right && two { right_w } else { left_w };
        let room = (h - TOP - MARGIN / 2.0 - GAP * (members.len() - 1) as f64).max(40.0);
        let fixed: f64 = members.iter().map(|&k| weight(&items[k])).filter(|(_, f)| *f).map(|(v, _)| v).sum();
        let shares: f64 = members.iter().map(|&k| weight(&items[k])).filter(|(_, f)| !*f).map(|(v, _)| v).sum();
        let per = if shares > 0.0 { ((room - fixed).max(40.0)) / shares } else { 0.0 };
        let mut y = TOP;
        for &k in &members {
            let (v, is_fixed) = weight(&items[k]);
            let ih = if is_fixed { v } else { (v * per).max(36.0) };
            let iw = if is_fixed { cw.min(220.0) } else { cw };
            out[k] = [x, y, iw, ih];
            y += ih + GAP;
        }
    }
    out
}

/// `to` relative to the folder `from` (both absolute), with `..` where needed.
pub fn relative(from: &Path, to: &Path) -> PathBuf {
    let a: Vec<Component> = from.components().collect();
    let b: Vec<Component> = to.components().collect();
    let same = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let mut out = PathBuf::new();
    for _ in same..a.len() {
        out.push("..");
    }
    for c in &b[same..] {
        out.push(c.as_os_str());
    }
    out
}

/// Where the import reads and writes.
pub struct Place {
    /// The lesson's folder (absolute).
    pub lesson_dir: PathBuf,
    /// The new deck's folder (absolute).
    pub deck_dir: PathBuf,
    /// The lesson's pictures folder (`imagesdir`), if it says.
    pub images: Option<PathBuf>,
}

impl Place {
    /// The file a lesson names, found beside it, in its pictures folder or above it: its full
    /// path, and the path relative to the deck with `/` separators.
    fn find(&self, name: &str, picture: bool) -> Option<(PathBuf, String)> {
        let mut tries = vec![self.lesson_dir.join(name)];
        if picture {
            tries.push(self.images.clone().unwrap_or_else(|| self.lesson_dir.join("imgs")).join(name));
        }
        let mut dir = self.lesson_dir.as_path();
        for _ in 0..UP {
            let Some(up) = dir.parent() else { break };
            tries.push(up.join(name));
            dir = up;
        }
        let found = tries.into_iter().find(|p| p.is_file())?;
        let rel = relative(&self.deck_dir, &found).to_string_lossy().replace('\\', "/");
        Some((found, rel))
    }
}

fn id_of(v: &Value) -> Option<u64> {
    v.get("id").and_then(Value::as_u64)
}

/// Build the deck of `doc` in the active document (a new, empty one). Every step is a
/// command; a step that fails is reported and the import goes on.
pub fn build(s: &mut Session, doc: &Doc, place: &Place) -> Report {
    let mut report = Report::default();
    let size = s.doc().map(|d| d.doc.slide_size).ok();
    let (w, h) = size.map(|z| (z.width, z.height)).unwrap_or((960.0, 540.0));
    // The new document's first slide is a title slide: the lesson's title on it.
    let first: Vec<u64> =
        s.doc().ok().and_then(|d| d.current_slide().map(|x| x.shapes.iter().map(|sh| sh.id.0 as u64).collect())).unwrap_or_default();
    let mut run = |s: &mut Session, id: &str, p: Value, what: &str, report: &mut Report| -> Option<Value> {
        match s.execute(id, &p) {
            Ok(v) => Some(v),
            Err(e) => {
                report.failed.push(format!("{what}: {e}"));
                None
            }
        }
    };
    if let Some(t) = first.first() {
        run(s, "text.set", json!({"id": t, "text": doc.title}), "title", &mut report);
    }
    if let Some(sub) = first.get(1) {
        run(s, "text.set", json!({"id": sub, "text": doc.subtitle}), "subtitle", &mut report);
    }
    report.slides = 1;
    for (k, slide) in doc.slides.iter().enumerate() {
        if slide.level == 1 {
            // Text before the first title stays on the title slide's notes.
            add_notes(s, &slide.items, &slide.notes);
            continue;
        }
        if slide.level == 2 {
            let at = report.slides;
            run(s, "section.add", json!({"name": slide.title, "at": at}), &slide.title, &mut report);
        }
        let header = slide.level == 2 && slide.items.is_empty() && doc.slides.get(k + 1).is_some_and(|n| n.level == 3);
        let layout = if header { "sectionHeader" } else { "titleOnly" };
        if run(s, "slide.new", json!({"layout": layout, "title": slide.title}), &slide.title, &mut report).is_none() {
            continue;
        }
        report.slides += 1;
        if !slide.notes.trim().is_empty() {
            run(s, "slide.notes", json!({"text": slide.notes.trim()}), &slide.title, &mut report);
        }
        items(s, slide, place, w, h, &mut report, &mut run);
    }
    let _ = s.execute("slide.go", &json!({"index": 0}));
    report
}

/// Text before any slide title: kept as the title slide's notes, so nothing is lost.
fn add_notes(s: &mut Session, items: &[Item], notes: &str) {
    let mut text: Vec<String> = items.iter().filter_map(|i| if let Item::Text(t) = i { Some(t.clone()) } else { None }).collect();
    text.push(notes.to_string());
    let text = text.join("\n\n");
    if !text.trim().is_empty() {
        let _ = s.execute("slide.notes", &json!({"text": text.trim()}));
    }
}

type Run<'a> = dyn FnMut(&mut Session, &str, Value, &str, &mut Report) -> Option<Value> + 'a;

fn items(s: &mut Session, slide: &Slide, place: &Place, w: f64, h: f64, report: &mut Report, run: &mut Run<'_>) {
    let rects = layout(&slide.items, w, h);
    let what = slide.title.as_str();
    for (item, r) in slide.items.iter().zip(rects) {
        let rect = json!(r);
        let note = |text: String| json!({"text": text, "rect": rect, "size": 14});
        let (kind, done) = match item {
            Item::Text(t) => ("markdown", run(s, "edu.insertMarkdown", json!({"text": t, "rect": rect, "size": 18}), what, report)),
            Item::Code { language, text } => {
                ("code", run(s, "edu.insertCode", json!({"text": text, "language": language, "rect": rect, "size": 14}), what, report))
            }
            Item::CodeFile { path, language, symbol } => match place.find(path, false) {
                Some((_, rel)) => {
                    let mut p = json!({"path": rel, "rect": rect, "size": 14});
                    if let Some(l) = language {
                        p["language"] = json!(l);
                    }
                    if let Some(f) = symbol {
                        p["select"] = json!({"symbol": f});
                    }
                    ("code", run(s, "edu.insertCode", p, what, report))
                }
                None => {
                    report.missing.push(path.clone());
                    ("markdown", run(s, "edu.insertMarkdown", note(format!("*Source file not found:* `{path}`")), what, report))
                }
            },
            Item::Picture { path, .. } if path.starts_with("http://") || path.starts_with("https://") => {
                // Nothing is downloaded while importing: the address stays, as a link.
                ("markdown", run(s, "edu.insertMarkdown", note(format!("*Picture on the web:* [{path}]({path})")), what, report))
            }
            // A picture is copied into the deck: read from its full path.
            Item::Picture { path, .. } => match place.find(path, true) {
                Some((full, _)) => ("picture", picture(s, &full.to_string_lossy(), r, what, report, run)),
                None => {
                    report.missing.push(path.clone());
                    ("markdown", run(s, "edu.insertMarkdown", note(format!("*Picture not found:* `{path}`")), what, report))
                }
            },
            Item::Launch { path, caption } => match place.find(path, false) {
                Some((_, rel)) => ("launch", run(s, "edu.insertLaunch", json!({"file": rel, "label": caption, "rect": rect}), what, report)),
                None => {
                    report.missing.push(path.clone());
                    ("markdown", run(s, "edu.insertMarkdown", note(format!("*Program not found:* `{path}` ({caption})")), what, report))
                }
            },
            Item::Diagram { language, source } => {
                // Drawing needs a renderer, which runs only on request (C5): the source is kept as code.
                let text = format!("```{language}\n{source}\n```");
                ("diagram_source", run(s, "edu.insertMarkdown", json!({"text": text, "rect": rect, "size": 12}), what, report))
            }
            Item::Docs { source, symbol } => (
                "docs",
                run(
                    s,
                    "edu.insertMarkdown",
                    note(format!("**Documentation:** `{symbol}` ({source}): import it with Edu ▸ Documentation, then delete this box.")),
                    what,
                    report,
                ),
            ),
        };
        if done.is_some() {
            *report.elements.entry(kind).or_default() += 1;
        }
    }
}

/// A picture fitted inside `r`, keeping its proportions.
fn picture(s: &mut Session, file: &str, r: [f64; 4], what: &str, report: &mut Report, run: &mut Run<'_>) -> Option<Value> {
    let done = run(s, "insert.picture", json!({"path": file}), what, report)?;
    let id = id_of(&done)?;
    let size = s
        .doc()
        .ok()
        .and_then(|d| d.current_slide().and_then(|sl| sl.shapes.iter().find(|x| u64::from(x.id.0) == id)).and_then(|x| x.xfrm))
        .map(|x| (x.w, x.h));
    if let Some((pw, ph)) = size.filter(|(pw, ph)| *pw > 0.0 && *ph > 0.0) {
        let scale = (r[2] / pw).min(r[3] / ph);
        let (fw, fh) = (pw * scale, ph * scale);
        let (x, y) = (r[0] + (r[2] - fw) / 2.0, r[1]);
        run(s, "shape.setBounds", json!({"id": id, "x": x, "y": y, "w": fw, "h": fh}), what, report);
    }
    Some(done)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn items_stack_under_the_title_inside_the_slide_and_right_pictures_get_their_own_column() {
        let items = vec![
            Item::Picture { path: "a.png".into(), right: true },
            Item::Text("one\ntwo\nthree".into()),
            Item::Code { language: "python".into(), text: "x = 1\n".repeat(10) },
            Item::Launch { path: "a.py".into(), caption: "Run".into() },
        ];
        let r = layout(&items, 960.0, 540.0);
        for b in &r {
            assert!(b[0] >= 0.0 && b[1] >= TOP && b[0] + b[2] <= 960.0 && b[1] + b[3] <= 540.0, "{b:?} leaves the slide");
        }
        assert!(r[0][0] > r[1][0] + r[1][2], "the floated picture is right of the text");
        assert!(r[2][1] > r[1][1] && r[3][1] > r[2][1], "the rest keeps the reading order");
        assert!(r[3][3] < r[2][3], "a launch button stays a button");
    }

    #[test]
    fn a_relative_path_climbs_only_as_far_as_the_folders_differ() {
        let p = relative(Path::new("/c/lib/Ch2"), Path::new("/c/lessons/Ch2/imgs/a.png"));
        assert_eq!(p, Path::new("../../lessons/Ch2/imgs/a.png"));
        assert_eq!(relative(Path::new("/c/Ch2"), Path::new("/c/Ch2/a.png")), Path::new("a.png"));
    }
}
