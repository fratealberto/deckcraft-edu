//! # markup — the inline format marks the format bar writes and the parser reads (P5.6, D-069)
//!
//! ## What it does
//! - [`apply`] formats a selection of Markdown source: bold `**…**`, italic `*…*`, strike `~~…~~`,
//!   code `` `…` ``, underline `<u>…</u>`, highlight `<mark>…</mark>`, colour and font as
//!   `<span style="color: accent1; font-family: 'Fira Code'">…</span>`, or clears them. A mark
//!   already round the selection is removed instead (a toggle), and a span's property is replaced,
//!   so spans never pile up. A selection over several lines is formatted line by line, after each
//!   line's list, quote or heading marker, since inline marks cannot cross a line.
//! - [`html`] reads one inline HTML tag of those kinds for [`crate::parse`].
//!
//! Inline HTML is plain CommonMark, so the source still reads in other Markdown viewers (which
//! show underline, highlight and colours too); colours name the deck's theme slots (`accent1`…),
//! so they follow the deck's theme, or are `#rrggbb`.
//!
//! ## Libraries used and why
//! None: string work on byte ranges.
//!
//! ## Rust concepts used here
//! - `Range<usize>` byte ranges into a `&str`; every range is moved to a char boundary first, as
//!   slicing a `str` in the middle of a UTF-8 character panics.

use std::ops::Range;

use edu_core::fallback::Rgb;

/// A colour: a slot of the deck's theme ([`SLOTS`]) or a fixed one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Paint {
    Slot(u8),
    Rgb(Rgb),
}

/// The theme slots by name, in DrawingML order (as `edu_core::settings::Context::colors`).
pub const SLOTS: [&str; 12] =
    ["text1", "background1", "text2", "background2", "accent1", "accent2", "accent3", "accent4", "accent5", "accent6", "hyperlink", "followed"];

/// A colour value of a `style` attribute: a slot name, `#rrggbb` or `#rgb`.
pub fn paint(value: &str) -> Option<Paint> {
    let v = value.trim().to_ascii_lowercase();
    if let Some(hex) = v.strip_prefix('#') {
        let digit = |i: usize| u8::from_str_radix(hex.get(i..i + 1)?, 16).ok();
        return match hex.len() {
            6 => {
                let byte = |i: usize| u8::from_str_radix(hex.get(i..i + 2)?, 16).ok();
                Some(Paint::Rgb([byte(0)?, byte(2)?, byte(4)?]))
            }
            3 => Some(Paint::Rgb([digit(0)? * 17, digit(1)? * 17, digit(2)? * 17])),
            _ => None,
        };
    }
    SLOTS.iter().position(|s| *s == v).and_then(|i| u8::try_from(i).ok()).map(Paint::Slot)
}

/// What an opening tag changes.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Change {
    pub underline: bool,
    pub mark: bool,
    pub color: Option<Paint>,
    pub font: Option<String>,
}

/// One inline HTML tag the parser understands.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Html {
    Open(&'static str, Change),
    Close(&'static str),
}

/// The tag names read, as they are matched on close.
fn known(name: &str) -> Option<&'static str> {
    ["u", "ins", "mark", "span"].into_iter().find(|n| n.eq_ignore_ascii_case(name))
}

/// `tag` (one `<…>` of inline HTML) as a change of style; `None` for any other tag.
pub(crate) fn html(tag: &str) -> Option<Html> {
    let inner = tag.trim().strip_prefix('<')?.strip_suffix('>')?;
    if let Some(name) = inner.strip_prefix('/') {
        return known(name.trim()).map(Html::Close);
    }
    let inner = inner.trim_end_matches('/');
    let name_end = inner.find(|c: char| c.is_whitespace()).unwrap_or(inner.len());
    let name = known(&inner[..name_end])?;
    let mut change = Change::default();
    match name {
        "u" | "ins" => change.underline = true,
        "mark" => change.mark = true,
        _ => {
            for (key, value) in style_pairs(&inner[name_end..]) {
                match key.as_str() {
                    "color" => change.color = paint(&value),
                    "font-family" => change.font = first_family(&value),
                    _ => {}
                }
            }
        }
    }
    Some(Html::Open(name, change))
}

