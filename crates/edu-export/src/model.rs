//! # model — a lesson as a book: headings, text and numbered floats (F15, D-092, D-093)
//!
//! ## What it does
//! [`build`] reads a lesson's slides and notes ([`crate::notes`]) into a [`Book`]: numbered
//! headings, Markdown text whose `@label` references became links ("Figure 2.3"), and floats
//! (code, pictures, Markdown, tables, slide pictures) numbered per level-1 chapter with their
//! captions. The PDF, HTML and Word writers all read this one model, so the three agree.
//!
//! Rules (FORMATS §8): a slide whose notes have no heading gets one from its title (level 1 for
//! a section-header slide, else 2); a referenced element that is never placed is placed after the
//! first paragraph citing it; notes without book syntax keep D-082 (bare labels placed after
//! their paragraph; no label → the slide picture first).
//!
//! ## Rust concepts used here
//! - Two passes over a list of events: numbers are known before any text is written, so a
//!   reference can point forward.
//! - `Arc<[u8]>`: the pictures' bytes are shared with the presentation, not copied.

use std::collections::HashMap;
use std::sync::Arc;

use deckcraft_engine::model::{LayoutType, Presentation, Shape, ShapeKind, walk};
use edu_core::element;
use serde_json::Value;

use crate::lesson::{Lesson, LessonSlide};
use crate::notes::{self, Block as N, Target};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FloatKind {
    Figure,
    Listing,
    Table,
    Box,
}

impl FloatKind {
    /// The caption word in `lang` (Italian or English).
    pub fn word(self, lang: Option<&str>) -> &'static str {
        let it = lang.is_some_and(|l| l.eq_ignore_ascii_case("it"));
        match (self, it) {
            (FloatKind::Figure, false) => "Figure",
            (FloatKind::Figure, true) => "Figura",
            (FloatKind::Listing, false) => "Listing",
            (FloatKind::Listing, true) => "Listato",
            (FloatKind::Table, false) => "Table",
            (FloatKind::Table, true) => "Tabella",
            (FloatKind::Box, false) => "Box",
            (FloatKind::Box, true) => "Riquadro",
        }
    }
}

/// A picture: raster bytes (PNG, JPEG…), with an SVG beside it when there is one, and its size
/// in points.
#[derive(Clone, Debug)]
pub struct Picture {
    pub mime: String,
    pub data: Arc<[u8]>,
    pub svg: Option<Arc<[u8]>>,
    pub size: (f64, f64),
}

#[derive(Clone, Debug)]
pub struct Float {
    pub kind: FloatKind,
    /// "2.3", or "3" before the first chapter.
    pub number: String,
    pub caption: String,
    /// The anchor references link to (`fig-2-3`).
    pub id: String,
    pub picture: Option<Picture>,
    /// A code block's language and text.
    pub code: Option<(String, String)>,
    /// A Markdown text's or documentation page's source.
    pub markdown: Option<String>,
    /// A picture file of the lesson folder (its path), when the float is one.
    pub file: Option<String>,
    /// What it shows: the element's label, `Slide n`, or the file's name.
    pub name: String,
    /// The slide it pictures, when it is a slide picture.
    pub slide: Option<usize>,
}

#[derive(Clone, Debug)]
pub enum Block {
    Heading {
        level: u8,
        number: String,
        text: String,
        id: String,
    },
    /// Markdown, references already links.
    Text(String),
    Float(Float),
}

#[derive(Clone, Debug, Default)]
pub struct Book {
    pub title: String,
    pub lang: Option<String>,
    pub blocks: Vec<Block>,
    /// Labels cited or placed that no shape has.
    pub missing: Vec<String>,
}

