//! # normalize — any docstring style → one sectioned Markdown page (F6, D-061)
//!
//! ## What it does
//! A documentation source hands over a [`Raw`] entry: a symbol, its signature and its docstring
//! as the library wrote it. [`page`] recognises the style — OpenCV's Doxygen ([`doxygen`]), NumPy
//! style, Google style or Sphinx fields ([`docstring`]), or plain text — reads it into one
//! [`Doc`], and writes the page with the fixed headings of FORMATS §4 (`## Signature`, `## Brief`,
//! `## Description`, `## Parameters`, `## Returns`, `## Raises`, `## Notes`, `## Examples`,
//! `## See also`, plus `## Methods` for classes). Lines that the library wrapped by hand are joined
//! again into paragraphs, so the text reflows at the slide's width. Formulas go through
//! [`latex::formula`]; images become `[figure: …]` placeholders until Phase 4b.
//!
//! ## Rust concepts used here
//! - `#[derive(Deserialize)]` with `#[serde(default)]` reads the dumper's JSON even when keys are
//!   missing (an old dumper, or a source that knows less).

pub mod docstring;
pub mod doxygen;
pub mod latex;
pub mod man;

use serde::Deserialize;

/// One documented symbol as a source gives it (the Python dumper's JSON line).
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Raw {
    pub symbol: String,
    /// `function`, `class`, `module`… when the source knows it.
    pub kind: Option<String>,
    pub module: Option<String>,
    /// The library version, when the source tells it.
    pub version: Option<String>,
    /// The call signature without the name, e.g. `(x, axis=None)`.
    pub signature: Option<String>,
    pub doc: Option<String>,
    /// The public members of a class: name, signature and first docstring line.
    pub members: Vec<Member>,
    /// The value of a constant, when it has no docstring.
    pub value: Option<String>,
    /// Why the source could not read the symbol.
    pub error: Option<String>,
}

/// A class member listed under `## Methods`.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Member {
    pub name: String,
    pub signature: Option<String>,
    pub summary: Option<String>,
}

/// A normalised page and what happened to its formulas.
#[derive(Clone, Debug, PartialEq)]
pub struct Page {
    pub text: String,
    /// The docstring style recognised: `doxygen`, `numpy`, `google`, `sphinx` or `plain`.
    pub style: &'static str,
    /// Formulas converted to Typst.
    pub converted: usize,
    /// Formulas kept as LaTeX text, because a command is unknown.
    pub kept: usize,
}

/// A docstring read into parts, whatever its style.
#[derive(Debug, Default)]
pub struct Doc {
    pub signatures: Vec<String>,
    /// The highlighting language of the signatures (`python` when empty).
    pub language: String,
    pub brief: Vec<String>,
    pub description: Vec<String>,
    pub params: Vec<Item>,
    pub returns: Vec<Item>,
    pub raises: Vec<Item>,
    pub notes: Vec<String>,
    pub examples: Vec<String>,
    pub see_also: Vec<String>,
    /// Other titled sections (Attributes, References…), in order.
    pub other: Vec<(String, Vec<String>)>,
}

/// A named entry of a list section: a parameter, a return value, an exception.
#[derive(Debug, Default, Clone)]
pub struct Item {
    pub name: String,
    pub kind: String,
    pub lines: Vec<String>,
}

/// Counts formulas while a page is written.
#[derive(Debug, Default)]
pub struct Ctx {
    pub converted: usize,
    pub kept: usize,
}

impl Ctx {
    /// The Markdown for one formula (see [`latex::formula`]).
    pub fn formula(&mut self, tex: &str, display: bool) -> String {
        let (md, ok) = latex::formula(tex, display);
        if ok {
            self.converted += 1;
        } else {
            self.kept += 1;
        }
        md
    }
}

