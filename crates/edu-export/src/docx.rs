//! # docx — the book as a Word document (F15, D-093)
//!
//! ## What it does
//! [`docx`] writes a [`Book`] as Markdown for `craft-markdown`, which reads it into a
//! `craft-wordmodel` document (headings, lists, tables, code, links, `<a id>` bookmarks, and
//! pictures given as `data:` addresses), then `craft-docx` writes the `.docx`. The book's own parts
//! are turned into that Markdown here:
//! - notes text is read by `edu-markdown`'s parser and written back as plain CommonMark, with each
//!   formula drawn by `edu-math` as a PNG picture in the line (Word equations later);
//! - floats become a picture (or the code / Markdown as text) and a caption line;
//! - code is coloured as on the slides: each line's highlighted spans are kept in order and,
//!   after reading, laid on the `Code` paragraphs the reader made of the fence, line by line;
//! - after reading, pictures get their size in points (the reader assumes 96 dpi) and pictures and
//!   captions are centred.
//!
//! ## Libraries used and why
//! `craft-markdown` / `craft-wordmodel` / `craft-docx` from storytold/craft-libs (rule 9: the
//! shared codecs, not a second OOXML writer here).
//!
//! ## Rust concepts used here
//! - `Arc::make_mut` changes a block shared by the document only after copying it, so the
//!   reader's blocks can be adjusted in place.

use std::collections::{HashMap, VecDeque};
use std::fmt::Write as _;
use std::sync::Arc;

use craft_wordmodel::para::Run as WRun;
use craft_wordmodel::{Align, Block as WBlock, InlineObject, Rgb as WRgb, TextColor};
use edu_core::fallback::Span;
use edu_markdown::parse::{Block, Run, parse};

use crate::model::{Block as B, Book, Picture};

/// Formulas are drawn at this size in points (body text), and pictures of them at 3 px per point.
const MATH_PT: f64 = 11.0;
const MATH_SCALE: f64 = 3.0;
/// The paragraph style `craft-markdown` gives code lines.
const CODE_STYLE: &str = "Code";

/// The Markdown being written and what to fix after reading it.
#[derive(Default)]
struct Out {
    md: String,
    /// Picture sizes in points, by their alt text.
    sizes: HashMap<String, (f32, f32)>,
    /// Paragraph texts to centre (captions).
    centred: Vec<String>,
    /// Formulas left as source, with why.
    unset: Vec<(String, String)>,
    /// The coloured lines of the code written so far, in order.
    code: VecDeque<Vec<Span>>,
}

/// The Word document of `book`, and the formulas left as their source.
pub fn docx(book: &Book) -> Result<(Vec<u8>, Vec<(String, String)>), String> {
    let mut o = Out::default();
    let _ = writeln!(o.md, "# {}\n", inline_text(&book.title));
    for b in &book.blocks {
        match b {
            B::Heading { level, number, text, id } => {
                let _ = writeln!(o.md, "<a id=\"{id}\"></a>\n\n{} {} {}\n", "#".repeat(usize::from(*level + 1).min(6)), number, inline_text(text));
            }
            B::Text(t) => o.markdown(t),
            B::Float(f) => {
                let _ = writeln!(o.md, "<a id=\"{}\"></a>\n", f.id);
                if let Some((language, text)) = &f.code {
                    let mut s = String::new();
                    o.fence(language, text, "", &mut s);
                    o.md.push_str(&s);
                } else if let Some(md) = &f.markdown {
                    o.markdown(md);
                } else if let Some(pic) = &f.picture {
                    o.picture(&f.id, pic);
                }
                let caption = if f.caption.is_empty() { String::new() } else { format!(" — {}", f.caption) };
                let line = format!("{} {}{caption}", f.kind.word(book.lang.as_deref()), f.number);
                let _ = writeln!(o.md, "*{}*\n", inline_text(&line));
                o.centred.push(line);
            }
        }
    }
    let mut doc = craft_markdown::import(&o.md);
    for block in &mut doc.body {
        let WBlock::Para(p) = Arc::make_mut(block) else { continue };
        if p.props.style.as_deref() == Some(CODE_STYLE) {
            o.colour(p);
            continue;
        }
        let mut only_picture = !p.objects.is_empty();
        for obj in &mut p.objects {
            match obj {
                InlineObject::Image { alt, w, h, .. } => {
                    if let Some(&(sw, sh)) = o.sizes.get(alt.as_str()) {
                        (*w, *h) = (sw, sh);
                    }
                    if alt.starts_with("math-") {
                        only_picture = false;
                    }
                }
                _ => only_picture = false,
            }
        }
        let text: String = p.text.chars().filter(|c| *c != craft_wordmodel::para::OBJ).collect();
        if (only_picture && text.trim().is_empty()) || o.centred.iter().any(|c| c == text.trim()) {
            p.props.align = Some(Align::Center);
        }
    }
    let bytes = craft_docx::write(&doc).map_err(|e| e.to_string())?;
    Ok((bytes, o.unset))
}

