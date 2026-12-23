//! # html — a lesson as one web page (F10, P6.2)
//!
//! [`page`] writes the lesson model as one `index.html`: a contents list, then each chapter with
//! its slides — the slide's picture, its speaker notes (Markdown, read by `edu-markdown`'s parser,
//! formulas drawn by `edu-math` as inline SVG), and the text of its Edu elements: code blocks
//! highlighted as on the slide with a **Copy** button, Markdown and documentation pages as HTML.
//! Hidden slides are left out. Nothing runs code: launch buttons and code blocks say that running
//! needs the desktop app (P4.7 will add a local server).
//!
//! The page works without scripts; one short inline script adds the Copy buttons (F10 allows
//! script in exported output). Links keep their targets when they are web, mail, in-page or
//! relative addresses; other schemes (`javascript:`, `data:`…) keep only their text.
//!
//! ## Rust concepts used here
//! - `write!` into a `String` (`std::fmt::Write`) builds the page without temporary strings; its
//!   `Result` can't fail for a `String`, so it is dropped with `let _ =`.

use std::fmt::Write as _;

use deckcraft_engine::model::{Presentation, Shape, walk};
use edu_code::kind::CodeData;
use edu_core::element;
use edu_core::fallback::{Rgb, hex};
use edu_markdown::kind::MarkdownData;
use edu_markdown::markup::Paint;
use edu_markdown::parse::{Align, Block, Inline, Run, parse};
use serde_json::Value;

use crate::lesson::{Lesson, LessonSlide};

/// Points per em of the formulas' SVG (they scale with the page's text).
const MATH_PT: f64 = 16.0;

/// The page, and the formulas it had to leave as source with why.
pub struct Page {
    pub html: String,
    pub unset: Vec<(String, String)>,
}

/// The file name of slide `index`'s picture inside the export folder.
pub fn picture_name(index: usize) -> String {
    format!("slides/slide-{:03}.png", index + 1)
}

/// `lesson` (read from `doc`) as one HTML page; `colors` are the deck's theme colours, for text
/// coloured by a theme slot.
pub fn page(lesson: &Lesson, doc: &Presentation, colors: Option<[Rgb; 12]>) -> Page {
    let mut w = Writer { out: String::new(), unset: Vec::new(), colors, links: Vec::new() };
    let title = esc(&lesson.title);
    let _ = write!(
        w.out,
        "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>{title}</title>\n<style>{CSS}</style>\n</head>\n<body>\n<header><h1>{title}</h1></header>\n<nav aria-label=\"Contents\"><h2>Contents</h2><ol>"
    );
    for chapter in &lesson.chapters {
        let _ = write!(w.out, "<li>{}<ol>", esc(&chapter.title));
        for s in chapter.slides.iter().filter(|s| !s.hidden) {
            let _ = write!(w.out, "<li><a href=\"#slide-{}\">{}</a></li>", s.index + 1, esc(&slide_title(s)));
        }
        w.out.push_str("</ol></li>");
    }
    w.out.push_str("</ol></nav>\n<main>\n");
    for chapter in &lesson.chapters {
        let _ = write!(w.out, "<section>\n<h2>{}</h2>\n", esc(&chapter.title));
        for s in chapter.slides.iter().filter(|s| !s.hidden) {
            w.slide(s, doc);
        }
        w.out.push_str("</section>\n");
    }
    let _ = write!(w.out, "</main>\n<script>{SCRIPT}</script>\n</body>\n</html>\n");
    Page { html: w.out, unset: w.unset }
}

/// A book page and the picture files it links to: (file name inside the page's folder, bytes).
pub struct BookPage {
    pub html: String,
    pub unset: Vec<(String, String)>,
    pub files: Vec<(String, std::sync::Arc<[u8]>)>,
}

