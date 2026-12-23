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

use crate::css::Len;
use crate::inline::to_markdown;

/// Diagram block styles taken as `edu.diagram` languages.
const DIAGRAMS: [&str; 12] =
    ["graphviz", "plantuml", "mermaid", "ditaa", "blockdiag", "seqdiag", "d2", "nomnoml", "pikchr", "svgbob", "wavedrom", "erd"];

/// Something a slide holds, in reading order.
#[derive(Clone, Debug, PartialEq)]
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
    /// A picture; `float` when the lesson floats it beside the text; its size as the lesson
    /// gives it (`width=600`, `width=20%`).
    Picture {
        path: String,
        float: Option<Side>,
        width: Option<Len>,
        height: Option<Len>,
        /// Its block title (`.Pipeline` above it): the caption a book gives it.
        caption: Option<String>,
    },
    /// A program the slide starts (`pyexe::file.py?a&b`: `a` and `b` are its arguments).
    Launch {
        path: String,
        caption: String,
        args: Vec<String>,
    },
    Diagram {
        language: String,
        source: String,
    },
    /// A block arrow (`arrow::[width=150,height=100,rotate=90,color=green]`): drawn, as the
    /// course's macro does, as a square arrow the size of the smaller side, turned `rotate`
    /// degrees clockwise; black when the colour is missing or not a CSS colour.
    Arrow {
        width: f64,
        height: f64,
        rotate: f64,
        color: Option<String>,
    },
    /// Documentation to import later (`cvhelp`, `pyhelp`, `pydoc`): nothing runs while importing.
    Docs {
        source: String,
        symbol: String,
    },
}

/// The side a picture floats to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

/// Items styled together by the roles of their block (`[.sN2.bBlack]`): one paragraph, listing
/// or picture, or everything in an open block (`--`) given roles. Items without roles are boxes
/// with no roles.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Boxed {
    pub roles: Vec<String>,
    pub items: Vec<Item>,
    /// The roles of each item's own block inside the box (`[.tRed]` on a paragraph), item by item.
    pub inner: Vec<Vec<String>>,
}

impl Boxed {
    fn one(item: Item, roles: Vec<String>) -> Boxed {
        Boxed { roles, items: vec![item], inner: vec![Vec::new()] }
    }
}

/// One slide: its title, what it holds and its speaker notes (Markdown).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Slide {
    /// 1 for the title slide, 2 for `==`, 3 for `===`.
    pub level: u8,
    pub title: String,
    /// The title is not shown (`[%notitle]`); it still names the slide.
    pub hide_title: bool,
    /// A picture behind this slide's content (`image::a.jpg[background]`).
    pub background: Option<String>,
    pub boxes: Vec<Boxed>,
    pub notes: String,
    /// The line of its title, from 1.
    pub line: usize,
}

impl Slide {
    /// Every item, box by box.
    pub fn items(&self) -> impl Iterator<Item = &Item> {
        self.boxes.iter().flat_map(|b| b.items.iter())
    }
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
    /// The author's name from the header's author line (without the address).
    pub author: String,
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
    /// `%option`s (`%notitle`).
    options: Vec<String>,
    named: BTreeMap<String, String>,
}