/// What to put in.
#[derive(Clone, Debug, Default)]
pub struct Options {
    /// The language divs to keep (`None`: the first one the lesson uses, else none).
    pub lang: Option<String>,
    /// Added to every heading level (1 when the lesson is one chapter of a library book).
    pub shift: u8,
    /// The deck's folder, where placed picture files are read (`None`: they are left out).
    pub base: Option<std::path::PathBuf>,
    /// Level-1 chapters before this book's first (a library book built one lesson at a time).
    pub chapter: usize,
}

/// What a float shows before it has a number.
#[derive(Clone, Debug)]
enum Source {
    /// `deck/label`: labels are unique within a deck only.
    Label(String),
    /// (deck, slide).
    Slide(usize, usize),
    /// The file's path, as written and resolved.
    File(String, Option<std::path::PathBuf>),
}

/// The lesson as a sequence of events, before numbering.
enum Event {
    Heading(u8, String),
    /// (deck, Markdown).
    Text(usize, String),
    Float(Source, String),
}

/// Labelled shapes of every deck, by `deck/label`: (deck, slide, shape).
type Shapes = HashMap<String, (usize, usize, Shape)>;

/// One lesson of a book: its presentation, its lesson outline and its folder.
pub struct Part<'a> {
    pub doc: &'a Presentation,
    pub lesson: &'a Lesson,
    pub base: Option<std::path::PathBuf>,
}

/// The language divs the lesson's notes use, in order of first use.
pub fn languages(lesson: &Lesson) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for sl in lesson.chapters.iter().flat_map(|c| &c.slides) {
        for p in notes::parse(&sl.notes) {
            if let Some(d) = p.div.filter(|d| d != "speaker")
                && !out.contains(&d)
            {
                out.push(d);
            }
        }
    }
    out
}

/// `lesson` of `src` as a book.
pub fn build(src: &Presentation, lesson: &Lesson, opts: &Options) -> Book {
    let part = Part { doc: src, lesson, base: opts.base.clone() };
    build_all(&lesson.title, &[part], opts)
}

