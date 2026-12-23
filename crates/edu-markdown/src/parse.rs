//! # parse — Markdown text to a small tree of blocks and styled runs
//!
//! ## What it does
//! [`parse`] reads CommonMark with GitHub tables, strikethrough and task lists into [`Block`]s,
//! the only shapes [`crate::layout`] draws. Formulas (`$…$`, `$$…$$`) are kept as runs marked
//! [`Inline::math`] holding their source, and counted; [`crate::layout`] typesets them with
//! `edu-math` (D-074). A formula may name its notation (D-043): `asciimath:[…]`, `latexmath:[…]`,
//! `typstmath:[…]` or `stem:[…]` in the text, and fenced ` ```asciimath `, ` ```latexmath `,
//! ` ```typstmath `, ` ```math ` (LaTeX, as on GitHub) or ` ```stem ` blocks for display formulas.
//!
//! ## Libraries used and why
//! `pulldown-cmark` (MIT): a CommonMark parser that yields a flat stream of start/end events.
//!
//! ## Rust concepts used here
//! - `Peekable` lets a loop look at the next event without taking it, so each function consumes
//!   exactly the events of its own construct and leaves the rest to its caller.
//! - Nesting deeper than [`MAX_DEPTH`] is flattened to text instead of recursing further, so a
//!   hostile file of ten thousand `>` cannot exhaust the stack.

use std::borrow::Cow;
use std::iter::Peekable;

use edu_math::Notation;

use pulldown_cmark::{Alignment, CodeBlockKind, Event, Options, Parser, Tag, TagEnd};

use crate::markup::{self, Html, Paint};

/// Deepest nesting of quotes and lists laid out as such.
pub const MAX_DEPTH: usize = 16;

/// How a run of text is set.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Inline {
    pub bold: bool,
    pub italic: bool,
    pub strike: bool,
    pub code: bool,
    pub link: bool,
    /// A formula: the run's text is its source (Typst math, or LaTeX when Typst fails).
    pub math: bool,
    /// A display formula (`$$…$$`): on its own line, centred.
    pub display: bool,
    /// The formula's notation when the text names it; `None` uses the element's default.
    pub notation: Option<Notation>,
    /// `stem:[…]`: the notation is the element's default for `stem`.
    pub stem: bool,
    /// One of the element's highlighted words ([`mark`]), or `<mark>` text.
    pub mark: bool,
    /// `<u>` text.
    pub underline: bool,
    /// The colour of a `<span style="color: …">`.
    pub color: Option<Paint>,
    /// The family of a `<span style="font-family: …">`, as an index into [`Doc::fonts`] (so the
    /// style stays `Copy`).
    pub font: Option<u16>,
    /// A link's target, as an index into [`Doc::links`] (exports write it; slides draw only the text).
    pub href: Option<u16>,
}

/// Text in one style. A run whose text is `"\n"` is a hard line break.
#[derive(Clone, Debug, PartialEq)]
pub struct Run {
    pub text: String,
    pub style: Inline,
}

/// Column alignment in a table.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
}

/// A list item; `task` is its check box (`- [x]`), if it has one.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub task: Option<bool>,
    pub blocks: Vec<Block>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Block {
    Para(Vec<Run>),
    Heading(u8, Vec<Run>),
    Code {
        language: String,
        text: String,
    },
    Quote(Vec<Block>),
    /// `start` is the first number of an ordered list.
    List {
        start: Option<u64>,
        items: Vec<Item>,
    },
    Rule,
    /// The first row is the header.
    Table {
        align: Vec<Align>,
        rows: Vec<Vec<Vec<Run>>>,
    },
}

/// The blocks of a Markdown text and how many formulas it shows as source.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Doc {
    pub blocks: Vec<Block>,
    pub formulas: usize,
    /// The font families named by spans, indexed by [`Inline::font`].
    pub fonts: Vec<String>,
    /// Link targets, indexed by [`Inline::href`].
    pub links: Vec<String>,
}

/// Parse `text`.
pub fn parse(text: &str) -> Doc {
    let options = Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS | Options::ENABLE_MATH;
    let text = markers(text);
    let mut p = Reader { events: Parser::new_ext(&text, options).peekable(), formulas: 0, fonts: Vec::new(), links: Vec::new() };
    let blocks = p.blocks(0);
    Doc { blocks, formulas: p.formulas, fonts: p.fonts, links: p.links }
}