/// `book` as one HTML page whose pictures are files in `folder` (a name relative to the page),
/// written by the caller; `colors` are the deck's theme colours.
pub fn book_page(book: &crate::model::Book, folder: &str, colors: Option<[Rgb; 12]>) -> BookPage {
    use crate::model::Block as B;
    let mut w = Writer { out: String::new(), unset: Vec::new(), colors, links: Vec::new() };
    let mut files = Vec::new();
    let title = esc(&book.title);
    let lang = esc(book.lang.as_deref().unwrap_or("en"));
    let _ = write!(
        w.out,
        "<!DOCTYPE html>\n<html lang=\"{lang}\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>{title}</title>\n<style>{CSS}{BOOK_CSS}</style>\n</head>\n<body>\n<header><h1>{title}</h1></header>\n<nav aria-label=\"Contents\"><h2>{}</h2><ul>",
        if lang == "it" { "Indice" } else { "Contents" }
    );
    for b in &book.blocks {
        if let B::Heading { level: level @ 1..=2, number, text, id } = b {
            let _ = write!(w.out, "<li class=\"toc{level}\"><a href=\"#{id}\">{} {}</a></li>", esc(number), esc(text));
        }
    }
    w.out.push_str("</ul></nav>\n<main>\n");
    for b in &book.blocks {
        match b {
            B::Heading { level, number, text, id } => {
                let h = (level + 1).min(6);
                let _ = writeln!(w.out, "<h{h} id=\"{id}\">{} {}</h{h}>", esc(number), esc(text));
            }
            B::Text(t) => w.markdown(&parse(t)),
            B::Float(f) => {
                let _ = write!(w.out, "<figure id=\"{}\" class=\"{}\">", esc(&f.id), format!("{:?}", f.kind).to_lowercase());
                if let Some((language, text)) = &f.code {
                    let code = CodeData { language: language.clone(), text: text.clone(), ..CodeData::default() };
                    w.out.push_str("<div class=\"code\">");
                    w.code(&code);
                    w.out.push_str("</div>");
                } else if let Some(md) = &f.markdown {
                    w.out.push_str("<div class=\"box\">");
                    w.markdown(&parse(md));
                    w.out.push_str("</div>");
                } else if let Some(pic) = &f.picture {
                    let (ext, bytes) = match &pic.svg {
                        Some(svg) => ("svg", svg.clone()),
                        None => (pic.mime.rsplit('/').next().map(|e| if e == "jpeg" { "jpg" } else { e }).unwrap_or("png"), pic.data.clone()),
                    };
                    let name = format!("{}.{ext}", f.id);
                    let alt = if f.caption.is_empty() { f.name.clone() } else { f.caption.clone() };
                    let _ = write!(w.out, "<img src=\"{}/{}\" alt=\"{}\" loading=\"lazy\">", esc(folder), esc(&name), esc(&alt));
                    files.push((name, bytes));
                }
                let word = f.kind.word(book.lang.as_deref());
                let caption = if f.caption.is_empty() { String::new() } else { format!(" — {}", esc(&f.caption)) };
                let _ = writeln!(w.out, "<figcaption><b>{word} {}</b>{caption}</figcaption></figure>", esc(&f.number));
            }
        }
    }
    let _ = write!(w.out, "</main>\n<script>{BOOK_SCRIPT}</script>\n</body>\n</html>\n");
    BookPage { html: w.out, unset: w.unset, files }
}

fn slide_title(s: &LessonSlide) -> String {
    if s.title.trim().is_empty() { format!("Slide {}", s.index + 1) } else { s.title.clone() }
}

struct Writer {
    out: String,
    unset: Vec<(String, String)>,
    colors: Option<[Rgb; 12]>,
    /// The link targets of the Markdown being written.
    links: Vec<String>,
}

impl Writer {
    fn markdown(&mut self, doc: &edu_markdown::parse::Doc) {
        self.links = doc.links.clone();
        self.blocks(&doc.blocks);
    }

    fn slide(&mut self, s: &LessonSlide, doc: &Presentation) {
        let n = s.index + 1;
        let title = esc(&slide_title(s));
        let _ = write!(
            self.out,
            "<article id=\"slide-{n}\">\n<h3>{title}</h3>\n<img src=\"{}\" alt=\"Slide {n}: {title}\" loading=\"lazy\">\n",
            picture_name(s.index)
        );
        if !s.notes.trim().is_empty() {
            self.out.push_str("<div class=\"notes\">");
            self.markdown(&parse(&s.notes));
            self.out.push_str("</div>\n");
        }
        let Some(slide) = doc.slides.get(s.index) else { return };
        walk(&slide.shapes, &mut |shape: &Shape, _| {
            if let Ok(Some(e)) = element::read(shape) {
                self.element(&shape.name, &e.kind, &e.data);
            }
        });
        self.out.push_str("</article>\n");
    }