/// Several lessons as one book titled `title`: each lesson a level-1 chapter when there are
/// several (or `opts.shift` asks for it), numbered through the whole book.
pub fn build_all(title: &str, parts: &[Part<'_>], opts: &Options) -> Book {
    let lang = opts.lang.clone().or_else(|| parts.iter().flat_map(|p| languages(p.lesson)).next());
    let shift = if parts.len() > 1 { opts.shift.max(1) } else { opts.shift };
    let mut shapes = Shapes::new();
    for (d, part) in parts.iter().enumerate() {
        for (k, (i, x)) in labelled(part.doc) {
            shapes.insert(format!("{d}/{k}"), (d, i, x));
        }
    }
    let mut events = Vec::new();
    for (d, part) in parts.iter().enumerate() {
        let (src, lesson) = (part.doc, part.lesson);
        let own_chapters = lesson.chapters.len() > 1 || lesson.chapters.first().is_some_and(|c| c.title != lesson.title);
        // Notes written as a book (headings of their own, as a merged chapter gives) make the
        // whole outline: no section or slide headings, no slide pictures besides theirs.
        let driven = lesson
            .chapters
            .iter()
            .flat_map(|c| &c.slides)
            .any(|sl| !sl.hidden && notes::parse(&sl.notes).iter().any(|p| p.shown_in(lang.as_deref()) && matches!(p.block, N::Heading { .. })));
        if shift > 0 {
            events.push(Event::Heading(1, lesson.title.clone()));
        }
        for chapter in &lesson.chapters {
            let shown: Vec<&LessonSlide> = chapter.slides.iter().filter(|sl| !sl.hidden).collect();
            // A section-header slide, or notes that open with a level-1 heading, name the chapter.
            let opens = shown.first().is_some_and(|sl| {
                section_header(src, sl.index)
                    || notes::parse(&sl.notes)
                        .into_iter()
                        .find(|p| p.shown_in(lang.as_deref()))
                        .is_some_and(|p| matches!(p.block, N::Heading { level: 1, .. }))
            });
            if own_chapters && !opens && !driven && !shown.is_empty() {
                events.push(Event::Heading(1 + shift, chapter.title.clone()));
            }
            // Inside a lesson that is a chapter: its sections are level 2, its slides below them;
            // without sections its slides are level 2 themselves.
            let inner = if own_chapters { shift } else { shift.saturating_sub(1) };
            let floor = 1 + shift;
            for sl in shown {
                slide_events(d, part, sl, lang.as_deref(), Outline { down: inner, floor, driven }, &shapes, &mut events);
            }
        }
    }
    let docs: Vec<&Presentation> = parts.iter().map(|p| p.doc).collect();
    number(&docs, events, &shapes, title.to_string(), lang, opts.chapter)
}

fn section_header(src: &Presentation, index: usize) -> bool {
    src.slides.get(index).and_then(|s| src.layout(s.layout)).is_some_and(|(_, l)| l.kind == LayoutType::SectionHeader)
}

/// Every shape named like a label (`code#1`, `img#4`), by name.
fn labelled(src: &Presentation) -> HashMap<String, (usize, Shape)> {
    let mut out = HashMap::new();
    for (i, slide) in src.slides.iter().enumerate() {
        walk(&slide.shapes, &mut |x: &Shape, _| {
            if notes::is_label(&x.name) {
                out.entry(x.name.clone()).or_insert((i, x.clone()));
            }
        });
    }
    out
}

/// Where a slide's headings go in the book.
#[derive(Clone, Copy)]
struct Outline {
    /// What notes and slide headings are moved down by.
    down: u8,
    /// The highest level they may take.
    floor: u8,
    /// The lesson's notes make the outline (no automatic headings or slide pictures).
    driven: bool,
}

fn slide_events(d: usize, part: &Part<'_>, sl: &LessonSlide, lang: Option<&str>, o: Outline, shapes: &Shapes, out: &mut Vec<Event>) {
    let level = |l: u8| (l + o.down).max(o.floor);
    let driven = o.driven;
    let src = part.doc;
    let key = |l: &str| format!("{d}/{l}");
    let parts: Vec<notes::Part> = notes::parse(&sl.notes).into_iter().filter(|p| p.shown_in(lang)).collect();
    let section = section_header(src, sl.index);
    if !driven && !parts.iter().any(|p| matches!(p.block, N::Heading { .. })) {
        let title = sl.title.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" ");
        if !title.is_empty() {
            out.push(Event::Heading(level(if section { 1 } else { 2 }), title));
        }
    }
    if !notes::is_book(&parts) {
        // D-082: bare labels after their paragraph; none at all → the slide picture first.
        let on_slide: Vec<&str> = shapes.iter().filter(|(_, (dd, i, _))| *dd == d && *i == sl.index).map(|(_, (.., x))| x.name.as_str()).collect();
        let named = |t: &str| {
            let mut v: Vec<&str> = on_slide.iter().copied().filter(|n| names(t, n)).collect();
            v.sort_by_key(|n| t.find(n));
            v
        };
        let paras: Vec<&String> = parts.iter().filter_map(|p| if let N::Para(t) = &p.block { Some(t) } else { None }).collect();
        if !section && !driven && paras.iter().all(|t| named(t).is_empty()) {
            out.push(Event::Float(Source::Slide(d, sl.index), String::new()));
        }
        for t in paras {
            out.push(Event::Text(d, t.clone()));
            for n in named(t) {
                out.push(Event::Float(Source::Label(key(n)), String::new()));
            }
        }
        return;
    }
    let placed: Vec<String> =
        parts.iter().filter_map(|p| if let N::Place { target: Target::Label(l), .. } = &p.block { Some(l.clone()) } else { None }).collect();
    let mut floated: Vec<String> = Vec::new();
    for p in parts {
        match p.block {
            N::Heading { level: l, text } => out.push(Event::Heading(level(l), text)),
            N::Place { target, caption } => out.push(Event::Float(
                match target {
                    Target::Label(l) => Source::Label(key(&l)),
                    Target::Slide => Source::Slide(d, sl.index),
                    Target::File(f) => {
                        let path = part.base.as_ref().map(|b| b.join(&f));
                        Source::File(f, path)
                    }
                },
                caption,
            )),
            N::Para(t) => {
                let cited: Vec<String> = notes::refs(&t).into_iter().map(|(_, l)| l).collect();
                out.push(Event::Text(d, t));
                for l in cited {
                    // The LaTeX float rule: cited, not placed on this slide, not placed yet.
                    if !placed.contains(&l) && !floated.contains(&l) && shapes.get(&key(&l)).is_some_and(|(_, i, _)| *i == sl.index) {
                        floated.push(l.clone());
                        out.push(Event::Float(Source::Label(key(&l)), String::new()));
                    }
                }
            }
        }
    }
}

