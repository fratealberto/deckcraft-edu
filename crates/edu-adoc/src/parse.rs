//! # parse — an AsciiDoc lesson read into slides (F11c, D-083)
//!
//! A line-based reader for the subset reveal.js lessons use: the document title and attributes,
//! `==`/`===` slide titles, paragraphs and lists (into Markdown, see [`crate::inline`]),
//! delimited blocks, block attributes and roles, block macros and `include::`. What it can't
//! turn into an Edu element is listed in [`Doc::skipped`] with its line, never dropped silently.
//!
//! ## Rust concepts used here
//! - `enum Item` with data in each variant: one type for "anything a slide can hold", matched
//!   exhaustively where it is placed on the slide.
//! - `line.strip_prefix("…")` returns `Option<&str>`: `if let Some(rest) = …` tests and cuts at once.

use std::collections::BTreeMap;

use crate::inline::to_markdown;

/// Diagram block styles taken as `edu.diagram` languages.
const DIAGRAMS: [&str; 12] =
    ["graphviz", "plantuml", "mermaid", "ditaa", "blockdiag", "seqdiag", "d2", "nomnoml", "pikchr", "svgbob", "wavedrom", "erd"];

/// Something a slide holds, in reading order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Item {
    /// Markdown text: paragraphs, lists, quotes, tables, formulas.
    Text(String),
    /// A listing written in the lesson.
    Code {
        language: String,
        text: String,
    },
    /// A source file shown as a code block: the whole file, or one function (`pycode`).
    CodeFile {
        path: String,
        language: Option<String>,
        symbol: Option<String>,
    },
    /// A picture; `right` when the lesson floats it to the right of the text.
    Picture {
        path: String,
        right: bool,
    },
    /// A program the slide starts (`pyexe::`).
    Launch {
        path: String,
        caption: String,
    },
    Diagram {
        language: String,
        source: String,
    },
    /// Documentation to import later (`cvhelp`, `pyhelp`, `pydoc`): nothing runs while importing.
    Docs {
        source: String,
        symbol: String,
    },
}

/// One slide: its title, what it holds and its speaker notes (Markdown).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Slide {
    /// 1 for the title slide, 2 for `==`, 3 for `===`.
    pub level: u8,
    pub title: String,
    pub items: Vec<Item>,
    pub notes: String,
    /// The line of its title, from 1.
    pub line: usize,
}

/// A line left out, and what it was.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Skip {
    pub line: usize,
    pub what: String,
}

/// The lesson read.
#[derive(Clone, Debug, Default)]
pub struct Doc {
    pub title: String,
    pub subtitle: String,
    pub attrs: BTreeMap<String, String>,
    pub slides: Vec<Slide>,
    pub skipped: Vec<Skip>,
}

/// A block's attribute line (`[source,python]`, `[.notes]`, `[graphviz, width=300]`).
#[derive(Clone, Debug, Default)]
struct Attrs {
    /// The first positional value (`source`, `stem`, `graphviz`, `quote`…), without its roles.
    style: String,
    positional: Vec<String>,
    roles: Vec<String>,
    named: BTreeMap<String, String>,
}

impl Attrs {
    fn parse(inner: &str) -> Attrs {
        let mut a = Attrs::default();
        for (k, part) in split_attrs(inner).into_iter().enumerate() {
            let part = part.trim();
            if let Some((key, value)) = part.split_once('=') {
                a.named.insert(key.trim().to_string(), value.trim().trim_matches('"').to_string());
                continue;
            }
            if k == 0 {
                // `style.role1.role2#id%option`.
                let head = part.split(['#', '%']).next().unwrap_or_default();
                let mut pieces = head.split('.');
                a.style = pieces.next().unwrap_or_default().to_string();
                a.roles.extend(pieces.filter(|r| !r.is_empty()).map(str::to_string));
                if let Some(role) = a.named.get("role") {
                    a.roles.push(role.clone());
                }
            }
            a.positional.push(part.to_string());
        }
        if let Some(role) = a.named.get("role") {
            a.roles.extend(role.split_whitespace().map(str::to_string));
        }
        a
    }

    fn has_role(&self, role: &str) -> bool {
        self.roles.iter().any(|r| r.eq_ignore_ascii_case(role))
    }