    fn element(&mut self, name: &str, kind: &str, data: &Value) {
        match kind {
            edu_code::kind::KIND => {
                let Ok(code) = serde_json::from_value::<CodeData>(data.clone()) else { return };
                let language = edu_code::highlight::language_name(&code.language).unwrap_or("Plain Text");
                let _ = write!(self.out, "<details open class=\"code\"><summary>{} · {}</summary>", esc(name), esc(language));
                self.code(&code);
                self.out.push_str("<p class=\"run\">Running this code needs the DeckCraft Edu desktop app.</p></details>\n");
            }
            edu_markdown::kind::KIND | edu_markdown::kind::DOCS_KIND => {
                let Ok(md) = serde_json::from_value::<MarkdownData>(data.clone()) else { return };
                let _ = write!(self.out, "<details class=\"text\"><summary>{}</summary>", esc(name));
                let mut doc = parse(&md.text);
                edu_markdown::parse::mark(&mut doc, &md.highlight);
                self.markdown(&doc);
                self.out.push_str("</details>\n");
            }
            edu_console::launch::KIND => {
                let label = data.get("label").and_then(Value::as_str).filter(|l| !l.is_empty()).unwrap_or(name);
                let _ = writeln!(self.out, "<p class=\"run\">Launch button “{}”: it runs in the DeckCraft Edu desktop app.</p>", esc(label));
            }
            _ => {}
        }
    }

    /// A code block as on its slide: its theme's colours, highlighted lines on a band.
    fn code(&mut self, code: &CodeData) {
        let theme = code.style.theme.clone().unwrap_or_else(|| edu_code::highlight::DEFAULT_THEME.into());
        let lit = edu_code::highlight::highlight_in(&code.text, &code.language, &theme, self.colors.as_ref())
            .or_else(|_| edu_code::highlight::highlight(&code.text, &code.language, edu_code::highlight::DEFAULT_THEME));
        let Ok(lit) = lit else {
            let _ = write!(self.out, "<pre><code>{}</code></pre>", esc(&code.text));
            return;
        };
        let background = lit.background.map(|b| format!(" style=\"background:{}\"", hex(b))).unwrap_or_default();
        let _ = write!(self.out, "<pre{background}><code>");
        for (k, line) in lit.lines.iter().enumerate() {
            let marked = code.highlight.iter().any(|[a, b]| (*a..=*b).contains(&(k + 1)));
            if marked {
                let _ = write!(self.out, "<span class=\"band\" style=\"background:{}\">", hex(lit.band));
            }
            for span in line {
                let _ = write!(self.out, "<span style=\"color:{}\">{}</span>", hex(span.color), esc(&span.text));
            }
            if marked {
                self.out.push_str("</span>");
            }
            self.out.push('\n');
        }
        self.out.push_str("</code></pre>");
    }