/// The in-text formula markers and the character that carries each one's notation through the
/// Markdown parser, first in the formula's `$…$` (a private-use character no text contains).
const MARKERS: &[(&str, char)] = &[("asciimath", '\u{E000}'), ("latexmath", '\u{E001}'), ("typstmath", '\u{E002}'), ("stem", '\u{E003}')];

/// What a marker character says: (notation, stem).
fn marked(c: char) -> Option<(Option<Notation>, bool)> {
    Some(match c {
        '\u{E000}' => (Some(Notation::AsciiMath), false),
        '\u{E001}' => (Some(Notation::Latex), false),
        '\u{E002}' => (Some(Notation::Typst), false),
        '\u{E003}' => (None, true),
        _ => return None,
    })
}

/// The notation of a fenced block's language, when it is a formula: (notation, stem).
fn fenced(language: &str) -> Option<(Option<Notation>, bool)> {
    Some(match language {
        "asciimath" => (Some(Notation::AsciiMath), false),
        "latexmath" | "math" => (Some(Notation::Latex), false),
        "typstmath" => (Some(Notation::Typst), false),
        "stem" => (None, true),
        _ => return None,
    })
}

/// `text` with every `name:[…]` marker outside code turned into `$<marker char>…$`, so the
/// Markdown parser keeps its source as a formula (`*` and `_` in it are not emphasis).
fn markers(text: &str) -> Cow<'_, str> {
    if !text.contains(":[") {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len());
    let mut fence: Option<String> = None;
    for line in text.split_inclusive('\n') {
        let trimmed = line.trim_start();
        let tick = trimmed.chars().take_while(|&c| c == '`' || c == '~').collect::<String>();
        match &fence {
            Some(open)
                if trimmed.trim_end() == open.as_str()
                    || (tick.len() >= open.len() && tick.starts_with(&open[..1]) && trimmed.trim_end() == tick) =>
            {
                fence = None;
                out.push_str(line);
            }
            Some(_) => out.push_str(line),
            None if tick.len() >= 3 && !tick.contains('`') == tick.starts_with('~') => {
                fence = Some(tick);
                out.push_str(line);
            }
            None => out.push_str(&markers_in_line(line)),
        }
    }
    Cow::Owned(out)
}

fn markers_in_line(line: &str) -> String {
    let s: Vec<char> = line.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < s.len() {
        // A code span is copied as it is.
        if s[i] == '`' {
            let n = s[i..].iter().take_while(|&&c| c == '`').count();
            let close = (i + n..s.len()).find(|&k| s[k..].iter().take_while(|&&c| c == '`').count() == n && (k == 0 || s[k - 1] != '`'));
            let end = close.map_or(i + n, |k| k + n);
            out.extend(&s[i..end]);
            i = end;
            continue;
        }
        let word_start = i == 0 || !s[i - 1].is_alphanumeric();
        let hit = MARKERS.iter().find(|(name, _)| word_start && name.chars().chain(":[".chars()).enumerate().all(|(k, c)| s.get(i + k) == Some(&c)));
        if let Some(&(name, mark)) = hit {
            let open = i + name.len() + 1;
            let mut depth = 0usize;
            let close = (open..s.len()).find(|&k| {
                // `\]` is AsciiDoc's escaped bracket: part of the formula (D-097).
                match s[k] {
                    _ if k > open && s[k - 1] == '\\' => {}
                    '[' => depth += 1,
                    ']' => depth -= 1,
                    _ => {}
                }
                depth == 0
            });
            // Unbalanced, as AsciiDoc writes `stem:[ [[1, t_x\], [0, t_y\] \] ]`: the first `]`
            // that is not escaped closes it, as in Asciidoctor.
            let close = close.or_else(|| (open + 1..s.len()).find(|&k| s[k] == ']' && s[k - 1] != '\\'));
            if let Some(close) = close {
                let source: String = s[open + 1..close].iter().collect();
                let source = source.trim();
                if !source.is_empty() && !source.contains('$') {
                    out.push('$');
                    out.push(mark);
                    out.push_str(source);
                    out.push('$');
                    i = close + 1;
                    continue;
                }
            }
        }
        out.push(s[i]);
        i += 1;
    }
    out
}