/// The `key: value` pairs of the `style` attribute in `attrs` (keys lower-cased).
fn style_pairs(attrs: &str) -> Vec<(String, String)> {
    let Some(at) = attrs.find("style") else { return Vec::new() };
    let rest = attrs[at + 5..].trim_start();
    let Some(rest) = rest.strip_prefix('=') else { return Vec::new() };
    let rest = rest.trim_start();
    let Some(quote) = rest.chars().next().filter(|c| *c == '"' || *c == '\'') else { return Vec::new() };
    let body = &rest[1..];
    let body = &body[..body.find(quote).unwrap_or(body.len())];
    body.split(';')
        .filter_map(|pair| {
            let (k, v) = pair.split_once(':')?;
            Some((k.trim().to_ascii_lowercase(), v.trim().to_string()))
        })
        .filter(|(k, v)| !k.is_empty() && !v.is_empty())
        .collect()
}

/// The first family of a `font-family` list, without quotes.
fn first_family(value: &str) -> Option<String> {
    let first = value.split(',').next()?.trim().trim_matches(|c| c == '"' || c == '\'').trim();
    (!first.is_empty()).then(|| first.to_string())
}

/// A format the bar applies to a selection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Format {
    Bold,
    Italic,
    Underline,
    Strike,
    Code,
    Highlight,
    /// A slot name or `#rrggbb`; empty removes the colour.
    Color(String),
    /// A font family; empty removes it.
    Font(String),
    /// Removes the marks round and inside the selection.
    Clear,
}

/// `text` with `selection` (bytes) formatted as `format`, and the range of the formatted text
/// (without its marks) to select afterwards. Nothing changes for an empty selection.
pub fn apply(text: &str, selection: Range<usize>, format: &Format) -> (String, Range<usize>) {
    let selection = boundary(text, selection.start)..boundary(text, selection.end);
    let segments = segments(text, selection.clone());
    if segments.is_empty() {
        return (text.to_string(), selection);
    }
    let mut out = text.to_string();
    // Last line first, so the earlier lines' offsets still hold; then shift the end by the
    // growth of the lines before the last.
    let mut ranges = Vec::with_capacity(segments.len());
    let mut growth = Vec::with_capacity(segments.len());
    for seg in segments.iter().rev() {
        let before = out.len();
        ranges.push(one(&mut out, seg.clone(), format));
        growth.push(out.len() as isize - before as isize);
    }
    let first = ranges.last().map_or(0, |r| r.start);
    let others: isize = growth.iter().skip(1).sum();
    let end = ranges.first().map_or(first, |r| r.end).saturating_add_signed(others);
    (out, first..end.max(first))
}

/// `at` moved back to a char boundary of `text`.
fn boundary(text: &str, at: usize) -> usize {
    let mut at = at.min(text.len());
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    at
}

/// The parts of `selection` to format, one per line: without the line's block marker (when the
/// selection takes it in) and surrounding spaces; empty parts are left out.
fn segments(text: &str, selection: Range<usize>) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    let mut line_start = text[..selection.start].rfind('\n').map_or(0, |i| i + 1);
    while line_start <= selection.end && line_start < text.len() {
        let line_end = text[line_start..].find('\n').map_or(text.len(), |i| line_start + i);
        let body = line_start + block_marker(&text[line_start..line_end]);
        let a = selection.start.max(body);
        let b = selection.end.min(line_end);
        if a < b {
            let piece = &text[a..b];
            let lead = piece.len() - piece.trim_start().len();
            let trail = piece.len() - piece.trim_end().len();
            if a + lead < b - trail {
                out.push(a + lead..b - trail);
            }
        }
        line_start = line_end + 1;
    }
    out
}