    fn blocks(&mut self, blocks: &[Block]) {
        for b in blocks {
            match b {
                Block::Para(runs) => {
                    let display = runs.iter().all(|r| r.style.display || r.text.trim().is_empty());
                    self.out.push_str(if display { "<p class=\"display\">" } else { "<p>" });
                    self.runs(runs);
                    self.out.push_str("</p>\n");
                }
                Block::Heading(level, runs) => {
                    // Headings inside notes sit below the slide's own h3.
                    let h = (*level + 3).min(6);
                    let _ = write!(self.out, "<h{h}>");
                    self.runs(runs);
                    let _ = writeln!(self.out, "</h{h}>");
                }
                Block::Code { language, text } => {
                    self.code(&CodeData { language: language.clone(), text: text.clone(), ..CodeData::default() });
                    self.out.push('\n');
                }
                Block::Quote(inner) => {
                    self.out.push_str("<blockquote>");
                    self.blocks(inner);
                    self.out.push_str("</blockquote>\n");
                }
                Block::List { start, items } => {
                    match start {
                        Some(n) => {
                            let _ = write!(self.out, "<ol start=\"{n}\">");
                        }
                        None => self.out.push_str("<ul>"),
                    }
                    for item in items {
                        self.out.push_str("<li>");
                        if let Some(done) = item.task {
                            let _ = write!(self.out, "<input type=\"checkbox\" disabled{}> ", if done { " checked" } else { "" });
                        }
                        self.blocks(&item.blocks);
                        self.out.push_str("</li>");
                    }
                    self.out.push_str(if start.is_some() { "</ol>\n" } else { "</ul>\n" });
                }
                Block::Rule => self.out.push_str("<hr>\n"),
                Block::Table { align, rows } => {
                    self.out.push_str("<table>");
                    for (r, row) in rows.iter().enumerate() {
                        self.out.push_str("<tr>");
                        let cell = if r == 0 { "th" } else { "td" };
                        for (c, runs) in row.iter().enumerate() {
                            let a = match align.get(c) {
                                Some(Align::Center) => " style=\"text-align:center\"",
                                Some(Align::Right) => " style=\"text-align:right\"",
                                _ => "",
                            };
                            let _ = write!(self.out, "<{cell}{a}>");
                            self.runs(runs);
                            let _ = write!(self.out, "</{cell}>");
                        }
                        self.out.push_str("</tr>");
                    }
                    self.out.push_str("</table>\n");
                }
            }
        }
    }

    fn runs(&mut self, runs: &[Run]) {
        for run in runs {
            if run.text == "\n" {
                self.out.push_str("<br>");
                continue;
            }
            if run.style.math {
                self.formula(&run.text, run.style);
                continue;
            }
            let href = run.style.href.and_then(|i| self.links.get(usize::from(i))).filter(|h| safe_href(h)).cloned();
            if let Some(h) = &href {
                let _ = write!(self.out, "<a href=\"{}\">", esc(h));
            }
            let tags = tags(run.style);
            let color = run.style.color.and_then(|p| match p {
                Paint::Rgb(c) => Some(c),
                Paint::Slot(k) => self.colors.and_then(|c| c.get(usize::from(k)).copied()),
            });
            if let Some(c) = color {
                let _ = write!(self.out, "<span style=\"color:{}\">", hex(c));
            }
            for t in &tags {
                let _ = write!(self.out, "<{t}>");
            }
            self.out.push_str(&esc(&run.text));
            for t in tags.iter().rev() {
                let _ = write!(self.out, "</{t}>");
            }
            if color.is_some() {
                self.out.push_str("</span>");
            }
            if href.is_some() {
                self.out.push_str("</a>");
            }
        }
    }

    /// A formula as inline SVG sized in em; one that can't be typeset stays as marked source.
    fn formula(&mut self, source: &str, style: Inline) {
        let notation = edu_markdown::layout::notation_of(style, None);
        let set = edu_markdown::layout::typeset(source, notation, style.display, MATH_PT)
            .and_then(|f| if f.missing.is_empty() { Ok(f) } else { Err(format!("no glyph for {}", f.missing.iter().collect::<String>())) });
        match set {
            Ok(f) => {
                let em = |v: f64| format!("{:.3}em", v / MATH_PT);
                let h = f.ascent + f.descent;
                let _ = write!(
                    self.out,
                    "<svg class=\"math\" role=\"img\" aria-label=\"{}\" viewBox=\"0 {:.2} {:.2} {:.2}\" style=\"width:{};height:{};vertical-align:-{}\"><path fill=\"currentColor\" d=\"{}\"/></svg>",
                    esc(source),
                    -f.ascent,
                    f.width,
                    h,
                    em(f.width),
                    em(h),
                    em(f.descent),
                    f.path.to_svg()
                );
            }
            Err(why) => {
                let _ = write!(self.out, "<code class=\"math-source\">{}</code>", esc(source));
                if !self.unset.iter().any(|(s, _)| s == source) {
                    self.unset.push((source.to_string(), why));
                }
            }
        }
    }
}

