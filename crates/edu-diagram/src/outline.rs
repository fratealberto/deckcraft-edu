//! # outline — an SVG's text as glyph outlines (D-029, D-048)
//!
//! ## What it does
//! DeckCraft's SVG renderer draws no `<text>`, and a viewer may lack the renderer's fonts, so
//! [`outline_text`] replaces every `<text>` element of a rendered diagram with filled paths of its
//! glyphs, set with the same font choice as slide text. Font, size, weight, style, fill and
//! `text-anchor` come from the element and its ancestors: presentation attributes, then the
//! `<style>` sheet's rules (simple selectors: `tag`, `.class`, `#id`, descendants), then inline
//! `style`. `<tspan>` runs keep their `x`, `y`, `dx`, `dy`. Anything else of the SVG is kept as it
//! is, byte for byte.
//!
//! ## Libraries used and why
//! `roxmltree` (MIT OR Apache-2.0, already in the graph through craft-svg) to read the tree with
//! the byte range of each element, so replacements are spliced into the original text;
//! `deckcraft-fonts` + `edu_core::fallback::glyphs` for outlines.
//!
//! ## Rust concepts used here
//! - `roxmltree::Node` borrows from the parsed document: the replacements are computed first,
//!   then applied from the end of the text backwards, so earlier byte ranges stay valid.

use std::collections::HashMap;
use std::fmt::Write as _;

use deckcraft_fonts::FontDb;
use edu_core::fallback::glyphs;
use roxmltree::{Document, Node, ParsingOptions};

/// Properties `<text>` inherits, by name.
const PROPS: [&str; 6] = ["font-size", "font-family", "font-weight", "font-style", "fill", "text-anchor"];
/// Most `<text>` elements outlined; the rest are left as they are.
const MAX_TEXTS: usize = 5000;

/// One CSS rule: its selectors (each a list of compounds, outermost first) and declarations.
struct Rule {
    selectors: Vec<Vec<Compound>>,
    decls: Vec<(String, String)>,
}

/// `tag.class#id` (any part may be absent).
#[derive(Default)]
struct Compound {
    tag: Option<String>,
    id: Option<String>,
    classes: Vec<String>,
}

/// `svg` with its text drawn as paths; an SVG that can't be read is returned unchanged.
pub fn outline_text(svg: &str) -> String {
    let options = ParsingOptions { allow_dtd: false, nodes_limit: 1_000_000, ..ParsingOptions::default() };
    let Ok(doc) = Document::parse_with_options(svg, options) else { return svg.to_string() };
    let sheet: Vec<Rule> = doc.descendants().filter(|n| n.has_tag_name("style")).flat_map(|n| parse_css(&text_of(n))).collect();
    let mut edits: Vec<(std::ops::Range<usize>, String)> = Vec::new();
    for node in doc.descendants().filter(|n| n.is_element() && n.tag_name().name() == "text").take(MAX_TEXTS) {
        if node.ancestors().any(|a| matches!(a.tag_name().name(), "defs" | "clipPath" | "mask" | "symbol" | "pattern")) {
            continue;
        }
        edits.push((node.range(), draw_text(node, &sheet)));
    }
    let mut out = svg.to_string();
    for (range, with) in edits.into_iter().rev() {
        if out.is_char_boundary(range.start) && out.is_char_boundary(range.end) && range.end <= out.len() {
            out.replace_range(range, &with);
        }
    }
    out
}

/// The text content of `node`'s direct text children.
fn text_of(node: Node) -> String {
    node.children().filter(|c| c.is_text()).filter_map(|c| c.text()).collect()
}

/// Rules of a style sheet; at-rules (`@keyframes`, `@media`…) are skipped.
fn parse_css(css: &str) -> Vec<Rule> {
    let mut rules = Vec::new();
    let mut rest = css;
    while let Some(open) = rest.find('{') {
        let head = rest[..open].trim();
        if head.starts_with('@') {
            // Skip the at-rule's block, nested braces included.
            let mut depth = 0usize;
            let mut end = rest.len();
            for (i, c) in rest[open..].char_indices() {
                match c {
                    '{' => depth += 1,
                    '}' => {
                        depth = depth.saturating_sub(1);
                        if depth == 0 {
                            end = open + i + 1;
                            break;
                        }
                    }
                    _ => {}
                }
            }
            rest = &rest[end..];
            continue;
        }
        let Some(close) = rest[open..].find('}') else { break };
        let body = &rest[open + 1..open + close];
        let decls = parse_decls(body);
        let selectors = head.split(',').filter_map(parse_selector).collect::<Vec<_>>();
        if !selectors.is_empty() && decls.iter().any(|(k, _)| PROPS.contains(&k.as_str())) {
            rules.push(Rule { selectors, decls });
        }
        rest = &rest[open + close + 1..];
    }
    rules
}