/// `text` with the characters Markdown reads as markup escaped.
fn inline_text(text: &str) -> String {
    text.chars().flat_map(|c| if "\\*_`[]#<>$!|".contains(c) { vec!['\\', c] } else { vec![c] }).collect()
}

impl Out {
    /// A fenced code block, its lines' colours kept for [`Out::colour`].
    fn fence(&mut self, language: &str, text: &str, indent: &str, s: &mut String) {
        let text = text.trim_end_matches('\n');
        let fence = if text.contains("```") { "~~~~" } else { "```" };
        let _ = writeln!(s, "{indent}{fence}{language}");
        for line in text.lines() {
            let _ = writeln!(s, "{indent}{line}");
        }
        let _ = writeln!(s, "{indent}{fence}\n");
        if let Ok(lit) = edu_code::highlight::highlight(text, language, edu_code::highlight::DEFAULT_THEME) {
            self.code.extend(lit.lines);
        }
    }

    /// Colour code paragraph `p` with the next kept line whose text it is; lines before that one
    /// (a fence the reader read otherwise) are dropped, and a paragraph matching none stays plain.
    fn colour(&mut self, p: &mut craft_wordmodel::para::Paragraph) {
        let text = |l: &Vec<Span>| l.iter().map(|s| s.text.as_str()).collect::<String>();
        let Some(at) = self.code.iter().position(|l| text(l) == p.text) else { return };
        self.code.drain(..at);
        let Some(line) = self.code.pop_front() else { return };
        let base = p.runs.first().map(|r| r.props.clone()).unwrap_or_default();
        p.runs = line
            .iter()
            .filter(|s| !s.text.is_empty())
            .map(|s| {
                let mut props = base.clone();
                props.color = Some(TextColor::Rgb(WRgb(s.color[0], s.color[1], s.color[2])));
                WRun { len: s.text.len(), props }
            })
            .collect();
    }

    /// A picture as a `data:` address in its own paragraph, sized later by `alt`.
    fn picture(&mut self, alt: &str, pic: &Picture) {
        let (w, h) = (pic.size.0.max(1.0), pic.size.1.max(1.0));
        // The page's text width at most, as Word would.
        let k = (451.0 / w).min(1.0);
        self.sizes.insert(alt.to_string(), ((w * k) as f32, (h * k) as f32));
        let _ = writeln!(self.md, "![{alt}](data:{};base64,{})\n", pic.mime, deckcraft_engine::cmd::base64_encode(&pic.data));
    }

    /// Notes Markdown (edu-markdown's dialect) written as CommonMark with formula pictures.
    fn markdown(&mut self, text: &str) {
        let doc = parse(text);
        let mut s = String::new();
        self.blocks(&doc.blocks, &doc.links, "", &mut s);
        self.md.push_str(&s);
        self.md.push('\n');
    }

