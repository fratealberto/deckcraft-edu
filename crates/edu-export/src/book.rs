//! # book — the lesson as a book of chapters (F10, P6.3, D-082)
//!
//! ## What it does
//! [`book`] lays a lesson out on pages of paper, in a presentation of its own that the PDF export
//! then writes: the lesson title, a level-1 heading for each section-header slide (or each
//! chapter that has none), a level-2 heading with the title of every other visible slide, then the
//! slide's speaker notes, paragraph by paragraph. A paragraph that names an element of its slide by
//! label (`code#1`, `fig#2`, `md#1`…) is followed by that element's picture; a slide whose notes
//! name none shows its own picture first. Text is set by `edu-markdown` (formulas included).
//! A block that does not fit in what is left of a page starts the next page, unless it is long:
//! then it is split, at its blank lines first, then at its lines (a code listing keeps its fence
//! and a table its header on every page; a formula is never split). Each page carries a hidden
//! title (the heading it continues), which the PDF export turns into its bookmark. Code listings
//! are set as text, coloured, so they can run over pages.
//!
//! ## Rust concepts
//! - A second `Session`: the book is built with the same commands an agent would use, without
//!   touching the user's open documents.

use deckcraft_engine::model::style::PictureFill;
use deckcraft_engine::model::{Presentation, Shape, ShapeId, ShapeKind, Xfrm};
use deckcraft_engine::{EngineError, Session};
use edu_markdown::kind::{MarkdownData, View};
use serde_json::json;

use crate::model::{Block, Book, Float, Picture};

/// Page margin, in points.
const MARGIN: f64 = 56.0;
/// Space after a block, in points.
const SPACE: f64 = 8.0;
/// Body text size, and the lesson title's, in points.
const BODY_PT: f64 = 11.0;
const TITLE_PT: f64 = 22.0;
/// The tallest picture, as a share of the page's text height: two slides with their headings fit a page.
const TALLEST: f64 = 0.42;
/// A block of at most this many lines that doesn't fit what is left of a page moves to the next
/// one whole; a longer one is split there.
const SHORT: usize = 6;
/// Fewest lines of a split block put at the bottom of a page.
const FIRST_LINES: usize = 3;
/// Fence languages that are formulas: never split.
const MATH_FENCES: [&str; 5] = ["asciimath", "latexmath", "typstmath", "math", "stem"];

/// What was put in the book.
#[derive(Debug, Default)]
pub struct Report {
    pub pages: usize,
    /// Slide pictures and other floats put in.
    pub slides: usize,
    pub cited: usize,
    /// Labels and files the notes name that the lesson lacks.
    pub missing: Vec<String>,
    /// Formulas shown as source, with why.
    pub unset: Vec<(String, String)>,
}

/// The pages being filled.
struct Flow {
    s: Session,
    paper: (f64, f64),
    y: f64,
    heading: String,
    /// Headings waiting for the block they introduce (Markdown, size, height), so a heading never
    /// ends a page.
    waiting: Vec<(String, f64, f64)>,
    pages: usize,
    report: Report,
    /// The name the blocks being put get (a listing's label), instead of a generated one.
    naming: Option<String>,
}

/// The command this module works for, in its errors.
const CMD: &str = "edu.exportLessonPdf";

fn bad(cmd: &str, msg: impl std::fmt::Display) -> EngineError {
    EngineError::BadParams { cmd: cmd.into(), msg: msg.to_string() }
}

impl Flow {
    fn width(&self) -> f64 {
        self.paper.0 - 2.0 * MARGIN
    }

    fn bottom(&self) -> f64 {
        self.paper.1 - MARGIN
    }

    /// Start a page whose hidden title is the current heading.
    fn page(&mut self) -> Result<(), EngineError> {
        let title = if self.heading.is_empty() { " ".to_string() } else { self.heading.clone() };
        self.s.execute("slide.new", &json!({"layout": "titleOnly", "title": title}))?;
        let d = self.s.doc()?;
        let titles: Vec<u32> = d
            .current_slide()
            .map(|sl| sl.shapes.iter().filter(|x| x.ph_type().is_some_and(|t| t.is_title())).map(|x| x.id.0).collect())
            .unwrap_or_default();
        for id in titles {
            self.s.execute("shape.visible", &json!({"id": id, "visible": false}))?;
        }
        self.y = MARGIN;
        self.pages += 1;
        Ok(())
    }