impl Attrs {
    fn parse(inner: &str) -> Attrs {
        let mut a = Attrs::default();
        for (k, part) in split_attrs(inner).into_iter().enumerate() {
            let part = part.trim();
            if let Some((key, value)) = part.split_once('=') {
                a.named.insert(key.trim().to_string(), unquote(value).to_string());
                continue;
            }
            if k == 0 {
                // `style.role1.role2#id%option`.
                let mut options = part.split('%');
                let head = options.next().unwrap_or_default().split('#').next().unwrap_or_default();
                a.options.extend(options.map(|o| o.split(['#', '.']).next().unwrap_or_default().to_string()));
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

    /// `self` followed by a second attribute line: roles add up, the later style and named
    /// values win.
    fn merge(mut self, next: Attrs) -> Attrs {
        self.roles.extend(next.roles);
        self.options.extend(next.options);
        self.named.extend(next.named);
        if !next.style.is_empty() {
            self.style = next.style;
            self.positional = next.positional;
        }
        self
    }

    /// The roles that style a box (not `notes`, which moves text to the notes).
    fn box_roles(&self) -> Vec<String> {
        self.roles.iter().filter(|r| *r != "notes" && *r != "speaker").cloned().collect()
    }

    fn has_role(&self, role: &str) -> bool {
        self.roles.iter().any(|r| r.eq_ignore_ascii_case(role))
    }

    fn notes(&self) -> bool {
        // `[.notes]`, `[NOTE.speaker]`, and `[.speaker]`, which lessons use the same way.
        self.has_role("notes") || self.has_role("speaker")
    }
}

/// `a, b="x, y", c='z'` split at the commas outside quotes (a quote opens only at a value's start,
/// so `title=Don't` keeps its apostrophe).
fn split_attrs(s: &str) -> Vec<String> {
    let (mut out, mut cur, mut quote) = (Vec::new(), String::new(), None::<char>);
    for c in s.chars() {
        match (c, quote) {
            (_, Some(q)) if c == q => {
                quote = None;
                cur.push(c);
            }
            ('"' | '\'', None) if cur.trim().is_empty() || cur.trim_end().ends_with('=') => {
                quote = Some(c);
                cur.push(c);
            }
            (',', None) => out.push(std::mem::take(&mut cur)),
            _ => cur.push(c),
        }
    }
    if !cur.trim().is_empty() || !out.is_empty() {
        out.push(cur);
    }
    out
}

/// `value` without the quotes around it.
fn unquote(value: &str) -> &str {
    let v = value.trim();
    ['"', '\''].iter().find_map(|q| v.strip_prefix(*q).and_then(|r| r.strip_suffix(*q))).unwrap_or(v)
}

/// `[…]` holding block attributes (`[source,python]`, `[.sN2]`, `[%step]`), not text in brackets.
fn is_attr_line(t: &str) -> bool {
    let inner = &t[1..t.len() - 1];
    let first = inner.chars().next();
    let starts = first.is_some_and(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '#' | '%' | '"' | '\''));
    // Words in brackets are text; attributes are one word, or a list.
    starts && (!inner.contains(' ') || inner.contains(',') || inner.contains('='))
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
    /// Open blocks read through (`--`, `====`, `****` without a style): their closing lines, and
    /// whether each made a box of its content (it had roles).
    open: Vec<(String, bool)>,
    /// The box of the innermost open block with roles: items go into it.
    group: Option<usize>,
    /// Paragraph or list lines waiting for a blank line, and the paragraph's roles.
    para: Vec<String>,
    para_roles: Vec<String>,
    /// Header lines still expected after the document title (author, revision).
    header: u8,
}

/// Read a whole lesson.
pub fn parse(text: &str) -> Doc {
    let mut p = Parser {
        lines: text.lines().collect(),
        i: 0,
        doc: Doc::default(),
        attrs: None,
        title: None,
        open: Vec::new(),
        group: None,
        para: Vec::new(),
        para_roles: Vec::new(),
        header: 0,
    };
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

    /// An item, with the roles of its own block: into the open box with roles if there is one,
    /// else in a box of its own.
    fn push(&mut self, item: Item, roles: Vec<String>) {
        self.flush();
        self.place(item, roles);
    }

    fn place(&mut self, item: Item, roles: Vec<String>) {
        let group = self.group;
        let slide = self.slide();
        if let Some(b) = group.and_then(|g| slide.boxes.get_mut(g)) {
            // Text joins the box's text before it when neither has roles of its own.
            let plain = roles.is_empty() && b.inner.last().is_some_and(Vec::is_empty);
            if let (Item::Text(md), Some(Item::Text(t)), true) = (&item, b.items.last_mut(), plain) {
                t.push_str("\n\n");
                t.push_str(md);
            } else {
                b.items.push(item);
                b.inner.push(roles);
            }
            return;
        }
        // Text without roles joins the text before it when that has no roles either.
        if let (Item::Text(md), true, Some(b)) = (&item, roles.is_empty(), slide.boxes.last_mut())
            && b.roles.is_empty()
            && let [Item::Text(t)] = &mut b.items[..]
        {
            t.push_str("\n\n");
            t.push_str(md);
            return;
        }
        slide.boxes.push(Boxed::one(item, roles));
    }

    /// Markdown text (see [`Self::place`]).
    fn push_text(&mut self, md: String, roles: Vec<String>) {
        if !md.trim().is_empty() {
            self.place(Item::Text(md), roles);
        }
    }

    /// The paragraph or list read so far, as Markdown.
    fn flush(&mut self) {
        if self.para.is_empty() {
            return;
        }
        let lines = std::mem::take(&mut self.para);
        let roles = std::mem::take(&mut self.para_roles);
        let md: Vec<String> = lines.iter().map(|l| self.line_md(l)).collect();
        self.push_text(md.join("\n"), roles);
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
            self.header = 0;
            return;
        }
        // Comments and conditional lines.
        if t.starts_with("//") && !t.starts_with("////") {
            return;
        }
        if t.starts_with("ifeval::") || t.starts_with("ifdef::") || t.starts_with("ifndef::") || t.starts_with("endif::") {
            return;
        }
        if self.open.last().is_some_and(|(d, _)| d == t) {
            self.flush();
            if let Some((_, true)) = self.open.pop() {
                self.group = None;
            }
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
        // The header's author and revision lines, right under the document title.
        if self.header > 0 && !t.starts_with('[') && !t.starts_with("include::") {
            if self.header == 2 {
                self.doc.author = t.split('<').next().unwrap_or_default().split(';').next().unwrap_or_default().trim().to_string();
            }
            self.header -= 1;
            return;
        }
        // Titles.
        let level = t.chars().take_while(|c| *c == '=').count();
        if (1..=5).contains(&level) && t[level..].starts_with(' ') && self.para.is_empty() {
            self.flush();
            let title = to_markdown(t[level..].trim(), &self.doc.attrs);
            let hide_title = self.attrs.take().is_some_and(|a| a.options.iter().any(|o| o == "notitle"));
            if level <= 3 && !self.open.is_empty() {
                // A section title can't be inside a block: one left open (a missing closing
                // line) ends here.
                self.skip(format!("{} block(s) not closed before this title", self.open.len()));
                self.open.clear();
                self.group = None;
            }
            match level {
                1 => {
                    self.doc.title = title;
                    self.header = 2;
                }
                2 | 3 => self.doc.slides.push(Slide { level: level as u8, title, hide_title, line: self.i + 1, ..Slide::default() }),
                _ => self.push_text(format!("### {title}"), Vec::new()),
            }
            return;
        }
        // Block attribute line and block title.
        // A block attribute line ends a paragraph, as a delimiter does (Asciidoctor's
        // `block_terminates_paragraph`).
        if t.starts_with('[') && t.ends_with(']') && !t.starts_with("[[") && is_attr_line(t) {
            self.flush();
            let next = Attrs::parse(&t[1..t.len() - 1]);
            self.attrs = Some(match self.attrs.take() {
                Some(before) => before.merge(next),
                None => next,
            });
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
            self.push_text(format!("**{title}**"), Vec::new());
        }
        let attrs = self.attrs.take();
        if self.para.is_empty() {
            self.para_roles = attrs.as_ref().map(Attrs::box_roles).unwrap_or_default();
        }
        if attrs.as_ref().is_some_and(Attrs::notes) {
            // A one-paragraph note.
            let md = self.line_md(t);
            let slide = self.slide();
            slide.notes.push_str(&md);
            slide.notes.push('\n');
            return;
        }
        if let Some(a) = attrs.as_ref().filter(|a| a.style == "stem" || a.style == "latexmath" || a.style == "asciimath") {
            let fence = self.math_fence(a);
            self.push_text(format!("```{fence}\n{t}\n```"), a.box_roles());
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
            // To a blank line or a delimiter (an open block's closing line).
            while self.i < self.lines.len() && !self.lines[self.i].trim().is_empty() && delimiter(self.lines[self.i]).is_none() {
                body.push(self.lines[self.i].to_string());
                self.i += 1;
            }
            let width = body.iter().map(|l| l.len() - l.trim_start().len()).min().unwrap_or(0);
            let text: Vec<String> = body.iter().map(|l| l.get(width..).unwrap_or(l).to_string()).collect();
            let roles = std::mem::take(&mut self.para_roles);
            self.push(Item::Code { language: "text".into(), text: text.join("\n") }, roles);
            return;
        }
        self.para.push(t.to_string());
    }

    /// The fence of a math block: `latexmath` for `[latexmath]`, for `[stem, latexmath]` (or
    /// `latex`) and for `[stem]` in a document whose `:stem:` is `latexmath`; else `asciimath`
    /// (AsciiDoc's default for `stem`).
    fn math_fence(&self, a: &Attrs) -> &'static str {
        let latex = |v: &str| v.trim().to_ascii_lowercase().starts_with("latex");
        let stem = a.style.eq_ignore_ascii_case("stem");
        if latex(&a.style) || (stem && (a.positional.iter().skip(1).any(|p| latex(p)) || self.doc.attrs.get("stem").is_some_and(|v| latex(v)))) {
            "latexmath"
        } else {
            "asciimath"
        }
    }

    fn delimited(&mut self, delim: String, first: &str) {
        let attrs = self.attrs.take().unwrap_or_default();
        let title = self.title.take();
        let style = attrs.style.to_ascii_lowercase();
        let roles = attrs.box_roles();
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
            self.push_text(format!("**{t}**"), Vec::new());
        }
        if DIAGRAMS.contains(&style.as_str()) {
            let body = self.block_lines(&delim);
            self.push(Item::Diagram { language: style, source: body.join("\n") }, roles);
            return;
        }
        if matches!(style.as_str(), "stem" | "latexmath" | "asciimath") {
            let body = self.block_lines(&delim);
            let fence = self.math_fence(&attrs);
            self.push_text(format!("```{fence}\n{}\n```", body.join("\n").trim()), roles);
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
            self.code_block(language, body, roles);
            return;
        }
        match delim.as_str() {
            "|===" => {
                let body = self.block_lines(&delim);
                let md = self.table(&attrs, &body);
                self.push_text(md, roles);
            }
            d if d.starts_with("____") => {
                let body = self.block_lines(&delim);
                let md: Vec<String> = body.iter().map(|l| format!("> {}", self.line_md(l))).collect();
                self.push_text(md.join("\n"), roles);
            }
            d if d.starts_with("++++") => {
                self.skip("passthrough (HTML) block");
                self.block_lines(&delim);
            }
            d if d.starts_with("////") => {
                self.block_lines(&delim);
            }
            // Open, example and sidebar blocks: their content is read as if it were outside; with
            // roles (and not inside another box) it makes one box.
            _ => {
                let boxed = !roles.is_empty() && self.group.is_none();
                if boxed {
                    let slide = self.slide();
                    slide.boxes.push(Boxed { roles, ..Boxed::default() });
                    self.group = Some(slide.boxes.len() - 1);
                }
                self.open.push((delim, boxed));
            }
        }
    }

