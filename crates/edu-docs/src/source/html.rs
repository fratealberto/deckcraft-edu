//! # html — a documentation page's HTML → one symbol's [`Doc`] (docsets, D-061)
//!
//! ## What it does
//! [`parse`] reads HTML leniently into a tree (an arena of nodes with parent links): void tags,
//! tags closed implicitly (`<p>`, `<li>`, `<dt>`, `<td>`…), entities, `<script>`/`<style>` skipped.
//! [`entry`] finds the symbol's part of the page from its anchor and reads it into a [`Doc`]:
//! - Doxygen (OpenCV, Eigen…): the `div.memitem` after the anchor — the prototype tables are the
//!   signatures, `dl.params` the parameters, `dl.section` the return value, notes and see-also;
//! - Sphinx (NumPy, Python, PyTorch…): the `dl` whose `dt` holds the anchor — `dt` is the
//!   signature, the field list gives parameters, returns and raises, rubrics the other sections;
//! - anything else: the element at the anchor (a heading takes its section), or the page's main
//!   content when there is no anchor (cppreference).
//!
//! Inside, [`Writer`] turns blocks and inline markup into Markdown: paragraphs, lists, definition
//! lists, tables (GitHub style), code blocks (with the language from the class), Doxygen
//! fragments, MathJax and Doxygen formulas (through [`Ctx::formula`]), images as placeholders.
//!
//! ## Rust concepts used here
//! - The tree is a `Vec<Node>` addressed by index (`usize`), a common Rust pattern for trees with
//!   parent links: no reference cycles, no `Rc`/`RefCell`.

use crate::normalize::{Ctx, Doc, Item, escape_text};

#[derive(Debug)]
enum Kind {
    Element { name: String, attrs: Vec<(String, String)> },
    Text(String),
}

#[derive(Debug)]
struct Node {
    kind: Kind,
    parent: Option<usize>,
    children: Vec<usize>,
}

/// A parsed page.
pub struct Html {
    nodes: Vec<Node>,
}

const VOID: &[&str] = &["area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source", "track", "wbr"];
const SKIP: &[&str] = &["script", "style", "noscript", "template", "svg", "nav", "header", "footer", "button", "form", "head"];
/// Tags a new one of these closes when it is still open (`<p>a<p>b`).
const AUTO_CLOSE: &[(&str, &[&str])] = &[
    ("p", &["p"]),
    ("li", &["li"]),
    ("dt", &["dt", "dd"]),
    ("dd", &["dt", "dd"]),
    ("tr", &["tr", "td", "th"]),
    ("td", &["td", "th"]),
    ("th", &["td", "th"]),
    ("option", &["option"]),
];
const BLOCK: &[&str] = &[
    "p",
    "div",
    "section",
    "article",
    "main",
    "aside",
    "blockquote",
    "pre",
    "ul",
    "ol",
    "li",
    "dl",
    "dt",
    "dd",
    "table",
    "thead",
    "tbody",
    "tfoot",
    "tr",
    "td",
    "th",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "hr",
    "figure",
    "figcaption",
    "details",
    "summary",
    "center",
];

