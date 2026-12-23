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
use deckcraft_engine::model::{LayoutType, MediaId, Presentation, Shape, ShapeId, ShapeKind, Xfrm, walk};
use deckcraft_engine::{EngineError, Session};
use edu_markdown::kind::{MarkdownData, View};
use serde_json::json;

use crate::lesson::{Lesson, LessonSlide};

/// Page margin, in points.
const MARGIN: f64 = 56.0;
/// Space after a block, in points.
const SPACE: f64 = 8.0;
/// Body text size, and the lesson title's, in points.
const BODY_PT: f64 = 11.0;
const TITLE_PT: f64 = 22.0;
/// The tallest picture, as a share of the page's text height: two slides with their headings fit a page.
const TALLEST: f64 = 0.42;
/// Slide pictures are drawn at this many pixels per point.
const SCALE: f64 = 2.0;

/// What was put in the book.
#[derive(Debug, Default)]
pub struct Report {
    pub pages: usize,
    pub slides: usize,
    pub cited: usize,
    /// Formulas shown as source, with why.
    pub unset: Vec<(String, String)>,
}

/// The pages being filled.
struct Flow<'a> {
    s: Session,
    src: &'a Presentation,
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

impl Flow<'_> {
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

    /// A heading of `level` (1 or 2), put down with the next block; a title equal to the
    /// previous heading's (a slide named after its section) is not repeated.
    fn heading(&mut self, title: &str, level: usize) -> Result<(), EngineError> {
        let title = title.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" ");
        if title.is_empty() || title == self.heading {
            return Ok(());
        }
        self.heading.clone_from(&title);
        let size = if level == 1 { BODY_PT * 1.25 } else { BODY_PT };
        let text = format!("{} {}", "#".repeat(level), escape(&title));
        let h = self.measure(&text, size)?;
        self.waiting.push((text, size, h));
        Ok(())
    }
    /// A picture of `size` (points, its natural size), at most the column's width and
    /// [`TALLEST`] of the page; `fill` is its picture, already in the book.
    fn picture(&mut self, size: (f64, f64), name: &str, fill: impl FnOnce(&mut Presentation) -> Option<PictureFill>) -> Result<(), EngineError> {
        let (w, h) = (size.0.max(1.0), size.1.max(1.0));
        let k = (self.width() / w).min((self.bottom() - MARGIN) * TALLEST / h).min(1.0);
        let (w, h) = (w * k, h * k);
        self.room(h)?;
        let rect = Xfrm::new(MARGIN + (self.width() - w) / 2.0, self.y, w, h);
        self.s.edit(|doc, sel| {
            let fill = fill(doc).ok_or_else(|| bad(CMD, "the book has no room for more pictures"))?;
            let id = ShapeId(doc.alloc_id().ok_or_else(|| bad(CMD, "the book has no room for more objects"))?);
            let shape = Shape { id, name: name.to_string(), xfrm: Some(rect), kind: ShapeKind::Picture { fill }, ..Default::default() };
            deckcraft_engine::shapes_mut(doc, sel).ok_or_else(|| bad(CMD, "no page"))?.push(shape);
            Ok(())
        })?;
        self.y += h + SPACE;
        Ok(())
    }

    /// The picture of slide `index`.
    fn slide_picture(&mut self, index: usize) -> Result<(), EngineError> {
        let (png, ..) = deckcraft_engine::cmd::file::render_png(self.src, index, SCALE, false);
        let size = (self.src.slide_size.width, self.src.slide_size.height);
        self.picture(size, &format!("Slide {}", index + 1), |doc| {
            Some(PictureFill { media: doc.add_media("slide.png", "image/png", png)?, ..Default::default() })
        })
    }

    /// A copy of picture `shape` of the lesson (an element, a figure).
    fn element(&mut self, shape: &Shape) -> Result<(), EngineError> {
        let (ShapeKind::Picture { fill }, Some(x)) = (&shape.kind, shape.xfrm) else { return Ok(()) };
        let src = self.src;
        let copy = |doc: &mut Presentation, id: MediaId| {
            let m = src.media.iter().find(|m| m.id == id)?;
            doc.add_media(&m.name, &m.content_type, m.data.to_vec())
        };
        let fill = fill.clone();
        self.picture((x.w, x.h), &shape.name, |doc| {
            let media = copy(doc, fill.media)?;
            let svg = fill.svg.and_then(|id| copy(doc, id));
            Some(PictureFill { media, svg, ..fill })
        })?;
        self.report.cited += 1;
        Ok(())
    }

    /// Slide `sl`: its heading, then its picture or the elements its notes name, with the notes.
    fn slide(&mut self, sl: &LessonSlide) -> Result<(), EngineError> {
        let Some(slide) = self.src.slides.get(sl.index) else { return Ok(()) };
        let section = self.src.layout(slide.layout).is_some_and(|(_, l)| l.kind == LayoutType::SectionHeader);
        self.heading(&sl.title, if section { 1 } else { 2 })?;
        let mut labelled = Vec::new();
        walk(&slide.shapes, &mut |x: &Shape, _| {
            if x.name.contains('#') && matches!(x.kind, ShapeKind::Picture { .. }) {
                labelled.push(x.clone());
            }
        });
        let paragraphs: Vec<&str> = sl.notes.split("\n\n").map(str::trim).filter(|p| !p.is_empty()).collect();
        let cites = |p: &str| labelled.iter().filter(|x| names(p, &x.name)).cloned().collect::<Vec<_>>();
        if !section && paragraphs.iter().all(|p| cites(p).is_empty()) {
            self.slide_picture(sl.index)?;
        }
        for p in paragraphs {
            self.text(p, BODY_PT)?;
            for x in cites(p) {
                self.element(&x)?;
            }
        }
        self.report.slides += 1;
        Ok(())
    }
}