/// The length of a line's block marker: indent, `#`s, `>`s, a list bullet or number, a task box.
fn block_marker(line: &str) -> usize {
    let mut rest = line.trim_start();
    loop {
        let before = rest.len();
        if let Some(r) = rest.strip_prefix('>') {
            rest = r.trim_start();
        }
        let hashes = rest.len() - rest.trim_start_matches('#').len();
        if (1..=6).contains(&hashes) && rest[hashes..].starts_with(' ') {
            rest = rest[hashes..].trim_start();
        }
        for bullet in ["- ", "* ", "+ "] {
            if let Some(r) = rest.strip_prefix(bullet) {
                rest = r.trim_start();
            }
        }
        let digits = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        if digits > 0 && (rest[digits..].starts_with(". ") || rest[digits..].starts_with(") ")) {
            rest = rest[digits + 2..].trim_start();
        }
        for task in ["[ ] ", "[x] ", "[X] "] {
            if let Some(r) = rest.strip_prefix(task) {
                rest = r;
            }
        }
        if rest.len() == before {
            return line.len() - rest.len();
        }
    }
}

/// Format one line's part `seg` of `out`; returns the part's new range.
fn one(out: &mut String, seg: Range<usize>, format: &Format) -> Range<usize> {
    match format {
        Format::Bold => run(out, seg, '*', 2),
        Format::Italic => run(out, seg, '*', 1),
        Format::Strike => run(out, seg, '~', 2),
        Format::Code => run(out, seg, '`', 1),
        Format::Underline => tag(out, seg, "<u>", "</u>"),
        Format::Highlight => tag(out, seg, "<mark>", "</mark>"),
        Format::Color(v) => span(out, seg, "color", v),
        Format::Font(v) => {
            let v = if v.contains(' ') { format!("'{v}'") } else { v.clone() };
            span(out, seg, "font-family", &v)
        }
        Format::Clear => clear(out, seg),
    }
}

/// How many `c` end `s`.
fn trailing(s: &str, c: char) -> usize {
    s.len() - s.trim_end_matches(c).len()
}

/// How many `c` start `s`.
fn leading(s: &str, c: char) -> usize {
    s.len() - s.trim_start_matches(c).len()
}

/// Toggle a run of `k` marker characters `c` round `seg` (`*` counts as both bold and italic:
/// three stars are both).
fn run(out: &mut String, seg: Range<usize>, c: char, k: usize) -> Range<usize> {
    // Marks selected with the text count as round it.
    let inside = leading(&out[seg.clone()], c).min(trailing(&out[seg.clone()], c));
    let seg = if inside * 2 < seg.len() { seg.start + inside..seg.end - inside } else { seg };
    let n = trailing(&out[..seg.start], c).min(leading(&out[seg.end..], c));
    let has = match (c, k) {
        ('*', 1) => n % 2 == 1,
        _ => n >= k,
    };
    let marks = c.to_string().repeat(k);
    if has {
        out.replace_range(seg.end..seg.end + k, "");
        out.replace_range(seg.start - k..seg.start, "");
        seg.start - k..seg.end - k
    } else {
        out.insert_str(seg.end, &marks);
        out.insert_str(seg.start, &marks);
        seg.start + k..seg.end + k
    }
}

/// Toggle the tags `open`…`close` round `seg`.
fn tag(out: &mut String, seg: Range<usize>, open: &str, close: &str) -> Range<usize> {
    let s = &out[seg.clone()];
    let seg = if s.len() > open.len() + close.len() && s.starts_with(open) && s.ends_with(close) {
        seg.start + open.len()..seg.end - close.len()
    } else {
        seg
    };
    if out[..seg.start].ends_with(open) && out[seg.end..].starts_with(close) {
        out.replace_range(seg.end..seg.end + close.len(), "");
        out.replace_range(seg.start - open.len()..seg.start, "");
        seg.start - open.len()..seg.end - open.len()
    } else {
        out.insert_str(seg.end, close);
        out.insert_str(seg.start, open);
        seg.start + open.len()..seg.end + open.len()
    }
}