/// HTML text with its entities decoded.
fn decode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let end = rest[1..].find(';').map(|e| e + 1).filter(|e| *e <= 10);
        let decoded = end.and_then(|e| {
            let name = &rest[1..e];
            let c = match name {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                "nbsp" => Some(' '),
                "ndash" => Some('–'),
                "mdash" => Some('—'),
                "hellip" => Some('…'),
                "times" => Some('×'),
                "para" => Some('¶'),
                "copy" => Some('©'),
                "rarr" => Some('→'),
                "larr" => Some('←'),
                "le" => Some('≤'),
                "ge" => Some('≥'),
                "ne" => Some('≠'),
                "minus" => Some('−'),
                "laquo" => Some('«'),
                "raquo" => Some('»'),
                "lsquo" | "rsquo" => Some('\''),
                "ldquo" | "rdquo" => Some('"'),
                "zwj" | "zwnj" | "shy" => Some('\u{200B}'),
                _ => {
                    let num = name.strip_prefix('#')?;
                    let code = match num.strip_prefix(['x', 'X']) {
                        Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                        None => num.parse().ok()?,
                    };
                    char::from_u32(code)
                }
            }?;
            Some((c, e + 1))
        });
        match decoded {
            Some(('\u{200B}', len)) => rest = &rest[len..],
            Some((c, len)) => {
                out.push(c);
                rest = &rest[len..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// `html` as a tree. Never fails: broken markup gives a best-effort tree.
pub fn parse(html: &str) -> Html {
    let mut nodes = vec![Node { kind: Kind::Element { name: "#root".into(), attrs: Vec::new() }, parent: None, children: Vec::new() }];
    let mut open: Vec<usize> = vec![0];
    let bytes = html.as_bytes();
    let mut i = 0;
    let push = |nodes: &mut Vec<Node>, open: &[usize], kind: Kind| -> usize {
        let parent = *open.last().unwrap_or(&0);
        nodes.push(Node { kind, parent: Some(parent), children: Vec::new() });
        let id = nodes.len() - 1;
        nodes[parent].children.push(id);
        id
    };
    while i < bytes.len() {
        if bytes[i] != b'<' {
            let end = html[i..].find('<').map_or(html.len(), |e| i + e);
            push(&mut nodes, &open, Kind::Text(decode(&html[i..end])));
            i = end;
            continue;
        }
        let rest = &html[i..];
        if rest.starts_with("<!--") {
            i += rest.find("-->").map_or(rest.len(), |e| e + 3);
            continue;
        }
        if rest.starts_with("<!") || rest.starts_with("<?") {
            i += rest.find('>').map_or(rest.len(), |e| e + 1);
            continue;
        }
        let Some(close) = tag_end(rest) else {
            push(&mut nodes, &open, Kind::Text(decode(rest)));
            break;
        };
        let inner = &rest[1..close];
        i += close + 1;
        if let Some(name) = inner.strip_prefix('/') {
            let name = name.trim().to_ascii_lowercase();
            // Close up to the matching open tag, if there is one.
            if let Some(pos) = open.iter().rposition(|&n| matches!(&nodes[n].kind, Kind::Element { name: m, .. } if *m == name)) {
                open.truncate(pos.max(1));
            }
            continue;
        }
        let self_closing = inner.ends_with('/');
        let inner = inner.trim_end_matches('/');
        let name_len = inner.find(|c: char| c.is_whitespace()).unwrap_or(inner.len());
        let name = inner[..name_len].to_ascii_lowercase();
        if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == ':') {
            push(&mut nodes, &open, Kind::Text(decode(&rest[..close + 1])));
            continue;
        }
        if SKIP.contains(&name.as_str()) && !self_closing {
            // Skip to the closing tag; nothing inside is documentation.
            let closing = format!("</{name}");
            let lower = html[i..].to_ascii_lowercase();
            i += lower.find(&closing).map_or(html.len() - i, |e| e + html[i + e..].find('>').map_or(0, |g| g + 1));
            continue;
        }
        if let Some((_, closes)) = AUTO_CLOSE.iter().find(|(n, _)| *n == name) {
            // Close an open tag of these names unless a list, table or definition list lies between.
            let fence = ["ul", "ol", "dl", "table", "div", "section"];
            for (pos, &n) in open.iter().enumerate().rev() {
                let Kind::Element { name: m, .. } = &nodes[n].kind else { continue };
                if closes.contains(&m.as_str()) {
                    open.truncate(pos.max(1));
                    break;
                }
                if fence.contains(&m.as_str()) {
                    break;
                }
            }
        }
        let id = push(&mut nodes, &open, Kind::Element { name: name.clone(), attrs: attributes(&inner[name_len..]) });
        if !self_closing && !VOID.contains(&name.as_str()) {
            open.push(id);
        }
    }
    Html { nodes }
}

/// The index of the `>` that ends the tag starting `rest`, quotes respected.
fn tag_end(rest: &str) -> Option<usize> {
    let mut quote: Option<char> = None;
    for (k, c) in rest.char_indices().skip(1) {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => quote = Some(c),
            (None, '>') => return Some(k),
            (None, '<') if k == 1 => return None,
            _ => {}
        }
    }
    None
}

fn attributes(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        while i < chars.len() && chars[i].is_whitespace() {
            i += 1;
        }
        let start = i;
        while i < chars.len() && !chars[i].is_whitespace() && chars[i] != '=' {
            i += 1;
        }
        let name: String = chars[start..i].iter().collect::<String>().to_ascii_lowercase();
        while i < chars.len() && chars[i].is_whitespace() {
            i += 1;
        }
        let mut value = String::new();
        if i < chars.len() && chars[i] == '=' {
            i += 1;
            while i < chars.len() && chars[i].is_whitespace() {
                i += 1;
            }
            if i < chars.len() && (chars[i] == '"' || chars[i] == '\'') {
                let q = chars[i];
                i += 1;
                let s = i;
                while i < chars.len() && chars[i] != q {
                    i += 1;
                }
                value = chars[s..i].iter().collect();
                i += 1;
            } else {
                let s = i;
                while i < chars.len() && !chars[i].is_whitespace() {
                    i += 1;
                }
                value = chars[s..i].iter().collect();
            }
        }
        if !name.is_empty() {
            out.push((name, decode(&value)));
        }
    }
    out
}

impl Html {
    fn name(&self, n: usize) -> &str {
        match &self.nodes[n].kind {
            Kind::Element { name, .. } => name,
            Kind::Text(_) => "",
        }
    }

    fn attr(&self, n: usize, key: &str) -> Option<&str> {
        match &self.nodes[n].kind {
            Kind::Element { attrs, .. } => attrs.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str()),
            Kind::Text(_) => None,
        }
    }

    fn has_class(&self, n: usize, class: &str) -> bool {
        self.attr(n, "class").is_some_and(|c| c.split_whitespace().any(|x| x == class))
    }

    fn elements(&self, n: usize) -> impl Iterator<Item = usize> + '_ {
        self.nodes[n].children.iter().copied().filter(|&c| matches!(self.nodes[c].kind, Kind::Element { .. }))
    }

    /// Every node under `n`, depth first, `n` first.
    fn descendants(&self, n: usize) -> Vec<usize> {
        let mut out = Vec::new();
        let mut stack = vec![n];
        while let Some(x) = stack.pop() {
            out.push(x);
            stack.extend(self.nodes[x].children.iter().rev());
        }
        out
    }

    fn find(&self, n: usize, test: impl Fn(usize) -> bool) -> Option<usize> {
        self.descendants(n).into_iter().find(|&x| test(x))
    }

    /// The element siblings after `n`.
    fn next_siblings(&self, n: usize) -> Vec<usize> {
        let Some(p) = self.nodes[n].parent else { return Vec::new() };
        let kids = &self.nodes[p].children;
        let at = kids.iter().position(|&k| k == n).unwrap_or(kids.len());
        kids[at + 1..].iter().copied().filter(|&k| matches!(self.nodes[k].kind, Kind::Element { .. })).collect()
    }

    /// All the text under `n`, whitespace collapsed.
    fn text(&self, n: usize) -> String {
        let mut out = String::new();
        for x in self.descendants(n) {
            if let Kind::Text(t) = &self.nodes[x].kind {
                out.push_str(t);
            }
            if self.name(x) == "br" {
                out.push(' ');
            }
        }
        out.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    /// The element with this `id` or `name` (Dash anchors are `<a name="//apple_ref/…">`).
    fn anchor(&self, anchor: &str) -> Option<usize> {
        let decoded = percent_decode(anchor);
        (0..self.nodes.len()).find(|&n| {
            [self.attr(n, "id"), self.attr(n, "name")].into_iter().flatten().any(|v| v == anchor || v == decoded || percent_decode(v) == decoded)
        })
    }
}