    /// Make room for a block `h` high under the waiting headings: a new page when they don't fit
    /// and the page has something on it already. Then the headings are put down.
    fn room(&mut self, h: f64) -> Result<(), EngineError> {
        let need: f64 = self.waiting.iter().map(|(.., hh)| hh + SPACE).sum::<f64>() + h;
        if self.pages == 0 || (self.y + need > self.bottom() && self.y > MARGIN) {
            self.page()?;
        }
        for (text, size, hh) in std::mem::take(&mut self.waiting) {
            self.put(&text, size, hh)?;
        }
        Ok(())
    }

    /// The height of Markdown `text` at `size` points across the text column.
    fn measure(&self, text: &str, size: f64) -> Result<f64, EngineError> {
        let mut data = MarkdownData { text: text.to_string(), ..Default::default() };
        data.style.size_pt = Some(size);
        data.view = Some(View::new(self.width(), 1.0));
        let cx = edu_core::settings::Context::of(&self.s.doc()?.doc).map_err(|e| bad(CMD, e))?;
        Ok(edu_markdown::kind::measure(&data, &cx).map_err(|e| bad(CMD, e))?.1.max(1.0))
    }

    /// Markdown `text`, `h` high, here.
    fn put(&mut self, text: &str, size: f64, h: f64) -> Result<(), EngineError> {
        let r = self.s.execute("edu.insertMarkdown", &json!({"text": text, "size": size, "rect": [MARGIN, self.y, self.width(), h]}))?;
        if let Some(name) = &self.naming {
            self.s.execute("shape.rename", &json!({"id": r["id"], "name": name}))?;
        }
        for u in r["unset"].as_array().into_iter().flatten() {
            let field = |k: &str| u[k].as_str().unwrap_or_default().to_string();
            self.report.unset.push((field("source"), field("reason")));
        }
        self.y += h + SPACE;
        Ok(())
    }

    /// Room left on the page below the waiting headings.
    fn left(&self) -> f64 {
        let waiting: f64 = self.waiting.iter().map(|(.., hh)| hh + SPACE).sum();
        if self.pages == 0 { 0.0 } else { self.bottom() - self.y - waiting }
    }

    /// Markdown `text` at `size` points across the text column, split over pages when long.
    fn text(&mut self, text: &str, size: f64) -> Result<(), EngineError> {
        let text = text.trim_matches('\n');
        let h = self.measure(text, size)?;
        let chunks = chunks(text);
        let lines = Lines::of(text);
        let short = lines.as_ref().map_or(1, |l| l.body.len()) <= SHORT && chunks.len() == 1;
        if h <= self.left() || (short && h <= self.bottom() - MARGIN) {
            self.room(h)?;
            return self.put(text, size, h);
        }
        if chunks.len() > 1 {
            for c in chunks {
                self.text(c, size)?;
            }
            return Ok(());
        }
        let Some(lines) = lines else {
            self.room(h)?;
            return self.put(text, size, h);
        };
        let mut rest = &lines.body[..];
        while !rest.is_empty() {
            let first = lines.join(&rest[..rest.len().min(FIRST_LINES)]);
            let fh = self.measure(&first, size)?;
            self.room(fh)?;
            let fits = |s: &Self, k: usize| -> Result<Option<(String, f64)>, EngineError> {
                let piece = lines.join(&rest[..k]);
                let ph = s.measure(&piece, size)?;
                Ok((ph <= s.bottom() - s.y).then_some((piece, ph)))
            };
            // The most lines that fit: `lo` fits (one always goes down), `hi` doesn't.
            let (mut lo, mut hi) = (1, rest.len() + 1);
            let mut best = None;
            while lo + 1 < hi {
                let mid = (lo + hi) / 2;
                match fits(self, mid)? {
                    Some(p) => {
                        lo = mid;
                        best = Some(p);
                    }
                    None => hi = mid,
                }
            }
            let (piece, ph) = match best {
                Some(p) => p,
                None => {
                    let piece = lines.join(&rest[..1]);
                    let ph = self.measure(&piece, size)?;
                    (piece, ph)
                }
            };
            self.put(&piece, size, ph)?;
            rest = &rest[lo..];
            if !rest.is_empty() {
                self.page()?;
            }
        }
        Ok(())
    }