    fn notes(&self) -> bool {
        self.has_role("notes") || self.style.eq_ignore_ascii_case("NOTE") && self.has_role("speaker")
    }
}

/// `a, b="x, y", c` split at the commas outside quotes.
fn split_attrs(s: &str) -> Vec<String> {
    let (mut out, mut cur, mut quoted) = (Vec::new(), String::new(), false);
    for c in s.chars() {
        match c {
            '"' => {
                quoted = !quoted;
                cur.push(c);
            }
            ',' if !quoted => out.push(std::mem::take(&mut cur)),
            _ => cur.push(c),
        }
    }
    if !cur.trim().is_empty() || !out.is_empty() {
        out.push(cur);
    }
    out
}

/// A block macro line `name::target[attrs]`.
fn block_macro(line: &str) -> Option<(&str, &str, &str)> {
    let (name, rest) = line.split_once("::")?;
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
        return None;
    }
    let open = rest.find('[')?;
    if rest[..open].contains(char::is_whitespace) {
        return None;
    }
    let inner = rest[open + 1..].strip_suffix(']')?;
    Some((name, &rest[..open], inner))
}

/// The language of a source file, by its extension.
fn language_of(path: &str) -> Option<String> {
    let ext = path.rsplit_once('.')?.1.to_ascii_lowercase();
    let lang = match ext.as_str() {
        "py" => "python",
        "c" | "h" => "c",
        "cpp" | "cc" | "hpp" | "cxx" => "cpp",
        "js" => "javascript",
        "ts" => "typescript",
        "rs" => "rust",
        "java" => "java",
        "sh" | "bash" => "bash",
        "ps1" => "powershell",
        "m" => "matlab",
        "json" => "json",
        "yaml" | "yml" => "yaml",
        "toml" => "toml",
        "html" => "html",
        "css" => "css",
        "md" => "markdown",
        "txt" | "csv" => "text",
        _ => return None,
    };
    Some(lang.to_string())
}

fn delimiter(line: &str) -> Option<&str> {
    let t = line.trim_end();
    let same = |c: char, min: usize| t.len() >= min && t.chars().all(|x| x == c);
    if t == "--" || t == "|===" || same('-', 4) || same('.', 4) || same('+', 4) || same('_', 4) || same('=', 4) || same('*', 4) || same('/', 4) {
        Some(t)
    } else if t.starts_with("```") {
        Some("```")
    } else {
        None
    }
}

struct Parser<'a> {
    lines: Vec<&'a str>,
    i: usize,
    doc: Doc,
    attrs: Option<Attrs>,
    title: Option<String>,
    /// Open blocks read through (`--`, `====`, `****` without a style): their closing lines.
    open: Vec<String>,
    /// Paragraph or list lines waiting for a blank line.
    para: Vec<String>,
}

/// Read a whole lesson.
pub fn parse(text: &str) -> Doc {
    let mut p = Parser { lines: text.lines().collect(), i: 0, doc: Doc::default(), attrs: None, title: None, open: Vec::new(), para: Vec::new() };
    p.run();
    p.doc
}