/// `%XX` escapes decoded (paths and anchors in docset indexes).
pub fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let Ok(b) = u8::from_str_radix(text.get(i + 1..i + 3).unwrap_or(""), 16)
        {
            out.push(b);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The part of the page `html` that documents the symbol at `anchor` (the whole page without one).
pub fn entry(html: &str, anchor: Option<&str>, ctx: &mut Ctx) -> Doc {
    let mut doc = entry_of(html, anchor, ctx);
    // C++-style declarations (`void cv::f (…)`, `template<…>`) are highlighted as C++; Python's
    // `keepdims=<no value>` is not a template.
    let template = |s: &str| s.contains('<') && !s.contains("=<");
    if doc.signatures.iter().any(|s| s.contains("::") || template(s) || s.contains(';') || s.starts_with("void ") || s.starts_with("const ")) {
        doc.language = "cpp".into();
    } else if doc.language.is_empty() && !doc.signatures.is_empty() {
        // Not Python by default: a page title (`printf, fprintf`) is plain text.
        let guessed = guess(&doc.signatures.join("\n"));
        doc.language = if guessed.is_empty() && !doc.signatures.iter().any(|s| s.contains('(')) { "text".into() } else { guessed };
    }
    doc
}

fn entry_of(html: &str, anchor: Option<&str>, ctx: &mut Ctx) -> Doc {
    let h = parse(html);
    let at = anchor.filter(|a| !a.is_empty()).and_then(|a| h.anchor(a));
    let Some(mut at) = at else { return whole_page(&h, ctx) };
    // An empty anchor (`<a name=…></a>`, `<a id=…></a>`) marks what follows it.
    if h.nodes[at].children.is_empty() || h.text(at).is_empty() {
        let next = h.next_siblings(at);
        if let Some(&item) = next.iter().take(3).find(|&&n| h.has_class(n, "memitem")) {
            return doxygen(&h, item, ctx);
        }
        match next.first() {
            Some(&n) => at = n,
            None => {
                if let Some(p) = h.nodes[at].parent {
                    at = p;
                }
            }
        }
    }
    if h.has_class(at, "memitem") {
        return doxygen(&h, at, ctx);
    }
    if h.name(at) == "dt"
        && let Some(dl) = h.nodes[at].parent.filter(|&p| h.name(p) == "dl")
    {
        return sphinx(&h, dl, ctx);
    }
    if h.name(at) == "dl" && h.elements(at).any(|c| h.name(c) == "dt") {
        return sphinx(&h, at, ctx);
    }
    if let Some(level) = heading(h.name(at)) {
        let mut doc = Doc::default();
        let mut w = Writer { h: &h, ctx };
        let mut lines = Vec::new();
        for n in h.next_siblings(at) {
            if heading(h.name(n)).is_some_and(|l| l <= level) {
                break;
            }
            lines.extend(w.block(n));
        }
        split_brief(&mut doc, lines);
        return doc;
    }
    let mut doc = Doc::default();
    let lines = Writer { h: &h, ctx }.block(at);
    split_brief(&mut doc, lines);
    doc
}

fn heading(name: &str) -> Option<u8> {
    let level = name.strip_prefix('h')?.parse::<u8>().ok()?;
    (1..=6).contains(&level).then_some(level)
}

/// The first paragraph becomes the brief, the rest the description.
fn split_brief(doc: &mut Doc, lines: Vec<String>) {
    let mut lines = lines;
    while lines.first().is_some_and(|l| l.trim().is_empty()) {
        lines.remove(0);
    }
    let end = lines.iter().position(|l| l.trim().is_empty()).unwrap_or(lines.len());
    let plain = lines[..end].iter().all(|l| !l.starts_with("```") && !l.starts_with("$$") && !l.starts_with('|') && !l.starts_with("- "));
    if plain && end > 0 {
        doc.brief = lines.drain(..end).collect();
    }
    doc.description = lines;
}

/// The page's main content (no anchor, or the anchor was not found).
fn whole_page(h: &Html, ctx: &mut Ctx) -> Doc {
    let main = ["mw-content-text", "main-content", "content"]
        .iter()
        .find_map(|id| h.find(0, |n| h.attr(n, "id") == Some(id)))
        .or_else(|| h.find(0, |n| h.attr(n, "role") == Some("main")))
        .or_else(|| h.find(0, |n| matches!(h.name(n), "main" | "article")))
        .or_else(|| h.find(0, |n| h.has_class(n, "body") || h.has_class(n, "contents")))
        .or_else(|| h.find(0, |n| h.name(n) == "body"))
        .unwrap_or(0);
    let mut doc = Doc::default();
    if let Some(title) = h.find(0, |n| h.name(n) == "h1") {
        let t = h.text(title);
        if !t.is_empty() {
            doc.signatures.push(t);
        }
    }
    let lines = Writer { h, ctx }.block(main);
    split_brief(&mut doc, lines);
    doc
}

/// Doxygen's `div.memitem`: `div.memproto` (signatures) and `div.memdoc`.
fn doxygen(h: &Html, item: usize, ctx: &mut Ctx) -> Doc {
    let mut doc = Doc::default();
    for t in h.descendants(item).into_iter().filter(|&n| h.name(n) == "table" && (h.has_class(n, "memname") || h.has_class(n, "python_language"))) {
        let sig = h.text(t).replace("( ", "(").replace(" )", ")").replace(" ,", ",").replace(",)", ")");
        let sig = sig.strip_prefix("Python:").unwrap_or(&sig).trim().to_string();
        if !sig.is_empty() {
            doc.signatures.push(sig);
        }
    }
    let Some(memdoc) = h.find(item, |n| h.has_class(n, "memdoc")) else { return doc };
    let mut w = Writer { h, ctx };
    let mut lines = Vec::new();
    for n in h.nodes[memdoc].children.clone() {
        if h.name(n) == "dl" && h.has_class(n, "params") {
            for row in h.descendants(n).into_iter().filter(|&r| h.name(r) == "tr") {
                let cells: Vec<usize> = h.elements(row).filter(|&c| h.name(c) == "td").collect();
                let Some(&name) = cells.iter().find(|&&c| h.has_class(c, "paramname")) else { continue };
                let text = cells.last().filter(|&&c| c != name).map(|&c| w.inline_of(c)).unwrap_or_default();
                doc.params.push(Item { name: h.text(name), kind: String::new(), lines: vec![text] });
            }
            continue;
        }
        if h.name(n) == "dl" && h.has_class(n, "section") {
            let body: Vec<String> = h.elements(n).filter(|&c| h.name(c) == "dd").flat_map(|dd| w.block(dd)).collect();
            let title = h.elements(n).find(|&c| h.name(c) == "dt").map(|t| h.text(t)).unwrap_or_default();
            match () {
                _ if h.has_class(n, "return") => doc.returns.push(Item { lines: body, ..Item::default() }),
                _ if h.has_class(n, "see") => {
                    for a in h.descendants(n).into_iter().filter(|&a| h.name(a) == "a") {
                        doc.see_also.push(format!("`{}`", h.text(a)));
                    }
                }
                _ if h.has_class(n, "note") || h.has_class(n, "remark") => doc.notes.push(body.join("\n")),
                _ if h.has_class(n, "warning") || h.has_class(n, "attention") => doc.notes.push(format!("**Warning:** {}", body.join("\n"))),
                _ if h.has_class(n, "deprecated") => doc.notes.push(format!("**Deprecated:** {}", body.join("\n"))),
                _ => {
                    lines.extend([String::new(), format!("**{title}**"), String::new()]);
                    lines.extend(body);
                }
            }
            continue;
        }
        // `#include <…>` is where the C++ declaration lives; not part of the explanation.
        if h.name(n) == "p" && h.text(n).starts_with("#include") {
            continue;
        }
        lines.extend(w.block(n));
    }
    split_brief(&mut doc, lines);
    doc
}

/// Sphinx's `dl` (class `py function`, `py class`…): `dt` the signature, `dd` the text.
fn sphinx(h: &Html, dl: usize, ctx: &mut Ctx) -> Doc {
    let mut doc = Doc::default();
    let mut w = Writer { h, ctx };
    for dt in h.elements(dl).filter(|&c| h.name(c) == "dt") {
        let sig = h.text(dt).replace(" #", "").replace('¶', "").replace("[source]", "").replace("( ", "(").replace(" )", ")");
        doc.signatures.push(sig.trim().trim_end_matches('#').trim().to_string());
    }
    let Some(dd) = h.elements(dl).find(|&c| h.name(c) == "dd") else { return doc };
    let mut lines = Vec::new();
    let mut target: Option<String> = None;
    for n in h.nodes[dd].children.clone() {
        if h.name(n) == "dl" && h.has_class(n, "field-list") {
            fields(h, n, &mut doc, &mut w);
            continue;
        }
        if h.name(n) == "p" && h.has_class(n, "rubric") {
            target = Some(h.text(n));
            continue;
        }
        if h.name(n) == "div" && h.has_class(n, "admonition") && h.has_class(n, "seealso") {
            for a in h.descendants(n).into_iter().filter(|&a| h.name(a) == "a" || h.has_class(a, "xref")) {
                let name = h.text(a);
                if !name.is_empty() && !doc.see_also.contains(&format!("`{name}`")) {
                    doc.see_also.push(format!("`{name}`"));
                }
            }
            continue;
        }
        if h.name(n) == "dl" && h.elements(n).any(|c| h.name(c) == "dt" && h.attr(c, "id").is_some()) {
            // A class's members are documented inside it: their signatures make the Methods list.
            continue;
        }
        let block = w.block(n);
        match target.as_deref() {
            Some("Examples" | "Example") => doc.examples.push(block.join("\n")),
            Some("Notes" | "Note") => doc.notes.push(block.join("\n")),
            Some(t) => match doc.other.iter_mut().find(|(title, _)| title == t) {
                Some((_, l)) => l.extend(block),
                None => doc.other.push((t.to_string(), block)),
            },
            None => lines.extend(block),
        }
    }
    split_brief(&mut doc, lines);
    doc
}

/// A Sphinx field list: `Parameters:`, `Returns:`, `Return type:`, `Raises:`.
fn fields(h: &Html, list: usize, doc: &mut Doc, w: &mut Writer) {
    let kids: Vec<usize> = h.elements(list).collect();
    for (k, &dt) in kids.iter().enumerate() {
        if h.name(dt) != "dt" {
            continue;
        }
        let Some(&dd) = kids.get(k + 1).filter(|&&d| h.name(d) == "dd") else { continue };
        let title = h.text(dt).trim_end_matches(':').to_string();
        // numpydoc nests a `dl` (name and classifier in `dt`, text in `dd`); Sphinx's own style
        // has one item per `li`, or the whole `dd` when it holds a single one.
        let items: Vec<Item> = match h.elements(dd).find(|&c| h.name(c) == "dl") {
            Some(inner) => numpydoc_items(h, inner, w),
            None => {
                let lis: Vec<usize> = h.descendants(dd).into_iter().filter(|&n| h.name(n) == "li").collect();
                let parts = if lis.is_empty() { vec![dd] } else { lis };
                parts.iter().map(|&p| field_item(h, p, w)).collect()
            }
        };
        match title.as_str() {
            "Parameters" | "Arguments" | "Keyword Arguments" | "Other Parameters" => doc.params.extend(items),
            "Returns" | "Return" | "Yields" => doc.returns.extend(items),
            "Return type" | "Return Type" => {
                let kind = h.text(dd);
                match doc.returns.first_mut() {
                    Some(r) if r.kind.is_empty() => r.kind = kind,
                    _ => doc.returns.push(Item { kind, ..Item::default() }),
                }
            }
            "Raises" => doc.raises.extend(items),
            _ => doc.other.push((title, w.block(dd))),
        }
    }
}

/// numpydoc's entries: `<dt><strong>name</strong><span class="classifier">type</span></dt><dd>text</dd>`.
fn numpydoc_items(h: &Html, dl: usize, w: &mut Writer) -> Vec<Item> {
    let kids: Vec<usize> = h.elements(dl).collect();
    let mut items = Vec::new();
    for (k, &dt) in kids.iter().enumerate() {
        if h.name(dt) != "dt" {
            continue;
        }
        let name = h.find(dt, |x| h.name(x) == "strong").map_or_else(|| h.text(dt), |s| h.text(s));
        let kind = h.find(dt, |x| h.has_class(x, "classifier")).map(|c| h.text(c)).unwrap_or_default();
        let lines: Vec<String> = match kids.get(k + 1).filter(|&&d| h.name(d) == "dd") {
            Some(&dd) => w.block(dd).into_iter().filter(|l| !l.trim().is_empty()).collect(),
            None => Vec::new(),
        };
        items.push(Item { name, kind, lines });
    }
    items
}

/// `<strong>name</strong> (<em>type</em>) – text`, as Sphinx writes a field entry.
fn field_item(h: &Html, n: usize, w: &mut Writer) -> Item {
    let text = w.inline_of(n);
    let first_strong = h.find(n, |x| h.name(x) == "strong").map(|s| h.text(s)).unwrap_or_default();
    let plain = h.text(n);
    if first_strong.is_empty() || !plain.starts_with(&first_strong) {
        return Item { lines: vec![text], ..Item::default() };
    }
    let after = plain[first_strong.len()..].trim_start();
    let (kind, _) = match after.strip_prefix('(').and_then(|r| r.split_once(')')) {
        Some((k, r)) => (k.to_string(), r),
        None => (String::new(), after),
    };
    // The Markdown text after the dash that separates name and type from the description.
    let body = text.split_once(" – ").or_else(|| text.split_once(" -- ")).map_or_else(String::new, |(_, b)| b.trim().to_string());
    Item { name: first_strong, kind, lines: if body.is_empty() { Vec::new() } else { vec![body] } }
}

/// Markdown writer over a parsed page.
struct Writer<'a, 'c> {
    h: &'a Html,
    ctx: &'c mut Ctx,
}

impl Writer<'_, '_> {
    /// The node as Markdown lines (a block, or inline content wrapped as a paragraph).
    fn block(&mut self, n: usize) -> Vec<String> {
        let h = self.h;
        let name = h.name(n).to_string();
        if let Kind::Text(t) = &h.nodes[n].kind {
            let t = collapse(t);
            return if t.trim().is_empty() { Vec::new() } else { vec![escape(t.trim())] };
        }
        if self.skipped(n) {
            return Vec::new();
        }
        if h.has_class(n, "math") || h.has_class(n, "formulaDsp") {
            let tex = math_source(&if name == "img" { h.attr(n, "alt").unwrap_or_default().to_string() } else { h.text(n) });
            return self.ctx.formula(&tex, true).lines().map(str::to_string).collect();
        }
        if h.has_class(n, "fragment") {
            // Doxygen code: one `div.line` per line.
            let lines: Vec<String> = h.elements(n).map(|l| code_text(h, l)).collect();
            let mut out = vec![String::new(), format!("```{}", guess(&lines.join("\n")))];
            out.extend(lines);
            out.extend(["```".into(), String::new()]);
            return out;
        }
        match name.as_str() {
            "pre" => {
                let code = code_text(h, n);
                let lang = language(h, n).unwrap_or_else(|| guess(&code));
                let mut out = vec![String::new(), format!("```{lang}")];
                out.extend(code.trim_end().lines().map(str::to_string));
                out.extend(["```".into(), String::new()]);
                out
            }
            "ul" | "ol" => {
                let mut out = vec![String::new()];
                for (k, li) in h.elements(n).filter(|&c| h.name(c) == "li").enumerate() {
                    let marker = if name == "ol" { format!("{}. ", k + 1) } else { "- ".into() };
                    let body = self.children(li);
                    let mut first = true;
                    for l in body.iter().filter(|l| !l.trim().is_empty()) {
                        out.push(if first { format!("{marker}{l}") } else { format!("  {l}") });
                        first = false;
                    }
                    if first {
                        out.push(marker.trim_end().to_string());
                    }
                }
                out.push(String::new());
                out
            }
            "dl" => {
                let mut out = vec![String::new()];
                for c in h.elements(n) {
                    match h.name(c) {
                        "dt" => out.push(format!("- **{}**", self.inline_of(c).trim())),
                        "dd" => {
                            for l in self.children(c).iter().filter(|l| !l.trim().is_empty()) {
                                out.push(format!("  {l}"));
                            }
                        }
                        _ => {}
                    }
                }
                out.push(String::new());
                out
            }
            "table" => self.table(n),
            "hr" => vec![String::new(), "---".into(), String::new()],
            "br" => Vec::new(),
            "img" => vec![format!("[figure: {}]", figure_name(h, n))],
            _ if heading(&name).is_some() => {
                let t = self.inline_of(n);
                if t.trim().is_empty() { Vec::new() } else { vec![String::new(), format!("**{}**", t.trim()), String::new()] }
            }
            _ => {
                let mut out = if BLOCK.contains(&name.as_str()) { vec![String::new()] } else { Vec::new() };
                out.extend(self.children(n));
                if BLOCK.contains(&name.as_str()) {
                    out.push(String::new());
                }
                out
            }
        }
    }

    /// Children: inline runs gathered into paragraphs, blocks as their own lines.
    fn children(&mut self, n: usize) -> Vec<String> {
        let h = self.h;
        let mut out: Vec<String> = Vec::new();
        let mut para = String::new();
        for c in h.nodes[n].children.clone() {
            let is_block = BLOCK.contains(&h.name(c)) || h.has_class(c, "math") && h.name(c) == "div" || h.has_class(c, "formulaDsp");
            if is_block {
                if !para.trim().is_empty() {
                    out.push(para.trim().to_string());
                }
                para.clear();
                out.extend(self.block(c));
            } else {
                para.push_str(&self.inline(c));
            }
        }
        if !para.trim().is_empty() {
            out.push(para.trim().to_string());
        }
        out
    }

    /// The inline Markdown of `n`'s content, as one line.
    fn inline_of(&mut self, n: usize) -> String {
        let mut s = String::new();
        for c in self.h.nodes[n].children.clone() {
            if BLOCK.contains(&self.h.name(c)) {
                s.push(' ');
                s.push_str(&self.children(c).join(" "));
                s.push(' ');
            } else {
                s.push_str(&self.inline(c));
            }
        }
        collapse(&s).trim().to_string()
    }

    fn skipped(&self, n: usize) -> bool {
        let h = self.h;
        h.has_class(n, "headerlink")
            || h.has_class(n, "permalink")
            || h.has_class(n, "editsection")
            || h.has_class(n, "t-navbar")
            || h.has_class(n, "dashAnchor")
            || h.has_class(n, "viewcode-link")
            || h.has_class(n, "anchor") && h.text(n).is_empty()
    }

    fn inline(&mut self, n: usize) -> String {
        let h = self.h;
        if let Kind::Text(t) = &h.nodes[n].kind {
            return self.text_with_math(&collapse(t));
        }
        if self.skipped(n) {
            return String::new();
        }
        if h.has_class(n, "math") || h.has_class(n, "formulaInl") {
            let tex = math_source(&if h.name(n) == "img" { h.attr(n, "alt").unwrap_or_default().to_string() } else { h.text(n) });
            return self.ctx.formula(&tex, false);
        }
        match h.name(n) {
            "code" | "tt" | "kbd" | "samp" | "var" => {
                let t = h.text(n);
                if t.is_empty() { String::new() } else { format!("`{}`", t.replace('`', "'")) }
            }
            "em" | "i" | "cite" | "dfn" => wrap(&self.inline_of(n), "*"),
            "strong" | "b" => wrap(&self.inline_of(n), "**"),
            "br" => " ".into(),
            "img" => format!("[figure: {}]", figure_name(h, n)),
            "a" if h.text(n).is_empty() => String::new(),
            _ => {
                let mut s = String::new();
                for c in h.nodes[n].children.clone() {
                    s.push_str(&self.inline(c));
                }
                s
            }
        }
    }

    /// Text with MathJax formulas (`\(…\)`, `\[…\]`) converted.
    fn text_with_math(&mut self, text: &str) -> String {
        let mut out = String::new();
        let mut rest = text;
        while let Some(at) = rest.find("\\(").or_else(|| rest.find("\\[")) {
            let display = rest[at..].starts_with("\\[");
            let close = if display { "\\]" } else { "\\)" };
            let Some(end) = rest[at + 2..].find(close) else { break };
            out.push_str(&escape(&rest[..at]));
            out.push_str(&self.ctx.formula(&rest[at + 2..at + 2 + end], false));
            rest = &rest[at + 2 + end + 2..];
        }
        out.push_str(&escape(rest));
        out
    }

    /// A GitHub table when every cell is inline text; else one list item per row.
    fn table(&mut self, n: usize) -> Vec<String> {
        let h = self.h;
        let rows: Vec<usize> = h
            .descendants(n)
            .into_iter()
            .filter(|&r| h.name(r) == "tr" && h.nodes[r].parent.is_some_and(|p| p == n || h.nodes[p].parent == Some(n)))
            .collect();
        let cells: Vec<Vec<usize>> = rows.iter().map(|&r| h.elements(r).filter(|&c| matches!(h.name(c), "td" | "th")).collect()).collect();
        let width = cells.iter().map(Vec::len).max().unwrap_or(0);
        if width == 0 {
            return Vec::new();
        }
        let simple =
            cells.iter().flatten().all(|&c| !h.descendants(c).into_iter().skip(1).any(|d| matches!(h.name(d), "table" | "pre" | "ul" | "ol" | "dl")));
        let mut out = vec![String::new()];
        if simple && width > 1 {
            let text: Vec<Vec<String>> = cells.iter().map(|r| r.iter().map(|&c| self.inline_of(c).replace('|', "\\|")).collect()).collect();
            let text: Vec<Vec<String>> = text.into_iter().filter(|r| r.iter().any(|c| !c.is_empty())).collect();
            for (k, row) in text.iter().enumerate() {
                let mut row = row.clone();
                row.resize(width, String::new());
                out.push(format!("| {} |", row.join(" | ")));
                if k == 0 {
                    out.push(format!("|{}|", vec!["---"; width].join("|")));
                }
            }
        } else {
            // A row per paragraph: its code blocks keep their lines, the other cells join with dashes.
            for r in &cells {
                let mut inline: Vec<String> = Vec::new();
                for &c in r {
                    let lines = self.children(c);
                    if lines.iter().any(|l| l.starts_with("```") || l.starts_with("$$")) {
                        out.extend(lines);
                    } else {
                        let t = lines.iter().map(|l| l.trim()).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" ");
                        if !t.is_empty() {
                            inline.push(t);
                        }
                    }
                }
                if !inline.is_empty() {
                    out.push(inline.join(" — "));
                    out.push(String::new());
                }
            }
        }
        out.push(String::new());
        out
    }
}