fn parse_decls(body: &str) -> Vec<(String, String)> {
    body.split(';')
        .filter_map(|d| d.split_once(':'))
        .map(|(k, v)| (k.trim().to_ascii_lowercase(), v.trim().trim_end_matches("!important").trim().to_string()))
        .collect()
}

/// A selector of descendant compounds; `None` for anything else (`>`, `+`, `:hover`, `[a]`…).
fn parse_selector(s: &str) -> Option<Vec<Compound>> {
    let s = s.trim();
    if s.is_empty() || s.contains(['>', '+', '~', ':', '[', '*']) {
        return None;
    }
    s.split_whitespace()
        .map(|part| {
            let mut c = Compound::default();
            let mut token = String::new();
            let mut kind = 't';
            let flush = |kind: char, token: &mut String, c: &mut Compound| {
                if !token.is_empty() {
                    let t = std::mem::take(token);
                    match kind {
                        '.' => c.classes.push(t),
                        '#' => c.id = Some(t),
                        _ => c.tag = Some(t),
                    }
                }
            };
            for ch in part.chars() {
                if ch == '.' || ch == '#' {
                    flush(kind, &mut token, &mut c);
                    kind = ch;
                } else {
                    token.push(ch);
                }
            }
            flush(kind, &mut token, &mut c);
            Some(c)
        })
        .collect()
}

fn matches_compound(c: &Compound, n: Node) -> bool {
    if c.tag.as_deref().is_some_and(|t| t != n.tag_name().name()) {
        return false;
    }
    if c.id.as_deref().is_some_and(|id| n.attribute("id") != Some(id)) {
        return false;
    }
    let classes: Vec<&str> = n.attribute("class").unwrap_or("").split_whitespace().collect();
    c.classes.iter().all(|k| classes.contains(&k.as_str()))
}

/// Whether `sel` (outermost compound first) matches `n`.
fn matches(sel: &[Compound], n: Node) -> bool {
    let Some((last, outer)) = sel.split_last() else { return false };
    if !matches_compound(last, n) {
        return false;
    }
    let mut want = outer.iter().rev();
    let mut next = want.next();
    for a in n.ancestors().skip(1).filter(Node::is_element) {
        match next {
            None => break,
            Some(c) if matches_compound(c, a) => next = want.next(),
            Some(_) => {}
        }
    }
    next.is_none()
}

/// The inherited properties of `n`: its parent's, then its attributes, sheet rules and style.
fn props(n: Node, sheet: &[Rule]) -> HashMap<&'static str, String> {
    let mut out = n.parent_element().map(|p| props(p, sheet)).unwrap_or_default();
    for name in PROPS {
        if let Some(v) = n.attribute(name) {
            out.insert(name, v.to_string());
        }
    }
    for rule in sheet {
        if rule.selectors.iter().any(|s| matches(s, n)) {
            for (k, v) in &rule.decls {
                if let Some(name) = PROPS.iter().find(|p| **p == k.as_str()) {
                    out.insert(name, v.clone());
                }
            }
        }
    }
    for (k, v) in parse_decls(n.attribute("style").unwrap_or("")) {
        if let Some(name) = PROPS.iter().find(|p| **p == k.as_str()) {
            out.insert(name, v);
        }
    }
    out
}

/// A length in user units (px); `em` is relative to `size`.
fn length(v: &str, size: f64) -> Option<f64> {
    let v = v.split([',', ' ']).find(|s| !s.is_empty())?.trim();
    let (num, k) = if let Some(n) = v.strip_suffix("em") {
        (n, size)
    } else if let Some(n) = v.strip_suffix("px") {
        (n, 1.0)
    } else if let Some(n) = v.strip_suffix("pt") {
        (n, 4.0 / 3.0)
    } else {
        (v, 1.0)
    };
    num.trim().parse::<f64>().ok().filter(|x| x.is_finite()).map(|x| x * k)
}

/// The family to look up for a CSS `font-family` list (its first entry; generic names mapped).
fn family(list: &str) -> String {
    let first = list.split(',').next().unwrap_or("").trim().trim_matches(['"', '\'']).to_string();
    match first.to_ascii_lowercase().as_str() {
        "" | "sans-serif" | "system-ui" => "Arial".into(),
        "serif" | "times" => "Times New Roman".into(),
        "monospace" => "Courier New".into(),
        _ => first,
    }
}