    /// A heading of `level` (1 to 3), put down with the next block; a title equal to the
    /// previous heading's (a slide named after its section) is not repeated.
    fn heading(&mut self, title: &str, level: usize) -> Result<(), EngineError> {
        let title = title.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" ");
        if title.is_empty() || title == self.heading {
            return Ok(());
        }
        self.heading.clone_from(&title);
        let size = if level == 1 { BODY_PT * 1.25 } else { BODY_PT };
        let text = format!("{} {}", "#".repeat(level.clamp(1, 3)), escape(&title));
        let h = self.measure(&text, size)?;
        self.waiting.push((text, size, h));
        Ok(())
    }
    /// A picture `pic` named `name`, at most the column's width and [`TALLEST`] of the page.
    fn picture(&mut self, pic: &Picture, name: &str) -> Result<(), EngineError> {
        let (w, h) = (pic.size.0.max(1.0), pic.size.1.max(1.0));
        let k = (self.width() / w).min((self.bottom() - MARGIN) * TALLEST / h).min(1.0);
        let (w, h) = (w * k, h * k);
        self.room(h)?;
        let rect = Xfrm::new(MARGIN + (self.width() - w) / 2.0, self.y, w, h);
        self.s.edit(|doc, sel| {
            let full = || bad(CMD, "the book has no room for more pictures");
            let media = doc.add_media(name, &pic.mime, pic.data.to_vec()).ok_or_else(full)?;
            let svg = match &pic.svg {
                Some(svg) => Some(doc.add_media(name, "image/svg+xml", svg.to_vec()).ok_or_else(full)?),
                None => None,
            };
            let fill = PictureFill { media, svg, ..Default::default() };
            let id = ShapeId(doc.alloc_id().ok_or_else(|| bad(CMD, "the book has no room for more objects"))?);
            let shape = Shape { id, name: name.to_string(), xfrm: Some(rect), kind: ShapeKind::Picture { fill }, ..Default::default() };
            deckcraft_engine::shapes_mut(doc, sel).ok_or_else(|| bad(CMD, "no page"))?.push(shape);
            Ok(())
        })?;
        self.y += h + SPACE;
        Ok(())
    }

    /// A float: its picture (or its Markdown as text), then its numbered caption.
    fn float(&mut self, f: &Float, lang: Option<&str>) -> Result<(), EngineError> {
        match (&f.code, &f.picture, &f.markdown) {
            (Some((language, code)), ..) => {
                let fence = if code.contains("```") { "~~~~" } else { "```" };
                self.naming = Some(f.name.clone());
                let set = self.text(&format!("{fence}{language}\n{}\n{fence}", code.trim_end_matches('\n')), BODY_PT * 0.85);
                self.naming = None;
                set?;
            }
            (None, Some(pic), _) => self.picture(pic, &f.name)?,
            (None, None, Some(md)) => self.text(md, BODY_PT)?,
            (None, None, None) => return Ok(()),
        }
        let word = f.kind.word(lang);
        let caption = if f.caption.is_empty() { String::new() } else { format!(" — {}", f.caption) };
        self.y -= SPACE / 2.0;
        self.text(&format!("*{word} {}*{caption}", f.number), BODY_PT * 0.85)?;
        if f.slide.is_some() {
            self.report.slides += 1;
        } else {
            self.report.cited += 1;
        }
        Ok(())
    }
}

/// `text`'s blocks: the pieces between blank lines that are not inside a fence.
fn chunks(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let (mut start, mut at, mut fence): (usize, usize, Option<String>) = (0, 0, None);
    for line in text.split_inclusive('\n') {
        let t = line.trim();
        match &fence {
            Some(open) if t.starts_with(open.as_str()) && t.chars().all(|c| open.starts_with(c)) => fence = None,
            Some(_) => {}
            None if fence_of(t).is_some() => fence = fence_of(t).map(|(f, _)| f),
            None if t.is_empty() => {
                if !text[start..at].trim().is_empty() {
                    out.push(text[start..at].trim_matches('\n'));
                }
                start = at + line.len();
            }
            None => {}
        }
        at += line.len();
    }
    if !text[start..].trim().is_empty() {
        out.push(text[start..].trim_matches('\n'));
    }
    out
}