fn wrap(text: &str, mark: &str) -> String {
    let t = text.trim();
    if t.is_empty() { String::new() } else { format!("{mark}{t}{mark}") }
}

fn collapse(t: &str) -> String {
    let mut out = String::with_capacity(t.len());
    let mut space = false;
    for c in t.chars() {
        if c.is_whitespace() {
            space = true;
        } else {
            if space {
                out.push(' ');
            }
            space = false;
            out.push(c);
        }
    }
    if space {
        out.push(' ');
    }
    out
}

/// Text made safe for Markdown: also `*` and backticks, which in HTML text are literal.
fn escape(text: &str) -> String {
    escape_text(text).replace('*', "\\*").replace('`', "\\`")
}

/// A formula's LaTeX without its delimiters (`$…$`, `\(…\)`, `\[…\]`).
fn math_source(t: &str) -> String {
    let t = t.trim();
    for (a, b) in [("$$", "$$"), ("\\[", "\\]"), ("\\(", "\\)"), ("$", "$")] {
        if let Some(inner) = t.strip_prefix(a).and_then(|r| r.strip_suffix(b)) {
            return inner.trim().to_string();
        }
    }
    t.to_string()
}

/// Code text with its line breaks (`<br>` counts as one).
fn code_text(h: &Html, n: usize) -> String {
    let mut out = String::new();
    for x in h.descendants(n) {
        match &h.nodes[x].kind {
            Kind::Text(t) => out.push_str(t),
            Kind::Element { name, .. } if name == "br" => out.push('\n'),
            _ => {}
        }
    }
    out
}