/// Does `text` name `label` as a whole word (`code#1` but not `code#12`)?
pub(crate) fn names(text: &str, label: &str) -> bool {
    let word = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '#' || c == '_' || c == '@');
    text.match_indices(label).any(|(i, _)| !word(text[..i].chars().next_back()) && !word(text[i + label.len()..].chars().next()))
}

/// Number headings and floats, then write the text with its references resolved.
fn number(docs: &[&Presentation], events: Vec<Event>, shapes: &Shapes, title: String, lang: Option<String>, first: usize) -> Book {
    let mut book = Book { title, lang: lang.clone(), ..Book::default() };
    // Pass 1: numbers.
    let mut chapter = first;
    let mut counts: HashMap<FloatKind, usize> = HashMap::new();
    let mut numbers: HashMap<String, (FloatKind, String, String)> = HashMap::new();
    let mut plan: Vec<Option<(FloatKind, String, String)>> = Vec::new();
    for e in &events {
        match e {
            Event::Heading(1, _) => {
                chapter += 1;
                counts.clear();
                plan.push(None);
            }
            Event::Float(source, _) => {
                let kind = kind_of(source, shapes);
                let known = if let Source::Label(l) = source { numbers.get(l).cloned() } else { None };
                let entry = known.unwrap_or_else(|| {
                    let n = counts.entry(kind).or_insert(0);
                    *n += 1;
                    let number = if chapter > 0 { format!("{chapter}.{n}") } else { n.to_string() };
                    let id = format!("{}-{}", kind.word(None).to_lowercase(), number.replace('.', "-"));
                    (kind, number, id)
                });
                if let Source::Label(l) = source {
                    numbers.entry(l.clone()).or_insert_with(|| entry.clone());
                }
                plan.push(Some(entry));
            }
            _ => plan.push(None),
        }
    }
    // Pass 2: blocks.
    let (mut chapter, mut section) = (first, 0usize);
    let local = |k: &str| k.split_once('/').map_or(k, |(_, l)| l).to_string();
    for (e, entry) in events.into_iter().zip(plan) {
        match e {
            Event::Heading(level, text) => {
                let number = match level {
                    1 => {
                        chapter += 1;
                        section = 0;
                        chapter.to_string()
                    }
                    2 => {
                        section += 1;
                        if chapter > 0 { format!("{chapter}.{section}") } else { section.to_string() }
                    }
                    _ => String::new(),
                };
                let id = if number.is_empty() { format!("h-{chapter}-{}", book.blocks.len()) } else { format!("h-{}", number.replace('.', "-")) };
                book.blocks.push(Block::Heading { level, number, text, id });
            }
            Event::Text(d, t) => {
                for (_, l) in notes::refs(&t) {
                    if !numbers.contains_key(&format!("{d}/{l}")) && !book.missing.contains(&l) {
                        book.missing.push(l);
                    }
                }
                let link = |l: &str| numbers.get(&format!("{d}/{l}")).map(|(k, n, id)| format!("[{} {n}](#{id})", k.word(lang.as_deref())));
                book.blocks.push(Block::Text(notes::link_refs(&t, link)));
            }
            Event::Float(source, caption) => {
                let Some((kind, number, id)) = entry else { continue };
                let name = match &source {
                    Source::Label(l) => local(l),
                    Source::Slide(_, i) => format!("Slide {}", i + 1),
                    Source::File(p, _) => p.rsplit('/').next().unwrap_or(p).to_string(),
                };
                let slide = if let Source::Slide(_, i) = source { Some(i) } else { None };
                let mut f = Float { kind, number, caption, id, picture: None, code: None, markdown: None, file: None, name, slide };
                match &source {
                    Source::Label(l) => match shapes.get(l) {
                        Some((d, _, shape)) => fill(docs[*d], shape, &mut f),
                        None => {
                            if !book.missing.contains(&local(l)) {
                                book.missing.push(local(l));
                            }
                            continue;
                        }
                    },
                    Source::Slide(d, i) => f.picture = Some(slide_picture(docs[*d], *i)),
                    Source::File(p, path) => {
                        f.picture = path.as_deref().and_then(file_picture);
                        if f.picture.is_none() {
                            book.missing.push(p.clone());
                            continue;
                        }
                        f.file = path.as_ref().map(|p| p.display().to_string());
                    }
                }
                if f.caption.is_empty()
                    && let Source::Slide(d, i) = source
                {
                    f.caption = docs[d].slides.get(i).map(|s| s.title()).unwrap_or_default().lines().next().unwrap_or_default().trim().to_string();
                }
                book.blocks.push(Block::Float(f));
            }
        }
    }
    book
}