/// The `<span …>` that ends right at `at` in `out`, as its range.
fn span_before(out: &str, at: usize) -> Option<Range<usize>> {
    let head = &out[..at];
    let start = head.rfind("<span")?;
    let open = &head[start..];
    (open.ends_with('>') && open.matches('>').count() == 1).then_some(start..at)
}

/// Set the style property `key` of the span round `seg` to `value` (an empty value or the value
/// it has removes it; a span left with no style goes), or wrap `seg` in a new span.
fn span(out: &mut String, seg: Range<usize>, key: &str, value: &str) -> Range<usize> {
    const CLOSE: &str = "</span>";
    // A span selected with its text counts as round it.
    let seg = {
        let s = &out[seg.clone()];
        match s.find('>') {
            Some(gt) if s.starts_with("<span") && s.ends_with(CLOSE) && gt < s.len() - CLOSE.len() => seg.start + gt + 1..seg.end - CLOSE.len(),
            _ => seg,
        }
    };
    let around = span_before(out, seg.start).filter(|_| out[seg.end..].starts_with(CLOSE));
    let mut pairs = around.clone().map(|r| style_pairs(&out[r])).unwrap_or_default();
    let had = pairs.iter().position(|(k, _)| k == key);
    let same = had.is_some_and(|i| pairs[i].1.trim_matches('\'').eq_ignore_ascii_case(value.trim_matches('\'')));
    match had {
        Some(i) if value.is_empty() || same => {
            pairs.remove(i);
        }
        Some(i) => pairs[i].1 = value.to_string(),
        None if value.is_empty() => {}
        None => pairs.push((key.to_string(), value.to_string())),
    }
    let style = pairs.iter().map(|(k, v)| format!("{k}: {v}")).collect::<Vec<_>>().join("; ");
    let open = if style.is_empty() { String::new() } else { format!("<span style=\"{style}\">") };
    let close = if style.is_empty() { "" } else { CLOSE };
    match around {
        Some(r) => {
            out.replace_range(seg.end..seg.end + CLOSE.len(), close);
            out.replace_range(r.clone(), &open);
            let start = r.start + open.len();
            start..start + seg.len()
        }
        None if style.is_empty() => seg,
        None => {
            out.insert_str(seg.end, close);
            out.insert_str(seg.start, &open);
            seg.start + open.len()..seg.end + open.len()
        }
    }
}