/// The language a code block's classes name (`highlight-python3`, `language-cpp`, `sourceCode r`).
fn language(h: &Html, n: usize) -> Option<String> {
    let mut x = Some(n);
    for _ in 0..4 {
        let node = x?;
        if let Some(class) = h.attr(node, "class") {
            for c in class.split_whitespace() {
                let lang = c
                    .strip_prefix("highlight-")
                    .or_else(|| c.strip_prefix("language-"))
                    .or_else(|| c.strip_prefix("lang-"))
                    .or_else(|| c.strip_prefix("mw-highlight-lang-"));
                if let Some(l) = lang.filter(|l| !l.is_empty() && *l != "default" && *l != "none") {
                    let l = l.trim_end_matches(char::is_numeric);
                    return Some(match l {
                        "pycon" | "ipython" => "python".into(),
                        "c++" => "cpp".into(),
                        other => other.to_string(),
                    });
                }
            }
        }
        x = h.nodes[node].parent;
    }
    None
}

fn guess(code: &str) -> String {
    let cpp =
        ["std::", "cv::", "#include", "->", "int ", "void "].iter().any(|m| code.contains(m)) || code.lines().any(|l| l.trim_end().ends_with(';'));
    if cpp {
        "cpp".into()
    } else if code.contains(">>>") || code.contains("import ") || code.contains("def ") {
        "python".into()
    } else {
        String::new()
    }
}