fn kind_of(source: &Source, shapes: &Shapes) -> FloatKind {
    let Source::Label(l) = source else { return FloatKind::Figure };
    let Some((.., shape)) = shapes.get(l) else { return FloatKind::Figure };
    match element::read(shape).ok().flatten() {
        Some(e) if e.kind == edu_code::kind::KIND => FloatKind::Listing,
        Some(e) if e.kind == edu_markdown::kind::KIND => {
            if is_table(e.data.get("text").and_then(Value::as_str).unwrap_or_default()) {
                FloatKind::Table
            } else {
                FloatKind::Box
            }
        }
        Some(e) if e.kind == edu_markdown::kind::DOCS_KIND || e.kind == edu_console::kind::KIND => FloatKind::Box,
        _ => FloatKind::Figure,
    }
}

/// Markdown that is one table (every line a `|` row).
pub fn is_table(text: &str) -> bool {
    let lines: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    lines.len() >= 2 && lines.iter().all(|l| l.starts_with('|'))
}

/// The float's content from `shape`: its picture, and its code or Markdown source.
fn fill(src: &Presentation, shape: &Shape, f: &mut Float) {
    if let (ShapeKind::Picture { fill }, Some(x)) = (&shape.kind, shape.xfrm) {
        let media = |id| src.media.iter().find(|m| m.id == id);
        if let Some(m) = media(fill.media) {
            f.picture = Some(Picture {
                mime: m.content_type.clone(),
                data: Arc::from(m.data.to_vec()),
                svg: fill.svg.and_then(media).map(|s| Arc::from(s.data.to_vec())),
                size: (x.w, x.h),
            });
        }
    }
    if let Ok(Some(e)) = element::read(shape) {
        let text = e.data.get("text").and_then(Value::as_str).unwrap_or_default().to_string();
        if e.kind == edu_code::kind::KIND {
            f.code = Some((e.data.get("language").and_then(Value::as_str).unwrap_or_default().to_string(), text));
        } else if e.kind == edu_markdown::kind::KIND || e.kind == edu_markdown::kind::DOCS_KIND {
            f.markdown = Some(text);
        }
    }
}

/// Largest picture file read, in bytes.
#[cfg(not(target_arch = "wasm32"))]
const MAX_FILE: u64 = 40 << 20;