    /// A listing: a single `include::` of a source file is that file; else the text.
    fn code_block(&mut self, language: String, body: Vec<String>, roles: Vec<String>) {
        let lines: Vec<&str> = body.iter().map(String::as_str).filter(|l| !l.trim().is_empty()).collect();
        if let [only] = lines[..]
            && let Some((name, target, _)) = block_macro(only.trim())
            && name == "include"
        {
            if let Some(symbol) = target.strip_prefix("cvhelp://") {
                self.push(Item::Docs { source: "cvhelp".into(), symbol: symbol.into() }, roles);
            } else {
                let language = Some(language).filter(|l| l != "text").or_else(|| language_of(target));
                self.push(Item::CodeFile { path: target.to_string(), language, symbol: None }, roles);
            }
            return;
        }
        let text = body.join("\n");
        self.push(Item::Code { language, text }, roles);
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
        // The attribute line above the macro (`[.sN2]`) and the macro's own `role=`.
        let line = self.attrs.take().unwrap_or_default();
        let mut roles = line.box_roles();
        roles.extend(
            attrs
                .named
                .get("role")
                .map(|r| r.split([' ', ',']).filter(|r| !r.is_empty()).map(str::to_string).collect::<Vec<_>>())
                .unwrap_or_default(),
        );
        match name {
            "image" if attrs.style == "background" => {
                // reveal.js draws it behind the slide.
                self.flush();
                self.slide().background = Some(target.to_string());
            }
            "image" => {
                let side = |name: &str| attrs.named.get("float").is_some_and(|f| f == name) || roles.iter().any(|r| r == name);
                let float = if side("right") {
                    Some(Side::Right)
                } else if side("left") {
                    Some(Side::Left)
                } else {
                    None
                };
                // `image::a.png[alt, 600, 400]` or `width=`/`height=`.
                let size = |key: &str, at: usize| {
                    attrs.named.get(key).or_else(|| attrs.positional.get(at).filter(|p| !p.contains('='))).and_then(|v| Len::parse(v))
                };
                let (width, height) = (size("width", 1), size("height", 2));
                if attrs.named.get("align").is_some_and(|a| a == "center") {
                    roles.push("text-center".into());
                }
                let caption = self.title.take();
                self.push(Item::Picture { path: target.to_string(), float, width, height, caption }, roles);
            }
            "include" if target.starts_with("cvhelp://") => {
                self.push(Item::Docs { source: "cvhelp".into(), symbol: target.trim_start_matches("cvhelp://").into() }, roles);
            }
            "include" if target.ends_with(".adoc") => self.skip(format!("include of {target}")),
            "include" => {
                let language = line.positional.get(1).cloned().or_else(|| language_of(target));
                self.push(Item::CodeFile { path: target.to_string(), language, symbol: None }, roles);
            }
            "pycode" => {
                let symbol = attrs.named.get("fname").cloned();
                self.push(Item::CodeFile { path: target.to_string(), language: Some("python".into()), symbol }, roles);
            }
            "pyexe" => {
                let caption = label(&attrs).unwrap_or_else(|| "Run".to_string());
                // `file.py?a&b=1`: the course's demo server starts the file with the names `a b`.
                let (path, query) = target.split_once('?').unwrap_or((target, ""));
                let args = query.split('&').map(|a| a.split('=').next().unwrap_or(a)).filter(|a| !a.is_empty()).map(str::to_string).collect();
                self.push(Item::Launch { path: path.to_string(), caption, args }, roles);
            }
            "cvhelp" => self.push(Item::Docs { source: "cvhelp".into(), symbol: target.to_string() }, roles),
            "pydoc" => self.push(Item::Docs { source: "pydoc".into(), symbol: target.to_string() }, roles),
            "pyhelp" => {
                let symbol = attrs.named.get("text").cloned().or_else(|| label(&attrs)).unwrap_or_else(|| target.to_string());
                self.push(Item::Docs { source: "pyhelp".into(), symbol }, roles);
            }
            "arrow" => {
                let n = |key: &str, or: f64| attrs.named.get(key).and_then(|v| v.trim().parse::<f64>().ok()).filter(|v| v.is_finite()).unwrap_or(or);
                let (width, height) = (n("width", 100.0).max(1.0), n("height", 100.0).max(1.0));
                let color = attrs.named.get("color").map(|c| c.trim().to_string());
                self.push(Item::Arrow { width, height, rotate: n("rotate", 0.0), color }, roles);
            }
            "toc" => {}
            other => self.skip(format!("{other}::{target}")),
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

[stem, latexmath]
++++
\frac{a}{b}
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

pyexe::Demo/blur.py?small&fast=1[title='Run Blur', class="button1"]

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
        let Some(Item::Text(text)) = overview.items().next() else { panic!("{:?}", overview.boxes) };
        assert!(text.contains("**neighbours**") && text.contains("- spatial") && text.contains("  - linear"));
        assert!(overview.notes.contains("why filters matter") && !text.contains("why filters matter"));
        let conv: Vec<&Item> = d.slides[1].items().collect();
        assert!(matches!(conv[0], Item::Picture { path, float: Some(Side::Right), width: Some(_), .. } if path == "conv.png"));
        let Some(Item::Text(text)) = conv.get(1) else { panic!("{conv:?}") };
        assert!(text.contains("stem:[f ox g]") && text.contains("```asciimath\nsum_(i,j) k(i,j)\n```"));
        assert!(text.contains("```latexmath\n\\frac{a}{b}\n```"), "a second positional names the notation: {text}");
        let code: Vec<&Item> = d.slides[2].items().collect();
        assert!(matches!(code[0], Item::Code { language, text } if language == "python" && text.contains("imread")));
        assert!(matches!(code[1], Item::Docs { symbol, .. } if symbol == "cv2.filter2D"));
        assert!(
            matches!(code[2], Item::Launch { path, caption, args } if path == "Demo/blur.py" && caption == "Run Blur" && args == &["small", "fast"])
        );
        assert!(matches!(code[3], Item::CodeFile { symbol: Some(f), .. } if f == "main"));
        assert!(matches!(code[4], Item::Diagram { language, source } if language == "graphviz" && source.contains("a -> b")));
        assert!(matches!(code[5], Item::Code { text, .. } if text == "$ python blur.py\ndone"));
        let skipped: Vec<&str> = d.skipped.iter().map(|s| s.what.as_str()).collect();
        assert!(skipped.iter().any(|s| s.contains("style.adoc")) && skipped.iter().any(|s| s.starts_with("video")), "{skipped:?}");
    }

    #[test]
    fn roles_make_boxes_and_an_open_block_with_roles_holds_its_items_in_one_box() {
        let text = "= T\nAnn Author <ann@example.org>\nv1.0\n\n== S\nIntro text.\n\n[.sN2.bBlack]\nOne\n\n[.sN2]\n[source,python]\n----\nx = 1\n----\n\n\
                    [.sN3.bgCyan]\n--\nKernel\n\nstem:[a]\n\nimage::k.png[width=300]\n--\n\nAfter.\n";
        let d = parse(text);
        assert_eq!(d.author, "Ann Author");
        let s = &d.slides[0];
        let shape: Vec<(Vec<&str>, usize)> = s.boxes.iter().map(|b| (b.roles.iter().map(String::as_str).collect(), b.items.len())).collect();
        assert_eq!(shape, [(vec![], 1), (vec!["sN2", "bBlack"], 1), (vec!["sN2"], 1), (vec!["sN3", "bgCyan"], 2), (vec![], 1)]);
        assert!(matches!(&s.boxes[2].items[0], Item::Code { language, .. } if language == "python"), "stacked attribute lines merge");
        assert!(matches!(&s.boxes[3].items[0], Item::Text(t) if t.contains("Kernel") && t.contains("stem:[a]")));
    }

    #[test]
    fn a_literal_paragraph_in_an_open_block_ends_at_the_closing_line() {
        let d = parse("== A\n[.sN2]\n--\n  pip install x\n  pip install y\n--\n[.sN2]\n--\nText\n--\n");
        let s = &d.slides[0];
        assert_eq!(s.boxes.len(), 2, "{:?}", s.boxes);
        assert!(matches!(&s.boxes[0].items[..], [Item::Code { text, .. }] if text == "pip install x\npip install y"));
        assert!(d.skipped.is_empty(), "{:?}", d.skipped);
    }

    #[test]
    fn a_table_becomes_a_markdown_table_with_its_first_row_as_header() {
        let d = parse("== T\n[cols=\"1,1\"]\n|===\n|a |b\n|c |d\n|===\n");
        let Some(Item::Text(t)) = d.slides[0].items().next() else { panic!() };
        assert!(t.starts_with("| a | b |\n| --- | --- |\n| c | d |"), "{t}");
    }
}