fn figure_name(h: &Html, n: usize) -> String {
    let alt = h.attr(n, "alt").unwrap_or_default().trim();
    if !alt.is_empty() {
        return alt.to_string();
    }
    h.attr(n, "src").and_then(|s| s.rsplit('/').next()).unwrap_or("image").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    // Written for these tests in the layout Doxygen and Sphinx produce; not text of any library.
    const DOXYGEN: &str = r##"<html><body><div class="contents">
<a id="ga1" name="ga1"></a>
<h2 class="memtitle"><span class="permalink"><a href="#ga1">◆ </a></span>blurIt()</h2>
<div class="memitem"><div class="memproto"><table class="memname"><tr><td class="memname">void cv::blurIt </td><td>(</td>
<td class="paramtype">InputArray </td><td class="paramname"><em>src</em>, </td></tr><tr><td></td><td>)</td></tr></table>
<table class="python_language"><tr><th>Python:</th></tr><tr><td>cv.blurIt(</td><td>src</td><td>) -&gt; </td><td>dst</td></tr></table></div>
<div class="memdoc"><p><code>#include &lt;x.hpp&gt;</code></p>
<p>Blurs an image. </p><p>Uses a box of \(k \times k\) pixels.<br/>Second line.</p>
<div class="fragment"><div class="line">x = 1;</div><div class="line">y = 2;</div></div>
<dl class="params"><dt>Parameters</dt><dd><table class="params"><tr><td class="paramname">src</td><td>input image &amp; more. </td></tr></table></dd></dl>
<dl class="section see"><dt>See also</dt><dd><a class="el" href="#">medianBlur</a>, <a class="el">blur</a></dd></dl>
</div></div>
<a id="ga2"></a><div class="memitem">other</div>
</div></body></html>"##;

    #[test]
    fn a_doxygen_member_gives_signatures_parameters_and_see_also() {
        let mut ctx = Ctx::default();
        let d = entry(DOXYGEN, Some("ga1"), &mut ctx);
        assert_eq!(d.signatures, ["void cv::blurIt (InputArray src)", "cv.blurIt(src) -> dst"]);
        assert_eq!(d.brief, ["Blurs an image."]);
        let text = d.description.join("\n");
        assert!(
            text.contains("Uses a box of $k times k$ pixels.") && text.contains("```cpp\nx = 1;\ny = 2;\n```") && !text.contains("#include"),
            "{text}"
        );
        assert_eq!((d.params[0].name.as_str(), d.params[0].lines.join(" ").as_str()), ("src", "input image & more."));
        assert_eq!(d.see_also, ["`medianBlur`", "`blur`"]);
        assert!(!text.contains("other"));
    }

    const SPHINX: &str = r##"<dl class="py function"><a class="dashAnchor" name="//apple_ref/Function/m.f"></a>
<dt class="sig" id="m.f"><span class="sig-prename">m.</span><span class="sig-name">f</span>(<em>x</em>, <em>n=3</em>)<a class="headerlink" href="#m.f">#</a></dt>
<dd><p>Do a thing.</p><p>Longer <code class="docutils literal"><span class="pre">x</span></code> text.</p>
<dl class="field-list simple"><dt class="field-odd">Parameters<span class="colon">:</span></dt><dd class="field-odd"><ul class="simple">
<li><p><strong>x</strong> (<em>int</em>) – The value.</p></li><li><p><strong>n</strong> (<em>int, optional</em>) – Count.</p></li></ul></dd>
<dt class="field-even">Returns<span class="colon">:</span></dt><dd class="field-even"><p>The result.</p></dd>
<dt class="field-odd">Return type<span class="colon">:</span></dt><dd class="field-odd"><p>float</p></dd></dl>
<p class="rubric">Examples</p><div class="highlight-python3 notranslate"><div class="highlight"><pre><span class="gp">&gt;&gt;&gt; </span>m.f(1)
2.0
</pre></div></div></dd></dl>"##;

    #[test]
    fn a_sphinx_entry_gives_fields_and_rubric_sections() {
        let mut ctx = Ctx::default();
        let d = entry(SPHINX, Some("//apple_ref/Function/m.f"), &mut ctx);
        assert_eq!(d.signatures, ["m.f(x, n=3)"]);
        assert_eq!(d.brief, ["Do a thing."]);
        assert!(d.description.join(" ").contains("Longer `x` text."));
        let p: Vec<(&str, &str, String)> = d.params.iter().map(|i| (i.name.as_str(), i.kind.as_str(), i.lines.join(" "))).collect();
        assert_eq!(p, [("x", "int", "The value.".to_string()), ("n", "int, optional", "Count.".to_string())]);
        assert_eq!((d.returns[0].kind.as_str(), d.returns[0].lines.join(" ").as_str()), ("float", "The result."));
        assert!(d.examples[0].contains("```python\n>>> m.f(1)\n2.0\n```"), "{:?}", d.examples);
    }

    // numpydoc's layout (nested `dl`, `classifier` spans), written for this test.
    const NUMPYDOC: &str = r##"<dl class="py function"><a class="dashAnchor" name="//apple_ref/Function/m.g"></a>
<dt class="sig" id="m.g"><span class="sig-prename">m.</span><span class="sig-name">g</span>(<em>a</em>, <em>keep=&lt;no value&gt;</em>)</dt>
<dd><p>Average things.</p><dl class="field-list"><dt class="field-odd">Parameters<span class="colon">:</span></dt><dd class="field-odd"><dl>
<dt><strong>a</strong><span class="classifier">array_like</span></dt><dd><p>The numbers.</p></dd>
<dt><strong>keep</strong><span class="classifier">bool, optional</span></dt><dd><p>Keep the axes.</p></dd></dl></dd></dl></dd></dl>"##;

    #[test]
    fn numpydoc_parameters_keep_their_type_and_text_and_the_signature_stays_python() {
        let mut ctx = Ctx::default();
        let d = entry(NUMPYDOC, Some("//apple_ref/Function/m.g"), &mut ctx);
        let names: Vec<&str> = d.params.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["a", "keep"]);
        assert!(d.params.iter().all(|p| !p.kind.is_empty() && !p.lines.is_empty()));
        assert_ne!(d.language, "cpp");
    }

    #[test]
    fn broken_markup_and_entities_still_parse() {
        let h = parse("<p>a &lt;b&gt; &#x41;&#66; <b>bold<p>next <img src=x/y.png> &unknown; <a href='q'>t</a>");
        let mut ctx = Ctx::default();
        let lines = Writer { h: &h, ctx: &mut ctx }.block(0);
        let text = lines.join("\n");
        assert!(text.contains("a \\<b> AB **bold**") && text.contains("next [figure: y.png] &unknown; t"), "{text}");
    }
}
