//! # book — the lesson as a book of chapters (F10, P6.3, D-082)
//!
//! ## What it does
//! [`book`] lays a lesson out on pages of paper, in a presentation of its own that the PDF export
//! then writes: the lesson title, a level-1 heading for each section-header slide (or each
//! chapter that has none), a level-2 heading with the title of every other visible slide, then the
//! slide's speaker notes, paragraph by paragraph. A paragraph that names an element of its slide by
//! label (`code#1`, `fig#2`, `md#1`…) is followed by that element's picture; a slide whose notes
//! name none shows its own picture first. Text is set by `edu-markdown` (formulas included).
//! A block that does not fit in what is left of a page starts the next page; each page carries a
//! hidden title (the heading it continues), which the PDF export turns into its bookmark.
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
        for u in r["unset"].as_array().into_iter().flatten() {
            let field = |k: &str| u[k].as_str().unwrap_or_default().to_string();
            self.report.unset.push((field("source"), field("reason")));
        }
        self.y += h + SPACE;
        Ok(())
    }

    /// Markdown `text` at `size` points across the text column.
    fn text(&mut self, text: &str, size: f64) -> Result<(), EngineError> {
        let h = self.measure(text, size)?;
        self.room(h)?;
        self.put(text, size, h)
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
        match (&f.picture, &f.markdown) {
            (Some(pic), _) => self.picture(pic, &f.name)?,
            (None, Some(md)) => self.text(md, BODY_PT)?,
            (None, None) => return Ok(()),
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

/// `title` with the characters Markdown would read as markup escaped.
fn escape(title: &str) -> String {
    title.chars().flat_map(|c| if "\\*_`[]#<>$".contains(c) { vec!['\\', c] } else { vec![c] }).collect()
}

/// `book` laid out on pages of `paper` (points), as a presentation.
pub fn book(book: &Book, paper: (f64, f64)) -> Result<(Presentation, Report), EngineError> {
    let mut s = Session::new();
    s.execute("file.new", &json!({}))?;
    s.execute("design.slideSize", &json!({"w": paper.0, "h": paper.1, "scale": "none"}))?;
    let mut f = Flow { s, paper, y: MARGIN, heading: String::new(), waiting: Vec::new(), pages: 0, report: Report::default() };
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