impl Parser<'_> {
    fn skip(&mut self, what: impl Into<String>) {
        self.doc.skipped.push(Skip { line: self.i + 1, what: what.into() });
    }

    /// The slide items go to: the last one, or a title slide made for text before any title.
    fn slide(&mut self) -> &mut Slide {
        if self.doc.slides.is_empty() {
            self.doc.slides.push(Slide { level: 1, title: self.doc.title.clone(), line: 1, ..Slide::default() });
        }
        let last = self.doc.slides.len() - 1;
        &mut self.doc.slides[last]
    }

    fn push(&mut self, item: Item) {
        self.flush();
        self.slide().items.push(item);
    }

    /// Markdown text, joined to the slide's last text when that is the last item.
    fn push_text(&mut self, md: String) {
        if md.trim().is_empty() {
            return;
        }
        let slide = self.slide();
        if let Some(Item::Text(t)) = slide.items.last_mut() {
            t.push_str("\n\n");
            t.push_str(&md);
        } else {
            slide.items.push(Item::Text(md));
        }
    }

    /// The paragraph or list read so far, as Markdown.
    fn flush(&mut self) {
        if self.para.is_empty() {
            return;
        }
        let lines = std::mem::take(&mut self.para);
        let md: Vec<String> = lines.iter().map(|l| self.line_md(l)).collect();
        self.push_text(md.join("\n"));
    }

    /// One paragraph or list line as Markdown.
    fn line_md(&self, line: &str) -> String {
        let attrs = &self.doc.attrs;
        let t = line.trim_start();
        // A hard break (` +` at the end) is two spaces in Markdown.
        let (t, hard) = match t.strip_suffix(" +") {
            Some(rest) => (rest, true),
            None => (t, false),
        };
        let tail = if hard { "  " } else { "" };
        let bullets = t.chars().take_while(|c| *c == '*').count();
        if bullets > 0 && t[bullets..].starts_with(' ') {
            return format!("{}- {}{tail}", "  ".repeat(bullets - 1), to_markdown(t[bullets..].trim(), attrs));
        }
        if let Some(rest) = t.strip_prefix("- ") {
            return format!("- {}{tail}", to_markdown(rest.trim(), attrs));
        }
        let dots = t.chars().take_while(|c| *c == '.').count();
        if dots > 0 && t[dots..].starts_with(' ') {
            return format!("{}1. {}{tail}", "   ".repeat(dots - 1), to_markdown(t[dots..].trim(), attrs));
        }
        if let Some((term, def)) = t.split_once(":: ").filter(|(term, _)| !term.contains(' ') || term.len() < 40) {
            return format!("- **{}**: {}{tail}", to_markdown(term, attrs), to_markdown(def, attrs));
        }
        for (label, word) in [("NOTE: ", "Note"), ("TIP: ", "Tip"), ("IMPORTANT: ", "Important"), ("WARNING: ", "Warning"), ("CAUTION: ", "Caution")]
        {
            if let Some(rest) = t.strip_prefix(label) {
                return format!("> **{word}:** {}{tail}", to_markdown(rest, attrs));
            }
        }
        format!("{}{tail}", to_markdown(t, attrs))
    }

    /// The lines up to the closing `delim` (the closing line is passed over).
    fn block_lines(&mut self, delim: &str) -> Vec<String> {
        let mut out = Vec::new();
        self.i += 1;
        while self.i < self.lines.len() {
            let line = self.lines[self.i];
            if line.trim_end() == delim {
                break;
            }
            out.push(line.to_string());
            self.i += 1;
        }
        out
    }

    fn run(&mut self) {
        while self.i < self.lines.len() {
            let line = self.lines[self.i];
            self.line(line);
            self.i += 1;
        }
        self.flush();
    }

    fn line(&mut self, line: &str) {
        let t = line.trim_end();
        if t.trim().is_empty() {
            self.flush();
            return;
        }
        // Comments and conditional lines.
        if t.starts_with("//") && !t.starts_with("////") {
            return;
        }
        if t.starts_with("ifeval::") || t.starts_with("ifdef::") || t.starts_with("ifndef::") || t.starts_with("endif::") {
            return;
        }
        if self.open.last().is_some_and(|d| d == t) {
            self.flush();
            self.open.pop();
            return;
        }
        // Attributes: `:name: value`.
        if let Some(rest) = t.strip_prefix(':')
            && let Some((name, value)) = rest.split_once(':')
            && !name.contains(' ')
            && !name.is_empty()
            && self.para.is_empty()
        {
            let value = value.trim().to_string();
            match name.to_ascii_lowercase().as_str() {
                "doctitle" | "title" if !value.is_empty() => self.doc.title = value.clone(),
                "course_title" | "subtitle" => self.doc.subtitle = value.clone(),
                _ => {}
            }
            self.doc.attrs.insert(name.to_string(), value);
            return;
        }
        // Titles.
        let level = t.chars().take_while(|c| *c == '=').count();
        if (1..=5).contains(&level) && t[level..].starts_with(' ') && self.para.is_empty() {
            self.flush();
            let title = to_markdown(t[level..].trim(), &self.doc.attrs);
            self.attrs = None;
            match level {
                1 => self.doc.title = title,
                2 | 3 => self.doc.slides.push(Slide { level: level as u8, title, line: self.i + 1, ..Slide::default() }),
                _ => self.push_text(format!("### {title}")),
            }
            return;
        }
        // Block attribute line and block title.
        if t.starts_with('[') && t.ends_with(']') && self.para.is_empty() && !t.starts_with("[[") {
            self.flush();
            self.attrs = Some(Attrs::parse(&t[1..t.len() - 1]));
            return;
        }
        if t.starts_with("[[") && t.ends_with("]]") {
            return;
        }
        if let Some(rest) = t.strip_prefix('.')
            && self.para.is_empty()
            && rest.chars().next().is_some_and(|c| !c.is_whitespace() && c != '.')
        {
            self.title = Some(to_markdown(rest, &self.doc.attrs));
            return;
        }
        if let Some(delim) = delimiter(t) {
            self.flush();
            self.delimited(delim.to_string(), t);
            return;
        }
        if let Some((name, target, inner)) = block_macro(t)
            && self.para.is_empty()
        {
            self.block_macro(name, target, inner);
            return;
        }
        if t == "'''" || t == "<<<" {
            return;
        }
        // A block title before a paragraph: bold, on its own line.
        if let Some(title) = self.title.take() {
            self.push_text(format!("**{title}**"));
        }
        let attrs = self.attrs.take();
        if attrs.as_ref().is_some_and(Attrs::notes) {
            // A one-paragraph note.
            let md = self.line_md(t);
            let slide = self.slide();
            slide.notes.push_str(&md);
            slide.notes.push('\n');
            return;
        }
        if let Some(a) = attrs.as_ref().filter(|a| a.style == "stem" || a.style == "latexmath" || a.style == "asciimath") {
            self.push_text(format!("```{}\n{t}\n```", if a.style == "latexmath" { "latexmath" } else { "asciimath" }));
            return;
        }
        // An indented paragraph is a literal block: shown as written.
        let indented = line.starts_with([' ', '\t']);
        let list = {
            let s = line.trim_start();
            s.starts_with("* ") || s.starts_with("- ") || s.starts_with(". ")
        };
        if indented && !list && self.para.is_empty() {
            let mut body = Vec::new();
            while self.i < self.lines.len() && !self.lines[self.i].trim().is_empty() {
                body.push(self.lines[self.i].to_string());
                self.i += 1;
            }
            let width = body.iter().map(|l| l.len() - l.trim_start().len()).min().unwrap_or(0);
            let text: Vec<String> = body.iter().map(|l| l.get(width..).unwrap_or(l).to_string()).collect();
            self.push(Item::Code { language: "text".into(), text: text.join("\n") });
            return;
        }
        self.para.push(t.to_string());
    }

    fn delimited(&mut self, delim: String, first: &str) {
        let attrs = self.attrs.take().unwrap_or_default();
        let title = self.title.take();
        let style = attrs.style.to_ascii_lowercase();
        let fence_lang = first.strip_prefix("```").map(str::trim).filter(|l| !l.is_empty()).map(str::to_string);
        if attrs.notes() {
            let body = self.block_lines(&delim);
            let md: Vec<String> = body.iter().map(|l| if l.trim().is_empty() { String::new() } else { self.line_md(l) }).collect();
            let slide = self.slide();
            if !slide.notes.is_empty() {
                slide.notes.push('\n');
            }
            slide.notes.push_str(md.join("\n").trim());
            slide.notes.push('\n');
            return;
        }
        if let Some(t) = title {
            self.push_text(format!("**{t}**"));
        }
        if DIAGRAMS.contains(&style.as_str()) {
            let body = self.block_lines(&delim);
            self.push(Item::Diagram { language: style, source: body.join("\n") });
            return;
        }
        if matches!(style.as_str(), "stem" | "latexmath" | "asciimath") {
            let body = self.block_lines(&delim);
            let fence = if style == "latexmath" { "latexmath" } else { "asciimath" };
            self.push_text(format!("```{fence}\n{}\n```", body.join("\n").trim()));
            return;
        }
        let code = matches!(style.as_str(), "source" | "listing" | "runcode")
            || delim == "```"
            || delim.starts_with("----") && style.is_empty()
            || delim.starts_with("....");
        if code {
            let language = fence_lang
                .or_else(|| attrs.positional.get(1).map(|l| l.trim().to_string()))
                .or_else(|| (style == "runcode").then(|| "python".to_string()))
                .or_else(|| self.doc.attrs.get("source-language").cloned())
                .unwrap_or_else(|| "text".to_string());
            let body = self.block_lines(&delim);
            self.code_block(language, body);
            return;
        }
        match delim.as_str() {
            "|===" => {
                let body = self.block_lines(&delim);
                let md = self.table(&attrs, &body);
                self.push_text(md);
            }
            d if d.starts_with("____") => {
                let body = self.block_lines(&delim);
                let md: Vec<String> = body.iter().map(|l| format!("> {}", self.line_md(l))).collect();
                self.push_text(md.join("\n"));
            }
            d if d.starts_with("++++") => {
                self.skip("passthrough (HTML) block");
                self.block_lines(&delim);
            }
            d if d.starts_with("////") => {
                self.block_lines(&delim);
            }
            // Open, example and sidebar blocks: their content is read as if it were outside.
            _ => self.open.push(delim),
        }
    }

    /// A listing: a single `include::` of a source file is that file; else the text.
    fn code_block(&mut self, language: String, body: Vec<String>) {
        let lines: Vec<&str> = body.iter().map(String::as_str).filter(|l| !l.trim().is_empty()).collect();
        if let [only] = lines[..]
            && let Some((name, target, _)) = block_macro(only.trim())
            && name == "include"
        {
            if let Some(symbol) = target.strip_prefix("cvhelp://") {
                self.push(Item::Docs { source: "cvhelp".into(), symbol: symbol.into() });
            } else {
                let language = Some(language).filter(|l| l != "text").or_else(|| language_of(target));
                self.push(Item::CodeFile { path: target.to_string(), language, symbol: None });
            }
            return;
        }
        let text = body.join("\n");
        self.push(Item::Code { language, text });
    }

    fn table(&mut self, attrs: &Attrs, body: &[String]) -> String {
        let cells: Vec<String> = body.iter().flat_map(|l| l.split('|').skip(1).map(|c| c.trim().to_string()).collect::<Vec<_>>()).collect();
        let first_row = body.iter().find(|l| !l.trim().is_empty()).map(|l| l.matches('|').count()).unwrap_or(1);
        let cols = attrs.named.get("cols").map(|c| c.trim_matches(['"', '\'']).split(',').count()).unwrap_or(first_row).max(1);
        let rows: Vec<&[String]> = cells.chunks(cols).collect();
        let mut out = String::new();
        for (k, row) in rows.iter().enumerate() {
            let md: Vec<String> = row.iter().map(|c| to_markdown(c, &self.doc.attrs)).collect();
            out.push_str(&format!("| {} |\n", md.join(" | ")));
            if k == 0 {
                out.push_str(&format!("|{}\n", " --- |".repeat(cols)));
            }
        }
        out
    }

    fn block_macro(&mut self, name: &str, target: &str, inner: &str) {
        let attrs = Attrs::parse(inner);
        let label = |a: &Attrs| a.named.get("title").cloned().or_else(|| a.positional.first().filter(|p| !p.contains('=')).cloned());
        match name {
            "image" => {
                let right = attrs.named.get("float").is_some_and(|f| f == "right")
                    || attrs.named.get("role").is_some_and(|r| r.contains("right"))
                    || self.attrs.as_ref().is_some_and(|a| a.has_role("right") || a.named.get("role").is_some_and(|r| r == "right"));
                self.attrs = None;
                self.push(Item::Picture { path: target.to_string(), right });
            }
            "include" if target.starts_with("cvhelp://") => {
                self.push(Item::Docs { source: "cvhelp".into(), symbol: target.trim_start_matches("cvhelp://").into() });
            }
            "include" if target.ends_with(".adoc") => self.skip(format!("include of {target}")),
            "include" => {
                let language = self.attrs.take().and_then(|a| a.positional.get(1).cloned()).or_else(|| language_of(target));
                self.push(Item::CodeFile { path: target.to_string(), language, symbol: None });
            }
            "pycode" => {
                let symbol = attrs.named.get("fname").cloned();
                self.push(Item::CodeFile { path: target.to_string(), language: Some("python".into()), symbol });
            }
            "pyexe" => {
                let caption = label(&attrs).unwrap_or_else(|| "Run".to_string());
                // `file.py?args` keeps only the file.
                let path = target.split('?').next().unwrap_or(target).to_string();
                self.push(Item::Launch { path, caption });
            }
            "cvhelp" => self.push(Item::Docs { source: "cvhelp".into(), symbol: target.to_string() }),
            "pydoc" => self.push(Item::Docs { source: "pydoc".into(), symbol: target.to_string() }),
            "pyhelp" => {
                let symbol = attrs.named.get("text").cloned().or_else(|| label(&attrs)).unwrap_or_else(|| target.to_string());
                self.push(Item::Docs { source: "pyhelp".into(), symbol });
            }
            "toc" => {}
            other => {
                self.skip(format!("{other}::{target}"));
                self.attrs = None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LESSON: &str = r#":DOCTITLE: Image Filters
:course_title: Vision Lab
include::../../styles/style.adoc[]

== Overview
Filters change a pixel from its *neighbours*:

* spatial
** linear
* spectral

[.notes]
--
Say why filters matter.
--

=== Convolution
image::conv.png[float=right,width=700]
At the core is stem:[f ox g].

[stem]
++++
sum_(i,j) k(i,j)
++++

=== In OpenCV
[source,python]
----
import cv2
img = cv2.imread('a.png')
----

[.font22]
--
include::cvhelp://cv2.filter2D[]
--

pyexe::Demo/blur.py[title="Run Blur", class="button1"]

pycode::Demo/blur.py[fname=main]

[graphviz]
....
digraph { a -> b }
....

video::clip.mp4[]

  $ python blur.py
  done
"#;

    #[test]
    fn a_lesson_becomes_titled_slides_with_text_code_pictures_and_notes() {
        let d = parse(LESSON);
        assert_eq!(d.title, "Image Filters");
        assert_eq!(d.subtitle, "Vision Lab");
        let titles: Vec<(u8, &str)> = d.slides.iter().map(|s| (s.level, s.title.as_str())).collect();
        assert_eq!(titles, [(2, "Overview"), (3, "Convolution"), (3, "In OpenCV")]);
        let overview = &d.slides[0];
        let Some(Item::Text(text)) = overview.items.first() else { panic!("{:?}", overview.items) };
        assert!(text.contains("**neighbours**") && text.contains("- spatial") && text.contains("  - linear"));
        assert!(overview.notes.contains("why filters matter") && !text.contains("why filters matter"));
        let conv = &d.slides[1];
        assert!(matches!(&conv.items[0], Item::Picture { path, right: true } if path == "conv.png"));
        let Some(Item::Text(text)) = conv.items.get(1) else { panic!("{:?}", conv.items) };
        assert!(text.contains("stem:[f ox g]") && text.contains("```asciimath\nsum_(i,j) k(i,j)\n```"));
        let code = &d.slides[2].items;
        assert!(matches!(&code[0], Item::Code { language, text } if language == "python" && text.contains("imread")));
        assert!(matches!(&code[1], Item::Docs { symbol, .. } if symbol == "cv2.filter2D"));
        assert!(matches!(&code[2], Item::Launch { path, caption } if path == "Demo/blur.py" && caption == "Run Blur"));
        assert!(matches!(&code[3], Item::CodeFile { symbol: Some(f), .. } if f == "main"));
        assert!(matches!(&code[4], Item::Diagram { language, source } if language == "graphviz" && source.contains("a -> b")));
        assert!(matches!(&code[5], Item::Code { text, .. } if text == "$ python blur.py\ndone"));
        let skipped: Vec<&str> = d.skipped.iter().map(|s| s.what.as_str()).collect();
        assert!(skipped.iter().any(|s| s.contains("style.adoc")) && skipped.iter().any(|s| s.starts_with("video")), "{skipped:?}");
    }

    #[test]
    fn a_table_becomes_a_markdown_table_with_its_first_row_as_header() {
        let d = parse("== T\n[cols=\"1,1\"]\n|===\n|a |b\n|c |d\n|===\n");
        let Some(Item::Text(t)) = d.slides[0].items.first() else { panic!() };
        assert!(t.starts_with("| a | b |\n| --- | --- |\n| c | d |"), "{t}");
    }
}