/// Mark every whole-word occurrence of `words` in the text runs of `doc` (not in fenced code,
/// which keeps its syntax colours). A word is case-sensitive; its neighbours must not be letters,
/// digits or `_`, so `ksize` does not mark `ksizes`.
pub fn mark(doc: &mut Doc, words: &[String]) {
    let words: Vec<&str> = words.iter().map(|w| w.trim()).filter(|w| !w.is_empty()).collect();
    if !words.is_empty() {
        mark_blocks(&mut doc.blocks, &words);
    }
}

fn mark_blocks(blocks: &mut [Block], words: &[&str]) {
    for b in blocks {
        match b {
            Block::Para(runs) | Block::Heading(_, runs) => *runs = mark_runs(runs, words),
            Block::Quote(inner) => mark_blocks(inner, words),
            Block::List { items, .. } => items.iter_mut().for_each(|i| mark_blocks(&mut i.blocks, words)),
            Block::Table { rows, .. } => rows.iter_mut().flatten().for_each(|cell| *cell = mark_runs(cell, words)),
            Block::Code { .. } | Block::Rule => {}
        }
    }
}

fn mark_runs(runs: &[Run], words: &[&str]) -> Vec<Run> {
    let part = |c: char| c.is_alphanumeric() || c == '_';
    let mut out = Vec::new();
    for run in runs {
        let text = run.text.as_str();
        let mut start = 0;
        let mut i = 0;
        while i < text.len() {
            let hit = words.iter().find(|w| {
                text[i..].starts_with(**w)
                    && !text[..i].chars().next_back().is_some_and(part)
                    && !text[i + w.len()..].chars().next().is_some_and(part)
            });
            match hit {
                Some(w) => {
                    if start < i {
                        out.push(Run { text: text[start..i].to_string(), style: run.style });
                    }
                    out.push(Run { text: (*w).to_string(), style: Inline { mark: true, ..run.style } });
                    i += w.len();
                    start = i;
                }
                // Next character boundary (the text is UTF-8).
                None => i += text[i..].chars().next().map_or(1, char::len_utf8),
            }
        }
        if start < text.len() || text.is_empty() {
            out.push(Run { text: text[start..].to_string(), style: run.style });
        }
    }
    out
}

struct Reader<'a, I: Iterator<Item = Event<'a>>> {
    events: Peekable<I>,
    formulas: usize,
    fonts: Vec<String>,
    links: Vec<String>,
}

/// Whether `e` belongs inside a paragraph.
fn is_inline(e: &Event) -> bool {
    match e {
        Event::Start(t) => {
            matches!(t, Tag::Emphasis | Tag::Strong | Tag::Strikethrough | Tag::Link { .. } | Tag::Image { .. } | Tag::Superscript | Tag::Subscript)
        }
        Event::End(t) => matches!(
            t,
            TagEnd::Emphasis | TagEnd::Strong | TagEnd::Strikethrough | TagEnd::Link | TagEnd::Image | TagEnd::Superscript | TagEnd::Subscript
        ),
        Event::Text(_)
        | Event::Code(_)
        | Event::InlineMath(_)
        | Event::DisplayMath(_)
        | Event::InlineHtml(_)
        | Event::FootnoteReference(_)
        | Event::SoftBreak
        | Event::HardBreak
        | Event::TaskListMarker(_) => true,
        _ => false,
    }
}