/// A picture file: raster as it is, an SVG with a PNG drawn from it; sizes in points (a pixel is
/// 0.75 pt, as 96 dpi).
#[cfg(not(target_arch = "wasm32"))]
fn file_picture(path: &std::path::Path) -> Option<Picture> {
    if std::fs::metadata(path).ok()?.len() > MAX_FILE {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("svg")) {
        let (w, h) = svg_size(std::str::from_utf8(&bytes).ok()?)?;
        let png = edu_core::fallback::png(&bytes, w.max(h) * 0.75 * 2.0).ok()?;
        return Some(Picture { mime: "image/png".into(), data: Arc::from(png), svg: Some(Arc::from(bytes)), size: (w * 0.75, h * 0.75) });
    }
    let (w, h) = image::ImageReader::new(std::io::Cursor::new(&bytes)).with_guessed_format().ok()?.into_dimensions().ok()?;
    let mime = match path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).as_deref() {
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        Some("bmp") => "image/bmp",
        _ => "image/png",
    };
    Some(Picture { mime: mime.into(), data: Arc::from(bytes), svg: None, size: (f64::from(w) * 0.75, f64::from(h) * 0.75) })
}

#[cfg(target_arch = "wasm32")]
fn file_picture(_: &std::path::Path) -> Option<Picture> {
    None
}

/// An SVG's `width`/`height` in pixels (plain numbers or `px`), else its `viewBox` size.
#[cfg(any(test, not(target_arch = "wasm32")))]
fn svg_size(text: &str) -> Option<(f64, f64)> {
    let start = text.find("<svg")?;
    let tag = &text[start..start + text[start..].find('>')?];
    let attr = |name: &str| {
        let at = tag.find(&format!(" {name}="))? + name.len() + 2;
        let quote = tag[at..].chars().next()?;
        let rest = &tag[at + 1..];
        Some(rest[..rest.find(quote)?].to_string())
    };
    let px = |v: String| v.trim().trim_end_matches("px").parse::<f64>().ok().filter(|n| *n > 0.0);
    if let (Some(w), Some(h)) = (attr("width").and_then(px), attr("height").and_then(px)) {
        return Some((w, h));
    }
    let n: Vec<f64> = attr("viewBox")?.split([' ', ',']).filter_map(|x| x.parse().ok()).collect();
    (n.len() == 4 && n[2] > 0.0 && n[3] > 0.0).then(|| (n[2], n[3]))
}

/// Slide `index` drawn as PNG at 2 px per point.
fn slide_picture(src: &Presentation, index: usize) -> Picture {
    let (png, ..) = deckcraft_engine::cmd::file::render_png(src, index, 2.0, false);
    Picture { mime: "image/png".into(), data: Arc::from(png), svg: None, size: (src.slide_size.width, src.slide_size.height) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_label_is_named_only_as_a_whole_word() {
        assert!(names("See code#1, then run it.", "code#1"));
        assert!(names("code#1", "code#1"));
        assert!(!names("See code#12.", "code#1"));
        assert!(!names("mycode#1", "code#1"));
        assert!(!names("@code#1", "code#1"), "a reference is book syntax, not a bare name");
    }

    #[test]
    fn an_svg_is_sized_by_its_attributes_or_its_view_box() {
        assert_eq!(svg_size(r#"<?xml?><svg width="200px" height="100" viewBox="0 0 2 1">"#), Some((200.0, 100.0)));
        assert_eq!(svg_size(r#"<svg viewBox="0 0 640 480" width="100%">"#), Some((640.0, 480.0)));
        assert_eq!(svg_size("<svg>"), None);
    }

    #[test]
    fn a_table_is_rows_only() {
        assert!(is_table("| a | b |\n|---|---|\n| 1 | 2 |"));
        assert!(!is_table("Some text\n| a |"));
    }
}