/// Remove the marks round `seg` (in pairs) and every mark inside it.
fn clear(out: &mut String, seg: Range<usize>) -> Range<usize> {
    let mut seg = seg;
    // Widen over marks that close round the part.
    loop {
        let (head, tail) = (&out[..seg.start], &out[seg.end..]);
        let pair = ["**", "*", "~~", "`"]
            .into_iter()
            .find(|m| head.ends_with(m) && tail.starts_with(m))
            .map(|m| (m.len(), m.len()))
            .or_else(|| {
                [("<u>", "</u>"), ("<ins>", "</ins>"), ("<mark>", "</mark>")]
                    .into_iter()
                    .find(|(o, c)| head.ends_with(o) && tail.starts_with(c))
                    .map(|(o, c)| (o.len(), c.len()))
            })
            .or_else(|| span_before(out, seg.start).filter(|_| tail.starts_with("</span>")).map(|r| (r.len(), "</span>".len())));
        let Some((before, after)) = pair else { break };
        seg = seg.start - before..seg.end + after;
    }
    let mut inner = String::with_capacity(seg.len());
    let mut rest = &out[seg.clone()];
    while let Some(c) = rest.chars().next() {
        if c == '<'
            && let Some(gt) = rest.find('>')
            && html(&rest[..=gt]).is_some()
        {
            rest = &rest[gt + 1..];
            continue;
        }
        if !matches!(c, '*' | '~' | '`') {
            inner.push(c);
        }
        rest = &rest[c.len_utf8()..];
    }
    out.replace_range(seg.clone(), &inner);
    seg.start..seg.start + inner.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Apply `format` to the first occurrence of `what` in `text`.
    fn on(text: &str, what: &str, format: Format) -> (String, String) {
        let at = text.find(what).unwrap();
        let (out, r) = apply(text, at..at + what.len(), &format);
        let selected = out[r].to_string();
        (out, selected)
    }

    #[test]
    fn marks_toggle_and_keep_the_text_selected() {
        let (once, sel) = on("a word here", "word", Format::Bold);
        assert_eq!((once.as_str(), sel.as_str()), ("a **word** here", "word"));
        let (twice, _) = on(&once, "word", Format::Bold);
        assert_eq!(twice, "a word here");
        let (both, _) = on(&once, "word", Format::Italic);
        assert_eq!(both, "a ***word*** here");
        let (bold_only, _) = on(&both, "word", Format::Italic);
        assert_eq!(bold_only, once);
        // Selecting the marks too still toggles them off.
        let (off, _) = on(&once, "**word**", Format::Bold);
        assert_eq!(off, "a word here");
        let (u, _) = on("x y", "y", Format::Underline);
        assert_eq!(on(&u, "y", Format::Underline).0, "x y");
    }

    #[test]
    fn colours_and_fonts_share_one_span_and_the_parser_reads_it() {
        let (red, _) = on("say hello", "hello", Format::Color("accent2".into()));
        assert_eq!(red, "say <span style=\"color: accent2\">hello</span>");
        let (both, _) = on(&red, "hello", Format::Font("Fira Code".into()));
        assert_eq!(both.matches("<span").count(), 1, "{both}");
        let (blue, _) = on(&both, "hello", Format::Color("#0000ff".into()));
        assert!(blue.contains("color: #0000ff") && !blue.contains("accent2"), "{blue}");
        let doc = crate::parse::parse(&blue);
        let crate::parse::Block::Para(runs) = &doc.blocks[0] else { panic!("{:?}", doc.blocks) };
        let hello = runs.iter().find(|r| r.text == "hello").unwrap();
        assert_eq!(hello.style.color, Some(Paint::Rgb([0, 0, 255])));
        assert_eq!(hello.style.font.map(|i| doc.fonts[usize::from(i)].as_str()), Some("Fira Code"));
        assert!(runs.iter().any(|r| r.text == "say " && r.style.color.is_none()));
        // Removing both properties removes the span.
        let (plain, _) = on(&blue, "hello", Format::Color(String::new()));
        let (plain, _) = on(&plain, "hello", Format::Font(String::new()));
        assert_eq!(plain, "say hello");
    }

    #[test]
    fn lines_are_formatted_after_their_list_markers_and_clear_undoes_it() {
        let text = "- one\n- two\n\nthree";
        let (out, _) = apply(text, 0..text.len(), &Format::Highlight);
        assert_eq!(out, "- <mark>one</mark>\n- <mark>two</mark>\n\n<mark>three</mark>");
        let doc = crate::parse::parse(&out);
        assert!(matches!(&doc.blocks[0], crate::parse::Block::List { items, .. } if items.len() == 2));
        let (bold, _) = apply(&out, 0..out.len(), &Format::Bold);
        let (clear, _) = apply(&bold, 0..bold.len(), &Format::Clear);
        assert_eq!(clear, text);
    }

    #[test]
    fn a_selection_inside_a_multibyte_character_does_not_panic() {
        let text = "città è qui";
        for a in 0..text.len() {
            for b in a..=text.len() {
                for f in [Format::Bold, Format::Underline, Format::Color("accent1".into()), Format::Clear] {
                    let _ = apply(text, a..b, &f);
                }
            }
        }
    }
}