/// A fence line's marks and language (```` ```python ```` → ("```", "python")).
fn fence_of(line: &str) -> Option<(String, &str)> {
    let first = line.chars().next().filter(|c| *c == '`' || *c == '~')?;
    let marks: String = line.chars().take_while(|c| *c == first).collect();
    (marks.len() >= 3).then(|| (marks.clone(), line[marks.len()..].trim()))
}

/// One block cut into lines, with what each piece repeats: a fence around code, a table's header.
struct Lines<'a> {
    head: Vec<&'a str>,
    body: Vec<&'a str>,
    tail: Option<&'a str>,
}

impl<'a> Lines<'a> {
    /// `block` as lines, or `None` when it can't be cut (a formula, a paragraph with a fence).
    fn of(block: &'a str) -> Option<Lines<'a>> {
        let all: Vec<&str> = block.lines().collect();
        if let (Some(first), Some(last)) = (all.first(), all.last())
            && let Some((marks, language)) = fence_of(first.trim())
        {
            let closed = all.len() >= 2 && last.trim().starts_with(&marks);
            if !closed || MATH_FENCES.contains(&language.to_ascii_lowercase().as_str()) {
                return None;
            }
            return Some(Lines { head: vec![first], body: all[1..all.len() - 1].to_vec(), tail: Some(last) });
        }
        if all.iter().any(|l| fence_of(l.trim()).is_some()) {
            return None;
        }
        if crate::model::is_table(block) && all.len() > 2 {
            return Some(Lines { head: all[..2].to_vec(), body: all[2..].to_vec(), tail: None });
        }
        Some(Lines { head: Vec::new(), body: all, tail: None })
    }

    /// `body` lines with the head and tail around them.
    fn join(&self, body: &[&str]) -> String {
        self.head.iter().chain(body).chain(self.tail.iter()).copied().collect::<Vec<_>>().join("\n")
    }
}

/// `title` with the characters Markdown would read as markup escaped.
fn escape(title: &str) -> String {
    title.chars().flat_map(|c| if "\\*_`[]#<>$".contains(c) { vec!['\\', c] } else { vec![c] }).collect()
}

/// `book` laid out on pages of `paper` (points), as a presentation.
pub fn book(book: &Book, paper: (f64, f64)) -> Result<(Presentation, Report), EngineError> {
    let mut s = Session::new();
    s.execute("file.new", &json!({}))?;
    s.execute("design.slideSize", &json!({"w": paper.0, "h": paper.1, "scale": "none"}))?;
    let mut f = Flow { s, paper, y: MARGIN, heading: String::new(), waiting: Vec::new(), pages: 0, report: Report::default(), naming: None };
    f.page()?;
    f.s.execute("slide.delete", &json!({"index": 0}))?;
    f.heading.clone_from(&book.title);
    f.text(&format!("# {}", escape(&book.title)), TITLE_PT / 1.5)?;
    for block in &book.blocks {
        match block {
            Block::Heading { level, number, text, .. } => {
                let title = if number.is_empty() { text.clone() } else { format!("{number} {text}") };
                f.heading(&title, usize::from(*level))?;
            }
            Block::Text(t) => f.text(t, BODY_PT)?,
            Block::Float(x) => f.float(x, book.lang.as_deref())?,
        }
    }
    f.room(0.0)?;
    f.report.pages = f.pages;
    f.report.missing.clone_from(&book.missing);
    let doc = (*f.s.doc()?.doc).clone();
    Ok((doc, f.report))
}

/// The PDF bytes of `book`, titled `title`: one page per page of the book, with real text where
/// the book has some and a bookmark per page.
pub fn pdf(book: &Presentation, title: &str) -> Result<Vec<u8>, EngineError> {
    use deckcraft_engine::pdf::{PdfOptions, export};
    let opts = PdfOptions { title: Some(title.to_string()), ..PdfOptions::default() };
    export(book, &opts).map_err(|e| bad("edu.exportLessonPdf", e))
}