/// Does `text` name `label` as a whole word (`code#1` but not `code#12`)?
fn names(text: &str, label: &str) -> bool {
    let word = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '#' || c == '_');
    text.match_indices(label).any(|(i, _)| !word(text[..i].chars().next_back()) && !word(text[i + label.len()..].chars().next()))
}

/// `title` with the characters Markdown would read as markup escaped.
fn escape(title: &str) -> String {
    title.chars().flat_map(|c| if "\\*_`[]#<>$".contains(c) { vec!['\\', c] } else { vec![c] }).collect()
}

/// The lesson `lesson` of `src` laid out on pages of `paper` (points), as a presentation.
pub fn book(src: &Presentation, lesson: &Lesson, paper: (f64, f64)) -> Result<(Presentation, Report), EngineError> {
    let mut s = Session::new();
    s.execute("file.new", &json!({}))?;
    s.execute("design.slideSize", &json!({"w": paper.0, "h": paper.1, "scale": "none"}))?;
    let mut f = Flow { s, src, paper, y: MARGIN, heading: String::new(), waiting: Vec::new(), pages: 0, report: Report::default() };
    f.page()?;
    f.s.execute("slide.delete", &json!({"index": 0}))?;
    f.heading.clone_from(&lesson.title);
    f.text(&format!("# {}", escape(&lesson.title)), TITLE_PT / 1.5)?;
    let own_chapters = lesson.chapters.len() > 1 || lesson.chapters.first().is_some_and(|c| c.title != lesson.title);
    for chapter in &lesson.chapters {
        let shown: Vec<&LessonSlide> = chapter.slides.iter().filter(|sl| !sl.hidden).collect();
        let opens = shown
            .first()
            .and_then(|sl| src.slides.get(sl.index))
            .and_then(|sl| src.layout(sl.layout))
            .is_some_and(|(_, l)| l.kind == LayoutType::SectionHeader);
        if own_chapters && !opens && !shown.is_empty() {
            f.heading(&chapter.title, 1)?;
        }
        for sl in shown {
            f.slide(sl)?;
        }
    }
    f.room(0.0)?;
    f.report.pages = f.pages;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_label_is_named_only_as_a_whole_word() {
        assert!(names("See code#1, then run it.", "code#1"));
        assert!(names("code#1", "code#1"));
        assert!(!names("See code#12.", "code#1"));
        assert!(!names("mycode#1", "code#1"));
    }
}