    fn blocks(&mut self, blocks: &[Block], links: &[String], indent: &str, s: &mut String) {
        for b in blocks {
            match b {
                Block::Para(runs) => {
                    let _ = writeln!(s, "{indent}{}\n", self.runs(runs, links));
                }
                Block::Heading(level, runs) => {
                    // Headings inside notes sit below the book's own (levels 1–3 are taken).
                    let _ = writeln!(s, "{indent}{} {}\n", "#".repeat(usize::from(*level + 3).min(6)), self.runs(runs, links));
                }
                Block::Code { language, text } => self.fence(language, text, indent, s),
                Block::Quote(inner) => {
                    let mut q = String::new();
                    self.blocks(inner, links, "", &mut q);
                    for line in q.lines() {
                        let _ = writeln!(s, "{indent}> {line}");
                    }
                    s.push('\n');
                }
                Block::List { start, items } => {
                    for (k, item) in items.iter().enumerate() {
                        let bullet = match start {
                            Some(n) => format!("{}. ", n + k as u64),
                            None => "- ".to_string(),
                        };
                        let pad = " ".repeat(bullet.len());
                        let mut inner = String::new();
                        self.blocks(&item.blocks, links, "", &mut inner);
                        for (n, line) in inner.trim_end().lines().enumerate() {
                            let lead = if n == 0 { bullet.as_str() } else { pad.as_str() };
                            let _ = writeln!(s, "{indent}{}{line}", if line.is_empty() { "" } else { lead });
                        }
                    }
                    s.push('\n');
                }
                Block::Rule => {
                    let _ = writeln!(s, "{indent}---\n");
                }
                Block::Table { rows, .. } => {
                    for (r, row) in rows.iter().enumerate() {
                        let cells: Vec<String> = row.iter().map(|c| self.runs(c, links).replace('|', "\\|")).collect();
                        let _ = writeln!(s, "{indent}| {} |", cells.join(" | "));
                        if r == 0 {
                            let _ = writeln!(s, "{indent}|{}", "---|".repeat(cells.len().max(1)));
                        }
                    }
                    s.push('\n');
                }
            }
        }
    }

    fn runs(&mut self, runs: &[Run], links: &[String]) -> String {
        let mut s = String::new();
        for run in runs {
            if run.text == "\n" {
                s.push_str("  \n");
                continue;
            }
            if run.style.math {
                s.push_str(&self.formula(&run.text, run));
                continue;
            }
            let mut t = if run.style.code { format!("`{}`", run.text.replace('`', "'")) } else { inline_text(&run.text) };
            if t.trim().is_empty() {
                s.push_str(&t);
                continue;
            }
            for (on, mark) in [(run.style.bold, "**"), (run.style.italic, "*"), (run.style.strike, "~~")] {
                if on {
                    t = format!("{mark}{t}{mark}");
                }
            }
            match run.style.href.and_then(|i| links.get(usize::from(i))) {
                Some(h) if !h.contains(char::is_whitespace) && !h.to_ascii_lowercase().starts_with("javascript:") => {
                    let _ = write!(s, "[{t}]({h})");
                }
                _ => s.push_str(&t),
            }
        }
        s
    }