impl<'a, I: Iterator<Item = Event<'a>>> Reader<'a, I> {
    /// Blocks until the end of the enclosing container (its end event is left for the caller).
    fn blocks(&mut self, depth: usize) -> Vec<Block> {
        let mut out = Vec::new();
        while let Some(e) = self.events.peek() {
            if matches!(e, Event::End(_)) {
                break;
            }
            if is_inline(e) {
                // A tight list item holds its text without a paragraph.
                let runs = self.inlines();
                if !runs.is_empty() {
                    out.push(Block::Para(runs));
                }
                continue;
            }
            let Some(e) = self.events.next() else { break };
            match e {
                Event::Rule => out.push(Block::Rule),
                Event::Html(h) => {
                    out.push(Block::Para(vec![Run { text: h.trim_end().to_string(), style: Inline { code: true, ..Default::default() } }]))
                }
                Event::Start(tag) => {
                    if let Some(b) = self.block(tag, depth) {
                        out.push(b);
                    }
                }
                _ => {}
            }
        }
        out
    }

    /// Take the end event of the construct just read.
    fn end(&mut self) {
        if matches!(self.events.peek(), Some(Event::End(_))) {
            self.events.next();
        }
    }

    /// The block that `tag` starts (its start already taken), through its end event.
    fn block(&mut self, tag: Tag<'a>, depth: usize) -> Option<Block> {
        let nested = matches!(tag, Tag::BlockQuote(_) | Tag::List(_) | Tag::Item | Tag::FootnoteDefinition(_));
        if nested && depth >= MAX_DEPTH {
            return Some(Block::Para(vec![Run { text: self.flatten(), style: Inline::default() }]));
        }
        let block = match tag {
            Tag::Paragraph => Some(Block::Para(self.inlines())),
            Tag::Heading { level, .. } => Some(Block::Heading(level as u8, self.inlines())),
            Tag::CodeBlock(kind) => {
                let language = match kind {
                    CodeBlockKind::Fenced(info) => info.split_whitespace().next().unwrap_or("").to_string(),
                    CodeBlockKind::Indented => String::new(),
                };
                let mut text = String::new();
                while let Some(Event::Text(t)) = self.events.peek() {
                    text.push_str(t);
                    self.events.next();
                }
                match fenced(&language) {
                    Some((notation, stem)) => {
                        self.formulas += 1;
                        let style = Inline { math: true, display: true, notation, stem, ..Default::default() };
                        Some(Block::Para(vec![Run { text: text.trim().to_string(), style }]))
                    }
                    None => Some(Block::Code { language, text }),
                }
            }
            Tag::BlockQuote(_) => Some(Block::Quote(self.blocks(depth + 1))),
            Tag::List(start) => {
                let mut items = Vec::new();
                while let Some(Event::Start(Tag::Item)) = self.events.peek() {
                    self.events.next();
                    let task = match self.events.peek() {
                        Some(Event::TaskListMarker(done)) => {
                            let done = *done;
                            self.events.next();
                            Some(done)
                        }
                        _ => None,
                    };
                    items.push(Item { task, blocks: self.blocks(depth + 1) });
                    self.end(); // End(Item)
                }
                Some(Block::List { start, items })
            }
            Tag::Table(align) => {
                let align = align
                    .iter()
                    .map(|a| match a {
                        Alignment::Center => Align::Center,
                        Alignment::Right => Align::Right,
                        Alignment::Left | Alignment::None => Align::Left,
                    })
                    .collect();
                let mut rows = Vec::new();
                while let Some(Event::Start(Tag::TableHead | Tag::TableRow)) = self.events.peek() {
                    self.events.next();
                    let mut cells = Vec::new();
                    while let Some(Event::Start(Tag::TableCell)) = self.events.peek() {
                        self.events.next();
                        cells.push(self.inlines());
                        self.end(); // End(TableCell)
                    }
                    rows.push(cells);
                    self.end(); // End(TableHead | TableRow)
                }
                Some(Block::Table { align, rows })
            }
            Tag::HtmlBlock => {
                let mut text = String::new();
                while let Some(Event::Html(h) | Event::Text(h)) = self.events.peek() {
                    text.push_str(h);
                    self.events.next();
                }
                Some(Block::Para(vec![Run { text: text.trim_end().to_string(), style: Inline { code: true, ..Default::default() } }]))
            }
            // Footnote bodies, metadata and definition lists: their text as paragraphs.
            _ => self.blocks(depth + 1).into_iter().next(),
        };
        self.end();
        block
    }

    /// Inline events up to the next block event, as runs.
    fn inlines(&mut self) -> Vec<Run> {
        let mut runs: Vec<Run> = Vec::new();
        let mut style = Inline::default();
        // The style before each open format tag, restored at its close tag.
        let mut open: Vec<(&'static str, Inline)> = Vec::new();
        let push = |runs: &mut Vec<Run>, text: &str, style: Inline| match runs.last_mut() {
            Some(last) if last.style == style && last.text != "\n" && text != "\n" => last.text.push_str(text),
            _ => runs.push(Run { text: text.to_string(), style }),
        };
        while let Some(e) = self.events.peek() {
            if !is_inline(e) {
                break;
            }
            let Some(e) = self.events.next() else { break };
            match e {
                Event::Text(t) => push(&mut runs, &t, style),
                Event::Code(t) => push(&mut runs, &t, Inline { code: true, ..style }),
                Event::InlineHtml(t) => match markup::html(&t) {
                    Some(Html::Open(name, change)) => {
                        open.push((name, style));
                        style.underline |= change.underline;
                        style.mark |= change.mark;
                        style.color = change.color.or(style.color);
                        if let Some(family) = change.font {
                            style.font = self.font(family).or(style.font);
                        }
                    }
                    Some(Html::Close(name)) => {
                        if let Some(at) = open.iter().rposition(|(n, _)| *n == name) {
                            style = open[at].1;
                            open.truncate(at);
                        }
                    }
                    None => push(&mut runs, &t, Inline { code: true, ..style }),
                },
                Event::InlineMath(t) => {
                    self.formulas += 1;
                    let mut chars = t.chars();
                    match chars.next().and_then(marked) {
                        Some((notation, stem)) => push(&mut runs, chars.as_str(), Inline { math: true, notation, stem, ..style }),
                        None => push(&mut runs, &t, Inline { math: true, ..style }),
                    }
                }
                Event::DisplayMath(t) => {
                    self.formulas += 1;
                    push(&mut runs, &t, Inline { math: true, display: true, ..style });
                }
                Event::FootnoteReference(t) => push(&mut runs, &format!("[{t}]"), style),
                Event::SoftBreak => push(&mut runs, " ", style),
                Event::HardBreak => push(&mut runs, "\n", style),
                Event::TaskListMarker(done) => push(&mut runs, if done { "[x] " } else { "[ ] " }, style),
                Event::Start(Tag::Emphasis) => style.italic = true,
                Event::End(TagEnd::Emphasis) => style.italic = false,
                Event::Start(Tag::Strong) => style.bold = true,
                Event::End(TagEnd::Strong) => style.bold = false,
                Event::Start(Tag::Strikethrough) => style.strike = true,
                Event::End(TagEnd::Strikethrough) => style.strike = false,
                Event::Start(Tag::Link { dest_url, .. }) => {
                    style.link = true;
                    if self.links.len() < usize::from(u16::MAX) {
                        style.href = u16::try_from(self.links.len()).ok();
                        self.links.push(dest_url.to_string());
                    }
                }
                Event::End(TagEnd::Link) => {
                    style.link = false;
                    style.href = None;
                }
                // An image shows its alt text in italics: pictures go on the slide, not in the text.
                Event::Start(Tag::Image { .. }) => style.italic = true,
                Event::End(TagEnd::Image) => style.italic = false,
                _ => {}
            }
        }
        runs
    }

    /// The index of `family` in the fonts table, added if new.
    fn font(&mut self, family: String) -> Option<u16> {
        let at = match self.fonts.iter().position(|f| *f == family) {
            Some(at) => at,
            None => {
                self.fonts.push(family);
                self.fonts.len() - 1
            }
        };
        u16::try_from(at).ok()
    }

    /// The text of the rest of the current container, through its end event, as one string.
    fn flatten(&mut self) -> String {
        let mut open = 1usize;
        let mut text = String::new();
        for e in self.events.by_ref() {
            match e {
                Event::Start(_) => open += 1,
                Event::End(_) => {
                    open -= 1;
                    if open == 0 {
                        break;
                    }
                    text.push(' ');
                }
                Event::Text(t) | Event::Code(t) | Event::InlineMath(t) | Event::DisplayMath(t) | Event::Html(t) | Event::InlineHtml(t) => {
                    text.push_str(&t)
                }
                _ => {}
            }
        }
        text.split_whitespace().collect::<Vec<_>>().join(" ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(runs: &[Run]) -> String {
        runs.iter().map(|r| r.text.as_str()).collect()
    }

    #[test]
    fn blocks_and_inline_styles_are_read() {
        let doc = parse("# Title\n\nSome *em* and **strong** `code`.\n\n- one\n- [x] two\n\n> quoted\n\n---\n\n```py\nx = 1\n```\n");
        let b = &doc.blocks;
        assert!(matches!(&b[0], Block::Heading(1, r) if text(r) == "Title"));
        let Block::Para(runs) = &b[1] else { panic!("{:?}", b[1]) };
        assert!(runs.iter().any(|r| r.text == "em" && r.style.italic));
        assert!(runs.iter().any(|r| r.text == "strong" && r.style.bold));
        assert!(runs.iter().any(|r| r.text == "code" && r.style.code));
        let Block::List { start: None, items } = &b[2] else { panic!("{:?}", b[2]) };
        assert_eq!((items[0].task, items[1].task), (None, Some(true)));
        assert!(matches!(&b[3], Block::Quote(inner) if matches!(&inner[0], Block::Para(r) if text(r) == "quoted")));
        assert_eq!(b[4], Block::Rule);
        assert_eq!(b[5], Block::Code { language: "py".into(), text: "x = 1\n".into() });
        assert_eq!(doc.formulas, 0);
    }

    #[test]
    fn tables_keep_their_header_cells_and_alignment() {
        let doc = parse("| a | b |\n|:-|-:|\n| 1 | 2 |\n| 3 | 4 |\n");
        let Block::Table { align, rows } = &doc.blocks[0] else { panic!("{:?}", doc.blocks) };
        assert_eq!(align, &[Align::Left, Align::Right]);
        assert_eq!(rows.len(), 3);
        assert_eq!(text(&rows[2][1]), "4");
    }

    #[test]
    fn formulas_are_kept_as_source_and_counted() {
        let doc = parse("Area $\\pi r^2$ and\n\n$$x^2$$\n");
        assert_eq!(doc.formulas, 2);
        let Block::Para(runs) = &doc.blocks[0] else { panic!() };
        assert!(runs.iter().any(|r| r.style.math && !r.style.display && r.text == "\\pi r^2"));
        let Block::Para(runs) = &doc.blocks[1] else { panic!() };
        assert!(runs.iter().any(|r| r.style.display && r.text == "x^2"));
    }

    #[test]
    fn notation_markers_and_math_fences_name_the_formula_notation_and_code_is_left_alone() {
        let doc = parse(
            "A asciimath:[[[a,b],[c,d]]] *b* latexmath:[\\frac{a}{b}] `stem:[x]` stem:[a*b*c]\n\n```asciimath\nsum_(i=1)^n i\n```\n\n```\nstem:[y]\n```\n",
        );
        assert_eq!(doc.formulas, 4);
        let Block::Para(runs) = &doc.blocks[0] else { panic!() };
        let math: Vec<(&str, Option<Notation>, bool)> =
            runs.iter().filter(|r| r.style.math).map(|r| (r.text.as_str(), r.style.notation, r.style.stem)).collect();
        assert_eq!(
            math,
            [("[[a,b],[c,d]]", Some(Notation::AsciiMath), false), ("\\frac{a}{b}", Some(Notation::Latex), false), ("a*b*c", None, true)]
        );
        assert!(runs.iter().any(|r| r.style.bold || r.style.italic), "Markdown around a marker still works");
        assert!(runs.iter().any(|r| r.style.code && r.text == "stem:[x]"), "a code span keeps its marker");
        assert!(matches!(&doc.blocks[1], Block::Para(r) if r[0].style.display && r[0].style.notation == Some(Notation::AsciiMath)));
        assert!(matches!(&doc.blocks[2], Block::Code { text, .. } if text.contains("stem:[y]")), "a fenced block keeps its marker");
    }

    #[test]
    fn escaped_brackets_stay_inside_an_asciidoc_formula() {
        let doc = parse("T stem:[ [[1, t_x\\], [0, t_y\\] \\] ] after\n");
        let Block::Para(runs) = &doc.blocks[0] else { panic!() };
        let math: Vec<&str> = runs.iter().filter(|r| r.style.math).map(|r| r.text.as_str()).collect();
        assert_eq!(math, ["[[1, t_x\\], [0, t_y\\] \\]"]);
        assert!(runs.last().is_some_and(|r| r.text.ends_with("after")));
    }

    #[test]
    fn hostile_nesting_is_flattened_not_recursed() {
        for src in [">".repeat(10_000) + " deep", "- ".repeat(5_000) + "x", "[".repeat(20_000), "*".repeat(20_000) + "a"] {
            let doc = parse(&src);
            assert!(!doc.blocks.is_empty(), "{}", &src[..10]);
        }
    }
}