/// The page for `raw`.
pub fn page(raw: &Raw) -> Page {
    let mut ctx = Ctx::default();
    let doc_text = raw.doc.as_deref().unwrap_or_default();
    let (mut doc, style) =
        if doxygen::looks_like(doc_text) { (doxygen::read(doc_text, &mut ctx), "doxygen") } else { docstring::read(doc_text, &mut ctx) };
    if doc.signatures.is_empty()
        && let Some(sig) = &raw.signature
    {
        let name = raw.symbol.rsplit('.').next().unwrap_or(&raw.symbol);
        doc.signatures.push(format!("{name}{sig}"));
    }
    let subtitle = raw.version.as_deref().filter(|v| !v.is_empty()).map(|v| format!("{} {v}", raw.symbol.split('.').next().unwrap_or_default()));
    assemble(&raw.symbol, subtitle.as_deref(), &doc, raw, style, ctx)
}

/// The page for a [`Doc`] a source read itself (a docset's HTML), under `symbol` with a subtitle
/// such as the docset's title; `ctx` holds the formulas counted while reading it.
pub fn page_from_doc(symbol: &str, subtitle: Option<&str>, doc: &Doc, style: &'static str, ctx: Ctx) -> Page {
    assemble(symbol, subtitle, doc, &Raw::default(), style, ctx)
}

fn assemble(symbol: &str, subtitle: Option<&str>, doc: &Doc, raw: &Raw, style: &'static str, mut ctx: Ctx) -> Page {
    let mut text = format!("# {symbol}\n");
    if let Some(s) = subtitle {
        text.push_str(&format!("\n*{s}*\n"));
    }
    write(&mut text, doc, raw, &mut ctx);
    Page { text, style, converted: ctx.converted, kept: ctx.kept }
}

fn write(out: &mut String, doc: &Doc, raw: &Raw, ctx: &mut Ctx) {
    if !doc.signatures.is_empty() {
        let lang = if doc.language.is_empty() { "python" } else { &doc.language };
        out.push_str(&format!("\n## Signature\n\n```{lang}\n{}\n```\n", doc.signatures.join("\n")));
    }
    section(out, "Brief", &reflow(&doc.brief));
    let mut description = reflow(&doc.description);
    if description.is_empty()
        && doc.brief.is_empty()
        && let Some(v) = &raw.value
    {
        description = format!("Value: `{v}`");
    }
    section(out, "Description", &description);
    section(out, "Parameters", &items(&doc.params));
    section(out, "Returns", &items(&doc.returns));
    section(out, "Raises", &items(&doc.raises));
    section(out, "Notes", &doc.notes.iter().map(|n| reflow(&lines(n))).collect::<Vec<_>>().join("\n\n"));
    section(out, "Examples", &reflow(&lines(&doc.examples.join("\n\n"))));
    for (title, body) in &doc.other {
        section(out, title, &reflow(body));
    }
    let methods: Vec<String> = raw
        .members
        .iter()
        .map(|m| {
            let sig = m.signature.as_deref().unwrap_or("");
            match m.summary.as_deref().filter(|s| !s.is_empty()) {
                Some(s) => format!("- `{}{}` — {}", m.name, sig, docstring::inline(s.trim(), ctx)),
                None => format!("- `{}{}`", m.name, sig),
            }
        })
        .collect();
    section(out, "Methods", &methods.join("\n"));
    section(out, "See also", &doc.see_also.join(", "));
}

fn section(out: &mut String, title: &str, body: &str) {
    let body = body.trim_matches('\n');
    if body.trim().is_empty() {
        return;
    }
    out.push_str(&format!("\n## {title}\n\n{body}\n"));
}

fn lines(text: &str) -> Vec<String> {
    text.lines().map(str::to_string).collect()
}