    /// A formula as a PNG picture in the line; one that can't be typeset stays as code.
    fn formula(&mut self, source: &str, run: &Run) -> String {
        let notation = edu_markdown::layout::notation_of(run.style, None);
        let set = edu_markdown::layout::typeset(source, notation, run.style.display, MATH_PT);
        let drawn = set.ok().filter(|f| f.missing.is_empty()).and_then(|f| {
            let (w, h) = (f.width.max(0.5), (f.ascent + f.descent).max(0.5));
            let svg = format!(
                "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w:.2}\" height=\"{h:.2}\" viewBox=\"0 {:.2} {w:.2} {h:.2}\"><path fill=\"#000\" d=\"{}\"/></svg>",
                -f.ascent,
                f.path.to_svg()
            );
            let png = edu_core::fallback::png(svg.as_bytes(), w.max(h) * MATH_SCALE).ok()?;
            Some((png, w, h))
        });
        match drawn {
            Some((png, w, h)) => {
                let alt = format!("math-{}", self.sizes.len());
                self.sizes.insert(alt.clone(), (w as f32, h as f32));
                format!("![{alt}](data:image/png;base64,{})", deckcraft_engine::cmd::base64_encode(&png))
            }
            None => {
                if !self.unset.iter().any(|(s, _)| s == source) {
                    self.unset.push((source.to_string(), "the formula can't be typeset".into()));
                }
                format!("`{}`", source.replace('`', "'"))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Float, FloatKind};

    fn png() -> Picture {
        let mut bytes = Vec::new();
        let img = image::RgbaImage::from_pixel(40, 20, image::Rgba([200, 30, 30, 255]));
        let _ = img.write_to(&mut std::io::Cursor::new(&mut bytes), image::ImageFormat::Png);
        Picture { mime: "image/png".into(), data: Arc::from(bytes), svg: None, size: (300.0, 150.0) }
    }

    #[test]
    fn headings_text_formulas_and_a_captioned_picture_reach_the_word_document() {
        let float = |kind, picture, code| {
            B::Float(Float {
                kind,
                number: "1.1".into(),
                caption: "The pipeline".into(),
                id: "figure-1-1".into(),
                picture,
                code,
                markdown: None,
                file: None,
                name: "fig#1".into(),
                slide: None,
            })
        };
        let book = Book {
            title: "Lesson".into(),
            lang: Some("it".into()),
            blocks: vec![
                B::Heading { level: 1, number: "1".into(), text: "Colours".into(), id: "h-1".into() },
                B::Text("See [Figura 1.1](#figure-1-1): **bold** and $x^2$.\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\n```python\n    def f(x):\n        return x\n```".into()),
                float(FloatKind::Figure, Some(png()), None),
                float(FloatKind::Listing, None, Some(("python".into(), "print(1)".into()))),
            ],
            missing: vec![],
        };
        let (bytes, unset) = docx(&book).unwrap();
        assert!(unset.is_empty(), "{unset:?}");
        let doc = craft_docx::read(&bytes).unwrap();
        let paras: Vec<&craft_wordmodel::Paragraph> = doc.body.iter().filter_map(|b| b.as_para()).collect();
        let text: Vec<String> = paras.iter().map(|p| p.text.clone()).collect();
        assert!(text.iter().any(|t| t.contains("1 Colours")), "{text:?}");
        assert!(text.iter().any(|t| t.contains("print(1)")), "the code as text");
        let colours = |line: &str| {
            let p = paras.iter().find(|p| p.text == line).unwrap_or_else(|| panic!("{line:?} in {text:?}"));
            p.runs.iter().filter_map(|r| r.props.color).collect::<std::collections::HashSet<_>>().len()
        };
        for line in ["print(1)", "    def f(x):"] {
            assert!(colours(line) > 1, "{line:?} is coloured as code");
        }
        assert!(doc.body.iter().any(|b| b.as_table().is_some()), "the table is a table");
        let pictures: Vec<(String, f32, Option<Align>)> = paras
            .iter()
            .flat_map(|p| {
                p.objects.iter().filter_map(move |o| match o {
                    InlineObject::Image { alt, w, .. } => Some((alt.clone(), *w, p.props.align)),
                    _ => None,
                })
            })
            .collect();
        let figure = pictures.iter().find(|p| p.0 == "figure-1-1").unwrap_or_else(|| panic!("{pictures:?}"));
        assert!((figure.1 - 300.0).abs() < 1.0 && figure.2 == Some(Align::Center), "sized in points and centred: {figure:?}");
        let formula = pictures.iter().find(|p| p.0.starts_with("math-")).unwrap_or_else(|| panic!("{pictures:?}"));
        assert!(formula.1 < 40.0, "a formula is text sized: {formula:?}");
        let caption = paras.iter().find(|p| p.text.contains("Figura 1.1 — The pipeline")).unwrap();
        assert_eq!(caption.props.align, Some(Align::Center));
    }
}