/// The HTML elements for a run's style, outermost first.
fn tags(s: Inline) -> Vec<&'static str> {
    [(s.bold, "strong"), (s.italic, "em"), (s.strike, "s"), (s.underline, "u"), (s.mark, "mark"), (s.code, "code")]
        .into_iter()
        .filter_map(|(on, t)| on.then_some(t))
        .collect()
}

/// Whether a link target may go into the page: web, mail and in-page addresses, or a relative
/// path; never a script or data URL.
fn safe_href(href: &str) -> bool {
    let h = href.trim().to_ascii_lowercase();
    let scheme = h.split_once(':').map(|(s, _)| s).filter(|s| !s.contains('/') && !s.contains('#') && !s.contains('?'));
    match scheme {
        Some(s) => matches!(s, "http" | "https" | "mailto"),
        None => true,
    }
}

/// `text` safe inside HTML text and attribute values.
pub fn esc(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

const CSS: &str = "body{font-family:system-ui,sans-serif;line-height:1.5;margin:0 auto;max-width:60rem;padding:1rem 1.5rem;color:#1d1d1f;background:#fff}\
img{max-width:100%;height:auto;border:1px solid #c8c8cc;border-radius:4px}\
article{margin:2rem 0;padding-bottom:1.5rem;border-bottom:1px solid #e0e0e4}\
pre{padding:.75rem 1rem;overflow-x:auto;border:1px solid #e0e0e4;border-radius:4px;background:#f6f6f8;font-size:.9rem}\
.band{display:inline-block;min-width:100%}\
details{margin:.75rem 0}summary{cursor:pointer;font-weight:600}\
.run{color:#5a5a60;font-size:.9rem}\
.display{text-align:center}svg.math{overflow:visible}\
table{border-collapse:collapse}th,td{border:1px solid #c8c8cc;padding:.25rem .5rem}\
blockquote{margin-left:0;padding-left:1rem;border-left:4px solid #8a8af0}\
button.copy{float:right;margin:.25rem}\
@media print{nav,button.copy{display:none}details{display:block}}";

/// Adds a Copy button to every code block; without scripts the page is the same minus the buttons.
const SCRIPT: &str = "document.querySelectorAll('details.code pre').forEach(function(p){var b=document.createElement('button');b.className='copy';b.type='button';b.textContent='Copy';b.addEventListener('click',function(){navigator.clipboard.writeText(p.innerText).then(function(){b.textContent='Copied';setTimeout(function(){b.textContent='Copy';},1500);});});p.parentNode.insertBefore(b,p);});";

/// The book page's own rules: numbered headings, figures with captions, a contents list.
const BOOK_CSS: &str = "figure{margin:1.25rem 0;text-align:center}figure .code,figure .box{text-align:left}\
figcaption{font-size:.9rem;color:#5a5a60;margin-top:.35rem}\
nav ul{list-style:none;padding-left:0}nav .toc2{padding-left:1.25rem}\
main h2{margin-top:2.5rem;border-bottom:1px solid #e0e0e4}\
.box{border:1px solid #e0e0e4;border-radius:4px;padding:.25rem 1rem}";

/// Copy buttons on the book's code.
const BOOK_SCRIPT: &str = "document.querySelectorAll('figure .code pre').forEach(function(p){var b=document.createElement('button');b.className='copy';b.type='button';b.textContent='Copy';b.addEventListener('click',function(){navigator.clipboard.writeText(p.innerText).then(function(){b.textContent='Copied';setTimeout(function(){b.textContent='Copy';},1500);});});p.parentNode.insertBefore(b,p);});";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_escaped_for_html() {
        assert_eq!(esc("<a href=\"x\">&'"), "&lt;a href=&quot;x&quot;&gt;&amp;&#39;");
    }

    #[test]
    fn only_web_mail_page_and_relative_links_keep_their_target() {
        for ok in ["https://x.org/a?b=1", "mailto:a@b.c", "#slide-3", "src/a.py", "../b.html#x"] {
            assert!(safe_href(ok), "{ok}");
        }
        for bad in ["javascript:alert(1)", " JavaScript:x", "data:text/html,x", "vbscript:x", "file:///etc/passwd"] {
            assert!(!safe_href(bad), "{bad}");
        }
    }
}