/// A list section: `- **name** (*type*) — text`, continuation lines indented under the item.
fn items(items: &[Item]) -> String {
    let mut out = Vec::new();
    for it in items {
        let mut head = String::from("- ");
        if !it.name.is_empty() {
            head.push_str(&format!("**{}**", it.name));
        }
        if !it.kind.is_empty() {
            if !it.name.is_empty() {
                head.push(' ');
            }
            head.push_str(&format!("(*{}*)", it.kind.trim()));
        }
        let body = reflow(&it.lines);
        if !body.is_empty() {
            if head.len() > 2 {
                head.push_str(" — ");
            }
            let mut first = true;
            for l in body.lines() {
                if first {
                    head.push_str(l);
                    first = false;
                } else if l.is_empty() {
                    head.push('\n');
                } else {
                    head.push_str(&format!("\n  {l}"));
                }
            }
        }
        out.push(head);
    }
    out.join("\n")
}

/// Is this line the start of a list item (`-`, `*`, `+`, `1.`, `1)`)?
fn list_item(line: &str) -> bool {
    let t = line.trim_start();
    if t.starts_with("- ") || t.starts_with("* ") || t.starts_with("+ ") {
        return true;
    }
    let digits = t.chars().take_while(char::is_ascii_digit).count();
    digits > 0 && (t[digits..].starts_with(". ") || t[digits..].starts_with(") "))
}

/// Lines wrapped by hand, joined back into paragraphs. Blank lines end a paragraph; list items,
/// table rows, headings and blocks (fenced code, display math) keep their own lines.
pub fn reflow(src: &[String]) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut joinable = false;
    let mut fence: Option<String> = None;
    for line in src {
        let t = line.trim();
        if let Some(f) = &fence {
            out.push(line.trim_end().to_string());
            if t == f {
                fence = None;
            }
            continue;
        }
        if t.starts_with("```") || t == "$$" {
            fence = Some(if t == "$$" { "$$".into() } else { "```".into() });
            if out.last().is_some_and(|l| !l.is_empty()) {
                out.push(String::new());
            }
            out.push(t.to_string());
            joinable = false;
            continue;
        }
        if t.is_empty() {
            if out.last().is_some_and(|l| !l.is_empty()) {
                out.push(String::new());
            }
            joinable = false;
            continue;
        }
        if list_item(t) {
            // A list after a paragraph needs a blank line to be a list everywhere.
            if out.last().is_some_and(|l| !l.is_empty() && !list_item(l)) {
                out.push(String::new());
            }
            out.push(t.to_string());
            joinable = true;
            continue;
        }
        if t.starts_with('|') || t.starts_with("**") && t.ends_with("**") {
            out.push(t.to_string());
            joinable = false;
            continue;
        }
        match out.last_mut() {
            Some(last) if joinable => {
                last.push(' ');
                last.push_str(t);
            }
            _ => {
                if out.last().is_some_and(|l| l.starts_with('|') || l.starts_with("**") && l.ends_with("**")) {
                    out.push(String::new());
                }
                out.push(t.to_string());
            }
        }
        joinable = true;
    }
    while out.last().is_some_and(String::is_empty) {
        out.pop();
    }
    while out.first().is_some_and(String::is_empty) {
        out.remove(0);
    }
    out.join("\n")
}

/// Text made safe for Markdown: a `<` before a letter would start an HTML tag, and a `#` or `>` at
/// the start of a line a heading or a quote.
pub fn escape_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut prev = '\n';
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            // `<https://…>` is a link and stays one.
            '<' if chars.peek().is_some_and(|n| n.is_ascii_alphabetic() || *n == '/') && !chars.clone().take(4).eq("http".chars()) => {
                out.push_str("\\<")
            }
            '#' | '>' if prev == '\n' => {
                out.push('\\');
                out.push(c);
            }
            c => out.push(c),
        }
        prev = c;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(s: &[&str]) -> Vec<String> {
        s.iter().map(|l| l.to_string()).collect()
    }

    #[test]
    fn hand_wrapped_lines_join_while_lists_and_blocks_keep_their_lines() {
        let text = reflow(&v(&["The image is", "blurred twice.", "- one", "  more", "- two", "", "```python", "a = 1", "b = 2", "```", "End."]));
        assert_eq!(text, "The image is blurred twice.\n\n- one more\n- two\n\n```python\na = 1\nb = 2\n```\nEnd.");
    }
}