/// A fill safe to copy into an attribute.
fn fill(v: Option<&String>) -> String {
    match v.map(|s| s.trim()) {
        Some(s) if !s.is_empty() && s.len() < 64 && s.chars().all(|c| c.is_ascii_alphanumeric() || "#(),.% ".contains(c)) => s.to_string(),
        _ => "#000".into(),
    }
}

/// A run of text with its properties and explicit position.
struct Piece {
    text: String,
    props: HashMap<&'static str, String>,
    x: Option<f64>,
    y: Option<f64>,
    dx: f64,
    dy: f64,
}

/// Runs of white space as one space; spaces at the ends are kept, since words may sit in
/// separate `<tspan>`s (`<tspan>SVG</tspan><tspan> picture</tspan>`).
fn collapse(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for c in raw.chars() {
        if c.is_whitespace() {
            if !out.ends_with(' ') {
                out.push(' ');
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn collect(n: Node, sheet: &[Rule], preserve: bool, out: &mut Vec<Piece>) {
    let p = props(n, sheet);
    let size = p.get("font-size").and_then(|v| length(v, 16.0)).unwrap_or(16.0);
    let mut first = true;
    for child in n.children() {
        if child.is_text() {
            let raw = child.text().unwrap_or("");
            let text = if preserve { raw.replace(['\n', '\t'], " ") } else { collapse(raw) };
            if text.is_empty() {
                continue;
            }
            let at = |name: &str| if first { n.attribute(name).and_then(|v| length(v, size)) } else { None };
            out.push(Piece { text, props: p.clone(), x: at("x"), y: at("y"), dx: at("dx").unwrap_or(0.0), dy: at("dy").unwrap_or(0.0) });
            first = false;
        } else if child.is_element() && child.tag_name().name() == "tspan" {
            let before = out.len();
            collect(child, sheet, preserve, out);
            // A tspan's own position applies even when its text sits in a nested tspan.
            let csize = props(child, sheet).get("font-size").and_then(|v| length(v, 16.0)).unwrap_or(size);
            if let Some(firstp) = out.get_mut(before) {
                let pos = |name: &str| child.attribute(name).and_then(|v| length(v, csize));
                if firstp.x.is_none() {
                    firstp.x = pos("x");
                }
                if firstp.y.is_none() {
                    firstp.y = pos("y");
                }
                firstp.dx += pos("dx").unwrap_or(0.0);
                firstp.dy += pos("dy").unwrap_or(0.0);
            } else if let Some(y) = child.attribute("dy").and_then(|v| length(v, csize)) {
                // An empty tspan still moves the pen (a blank line).
                out.push(Piece { text: String::new(), props: p.clone(), x: None, y: None, dx: 0.0, dy: y });
            }
            first = false;
        }
    }
}

/// The paths replacing `<text>` node `n`.
fn draw_text(n: Node, sheet: &[Rule]) -> String {
    let preserve = n.attribute(("http://www.w3.org/XML/1998/namespace", "space")) == Some("preserve");
    let mut pieces = Vec::new();
    // The text element's own position is the starting pen.
    let p0 = props(n, sheet);
    let size0 = p0.get("font-size").and_then(|v| length(v, 16.0)).unwrap_or(16.0);
    let (mut x, mut y) =
        (n.attribute("x").and_then(|v| length(v, size0)).unwrap_or(0.0), n.attribute("y").and_then(|v| length(v, size0)).unwrap_or(0.0));
    collect(n, sheet, preserve, &mut pieces);
    if !preserve {
        if let Some(p) = pieces.iter_mut().find(|p| !p.text.is_empty()) {
            p.text = p.text.trim_start().to_string();
        }
        if let Some(p) = pieces.iter_mut().rev().find(|p| !p.text.is_empty()) {
            p.text = p.text.trim_end().to_string();
        }
    }
    let db = FontDb::global();
    // Chunks start where a piece sets its own x; each is anchored as a whole.
    let mut out = String::from("<g>");
    let mut chunk: Vec<(f64, f64, &Piece, f64)> = Vec::new();
    let flush = |chunk: &mut Vec<(f64, f64, &Piece, f64)>, out: &mut String| {
        let Some(first) = chunk.first() else { return };
        let width: f64 = chunk.iter().map(|c| c.3).sum();
        let shift = match first.2.props.get("text-anchor").map(|s| s.trim()) {
            Some("middle") => -width / 2.0,
            Some("end") => -width,
            _ => 0.0,
        };
        for (px, py, piece, _) in chunk.drain(..) {
            let size = piece.props.get("font-size").and_then(|v| length(v, 16.0)).unwrap_or(16.0);
            let weight = piece.props.get("font-weight").map(|w| w.trim().to_ascii_lowercase()).unwrap_or_default();
            let bold = weight == "bold" || weight == "bolder" || weight.parse::<u32>().is_ok_and(|w| w >= 600);
            let italic = piece.props.get("font-style").is_some_and(|s| s.contains("italic") || s.contains("oblique"));
            let style = match (bold, italic) {
                (false, false) => "Regular",
                (true, false) => "Bold",
                (false, true) => "Italic",
                (true, true) => "Bold Italic",
            };
            let face = db.document_face(&family(piece.props.get("font-family").map_or("", String::as_str)), style);
            let (path, _) = glyphs(&face, size, &piece.text, px + shift, py);
            if !path.elements().is_empty() {
                let _ = write!(out, "<path style=\"fill:{};stroke:none\" d=\"{}\"/>", fill(piece.props.get("fill")), path.to_svg());
            }
        }
    };
    for piece in &pieces {
        if piece.x.is_some() {
            flush(&mut chunk, &mut out);
        }
        x = piece.x.unwrap_or(x) + piece.dx;
        y = piece.y.unwrap_or(y) + piece.dy;
        let size = piece.props.get("font-size").and_then(|v| length(v, 16.0)).unwrap_or(16.0);
        let weight = piece.props.get("font-weight").map(|w| w.trim().to_ascii_lowercase()).unwrap_or_default();
        let bold = weight == "bold" || weight.parse::<u32>().is_ok_and(|w| w >= 600);
        let face = db.document_face(&family(piece.props.get("font-family").map_or("", String::as_str)), if bold { "Bold" } else { "Regular" });
        let width = glyphs(&face, size, &piece.text, 0.0, 0.0).1;
        chunk.push((x, y, piece, width));
        x += width;
    }
    flush(&mut chunk, &mut out);
    out.push_str("</g>");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn graphviz_text_becomes_paths_centred_on_its_x() {
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="50"><g><text text-anchor="middle" x="50" y="30" font-family="Times,serif" font-size="14.00" fill="red">node</text></g></svg>"#;
        let out = outline_text(svg);
        assert!(!out.contains("<text"), "{out}");
        assert!(out.contains("<path style=\"fill:red;stroke:none\""));
        // Centred: the first glyph starts left of x = 50.
        let d = out.split("d=\"M").nth(1).unwrap();
        let x: f64 = d.split([' ', ',']).next().unwrap().parse().unwrap();
        assert!(x < 50.0 && x > 20.0, "{x}");
    }

    #[test]
    fn mermaid_tspans_take_their_style_from_the_sheet() {
        let svg = r#"<svg id="c" xmlns="http://www.w3.org/2000/svg" width="100" height="50"><style>#c{font-family:"trebuchet ms",arial;font-size:16px;fill:#333;}@keyframes k{from{x:0;}}#c .node .label text{text-anchor:middle;}</style><g class="node"><g class="label" transform="translate(50,20)"><text y="-10.1"><tspan x="0" y="-0.1em" dy="1.1em"><tspan font-weight="normal">Two</tspan><tspan> words</tspan></tspan></text></g></g></svg>"#;
        let out = outline_text(svg);
        assert!(!out.contains("<text") && out.contains("fill:#333;stroke:none"), "{out}");
        assert!(out.contains("transform=\"translate(50,20)\""), "everything else is kept");
        let d = out.split("d=\"M").nth(1).unwrap();
        let x: f64 = d.split([' ', ',']).next().unwrap().parse().unwrap();
        assert!(x < 0.0, "centred on x = 0: {x}");
    }

    #[test]
    fn a_space_between_word_tspans_is_kept() {
        // The x where the last word's outline starts.
        let last_x = |inner: &str| {
            let svg = format!(r#"<svg xmlns="http://www.w3.org/2000/svg"><text x="0" y="20"><tspan>Word</tspan>{inner}</text></svg>"#);
            let out = outline_text(&svg);
            let d = out.rsplit("d=\"M").next().unwrap_or_default().to_string();
            d.split([' ', ',']).next().unwrap_or_default().parse::<f64>().unwrap()
        };
        assert!(last_x("<tspan> next</tspan>") > last_x("<tspan>next</tspan>"));
    }

    #[test]
    fn unreadable_svgs_are_returned_unchanged() {
        for svg in ["not xml", "<svg><text>unclosed</svg>", "<!DOCTYPE svg [<!ENTITY a 'b'>]><svg/>"] {
            assert_eq!(outline_text(svg), svg);
        }
    }
}
