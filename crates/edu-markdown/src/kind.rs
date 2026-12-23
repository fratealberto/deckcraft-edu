//! # kind — the `edu.markdown` payload (FORMATS.md §2, version 1)
//!
//! ## What it does
//! [`MarkdownData`] is the `data` of an `edu.markdown` envelope: the Markdown text, its style and
//! the window it is drawn in. [`fallback`] lays it out at the window's width (text reflows, never
//! stretches) and draws it; [`MarkdownKind`] plugs both into the `edu-core` registry.
//!
//! ## Libraries used and why
//! `serde` for the JSON schema; `edu-core` for the envelope, presets and pictures.
//!
//! ## Rust concepts used here
//! - `#[serde(flatten)] other` keeps keys this version doesn't know (see `edu_code::kind`).
//!
//! ## Upstream touch points
//! None.

use edu_core::Error;
use edu_core::element::Envelope;
use edu_core::fallback::{self, Fallback, Rgb};
use edu_core::registry::ExtensionKind;
use edu_core::settings::{Context, Settings};
use edu_math::Notation;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::layout::{self, Look};
use crate::parse;
use crate::parse::Align;

/// The kind id stored in `EDU_KIND`.
pub const KIND: &str = "edu.markdown";
/// An imported documentation page (D-061): the same payload plus `origin` (kept in `other`).
pub const DOCS_KIND: &str = "edu.docs";
/// The payload schema version this crate writes.
pub const VERSION: u32 = 1;
/// The longest Markdown text accepted, in bytes.
pub const MAX_TEXT: usize = 64 * 1024;
/// Body size in points when the element names none.
pub const DEFAULT_SIZE_PT: f64 = 20.0;
/// Body family without a theme or a `font`.
const DEFAULT_FONT: &str = "Calibri";
/// Accepted font sizes in points.
const SIZE_RANGE: std::ops::RangeInclusive<f64> = 4.0..=200.0;
/// Accepted window sides in points.
pub const VIEW_RANGE: std::ops::RangeInclusive<f64> = 1.0..=10_000.0;
/// Size differences smaller than this, in points, don't count as a resize.
const FIT_TOLERANCE_PT: f64 = 0.5;

/// The `data` of an `edu.markdown` element.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MarkdownData {
    pub text: String,
    #[serde(default, skip_serializing_if = "MarkdownStyle::is_empty")]
    pub style: MarkdownStyle,
    /// The window the text is set in: its width is the column, its height cuts the picture.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view: Option<View>,
    /// Words marked wherever they appear (whole words, case-sensitive).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub highlight: Vec<String>,
    #[serde(flatten)]
    pub other: Map<String, Value>,
}

/// The `style` of an element: unset fields come from the preset, then the deck theme (F8).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MarkdownStyle {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preset: Option<String>,
    /// Text family (headings too); default: the theme's body and heading fonts.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size_pt: Option<f64>,
    /// Highlighter theme of fenced code (`light`, `dark`, `deck`…).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub theme: Option<String>,
    /// Notation of `$…$` and `stem:[…]` formulas: `typst`, `latex` or `asciimath` ([`MATH`]);
    /// unset: `$…$` is Typst (LaTeX when Typst refuses it) and `stem:` is AsciiMath.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub math: Option<String>,
    /// How paragraphs sit in the column: `left`, `center`, `right` or `justify` ([`ALIGN`]).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub align: Option<String>,
    /// The text's colour (`#RRGGBB`); unset: the deck's text colour.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(flatten)]
    pub other: Map<String, Value>,
}

/// The paragraph alignments an element may take, by their `align` name.
pub const ALIGN: &[&str] = &["left", "center", "right", "justify"];

/// `#RRGGBB` as a colour.
pub fn parse_hex(text: &str) -> Option<Rgb> {
    let h = text.strip_prefix('#')?;
    if h.len() != 6 || !h.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let byte = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok();
    Some([byte(0)?, byte(2)?, byte(4)?])
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct View {
    pub width_pt: f64,
    pub height_pt: f64,
    /// How far the text is scrolled up in the window, in points (UX24).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub scroll_pt: f64,
}

fn is_zero(x: &f64) -> bool {
    *x == 0.0
}

impl View {
    /// A window of `w` × `h` points scrolled to the top.
    pub fn new(w: f64, h: f64) -> Self {
        View { width_pt: w, height_pt: h, scroll_pt: 0.0 }
    }
}

impl MarkdownStyle {
    fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// This style with its unset fields taken from its preset in `settings`.
    pub fn resolve(&self, settings: &Settings) -> Result<MarkdownStyle, Error> {
        let Some(name) = &self.preset else { return Ok(self.clone()) };
        let preset: MarkdownStyle = serde_json::from_value(Value::Object(settings.preset(name)?.clone()))
            .map_err(|e| Error::Invalid(format!("style preset `{name}`: {e}")))?;
        Ok(MarkdownStyle {
            preset: self.preset.clone(),
            font: self.font.clone().or(preset.font),
            size_pt: self.size_pt.or(preset.size_pt),
            theme: self.theme.clone().or(preset.theme),
            math: self.math.clone().or(preset.math),
            align: self.align.clone().or(preset.align),
            color: self.color.clone().or(preset.color),
            other: self.other.clone(),
        })
    }
}

impl MarkdownData {
    /// Refuse what [`fallback`] cannot draw well.
    pub fn check(&self) -> Result<(), Error> {
        if self.text.len() > MAX_TEXT {
            return Err(Error::Invalid(format!("the text is longer than {} KiB", MAX_TEXT / 1024)));
        }
        if let Some(size) = self.style.size_pt.filter(|s| !SIZE_RANGE.contains(s)) {
            return Err(Error::Invalid(format!("size {size} pt is outside {}–{} pt", SIZE_RANGE.start(), SIZE_RANGE.end())));
        }
        if let Some(a) = self.style.align.as_deref().filter(|a| !ALIGN.contains(a)) {
            return Err(Error::Invalid(format!("align `{a}` is not one of {}", ALIGN.join(", "))));
        }
        if let Some(c) = self.style.color.as_deref().filter(|c| parse_hex(c).is_none()) {
            return Err(Error::Invalid(format!("color `{c}` is not #RRGGBB")));
        }
        if let Some(v) = self.view
            && (!VIEW_RANGE.contains(&v.width_pt) || !VIEW_RANGE.contains(&v.height_pt))
        {
            return Err(Error::Invalid(format!("the window must be {}–{} pt on each side", VIEW_RANGE.start(), VIEW_RANGE.end())));
        }
        Ok(())
    }
}

/// `a` moved toward `b` by `t` (0–1).
fn mix(a: Rgb, b: Rgb, t: f64) -> Rgb {
    let m = |x: u8, y: u8| (f64::from(x) + (f64::from(y) - f64::from(x)) * t).round().clamp(0.0, 255.0) as u8;
    [m(a[0], b[0]), m(a[1], b[1]), m(a[2], b[2])]
}

/// The formula notations an element may default to, by their `math` name.
pub const MATH: &[(&str, Notation)] = &[("typst", Notation::Typst), ("latex", Notation::Latex), ("asciimath", Notation::AsciiMath)];

/// The notation a `math` name stands for.
pub fn math_notation(name: &str) -> Option<Notation> {
    MATH.iter().find(|(n, _)| *n == name).map(|(_, notation)| *notation)
}

/// Faces and colours of `style` in the deck `cx`.
fn look(style: &MarkdownStyle, cx: &Context) -> Look {
    let [major, minor] = cx.fonts.clone().unwrap_or_default();
    let body = style.font.clone().or(Some(minor).filter(|f| !f.is_empty())).unwrap_or_else(|| DEFAULT_FONT.into());
    let heading = style.font.clone().or(Some(major).filter(|f| !f.is_empty())).unwrap_or_else(|| body.clone());
    let (text, paper, accent, link) = match cx.colors {
        Some(c) => (c[0], c[1], c[4], c[10]),
        None => ([0x20, 0x20, 0x20], [0xff, 0xff, 0xff], [0x2f, 0x6f, 0xc4], [0x05, 0x63, 0xc1]),
    };
    let text = style.color.as_deref().and_then(parse_hex).unwrap_or(text);
    Look {
        family: body,
        heading_family: heading,
        mono: edu_code::kind::DEFAULT_FONT.into(),
        size_pt: style.size_pt.unwrap_or(DEFAULT_SIZE_PT),
        text,
        muted: mix(text, paper, 0.35),
        link,
        accent,
        code_bg: mix(paper, text, 0.06),
        mark: mix(paper, accent, 0.3),
        rule: mix(paper, text, 0.3),
        code_theme: style.theme.clone().unwrap_or_else(|| edu_code::highlight::DEFAULT_THEME.into()),
        deck: cx.colors,
        math: style.math.as_deref().and_then(math_notation),
        align: match style.align.as_deref() {
            Some("center") => Align::Center,
            Some("right") => Align::Right,
            _ => Align::Left,
        },
        justify: style.align.as_deref() == Some("justify"),
    }
}

/// What drawing an element found besides its pictures.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Notes {
    /// Formulas in the text.
    pub formulas: usize,
    /// Formulas shown as their source, with the reason (D-074).
    pub unset: Vec<(String, String)>,
    /// The height the text needs at the window's width.
    pub content_height_pt: f64,
}

/// The pictures of `data` in the deck `cx`, and what drawing found.
pub fn fallback(data: &MarkdownData, cx: &Context) -> Result<(Fallback, Notes), Error> {
    let style = data.style.resolve(&cx.settings)?;
    let data = &MarkdownData { style, ..data.clone() };
    data.check()?;
    let mut doc = parse::parse(&data.text);
    parse::mark(&mut doc, &data.highlight);
    let look = look(&data.style, cx);
    let width = data.view.map(|v| v.width_pt);
    let scroll = data.view.map_or(0.0, |v| v.scroll_pt);
    let drawing = layout::draw(&doc, &look, width, data.view.map(|v| v.height_pt + scroll));
    let content = drawing.height_pt;
    let (svg, w, h) = drawing.svg(data.view.map(|v| v.height_pt), scroll);
    let png = fallback::png(svg.as_bytes(), w.max(h))?;
    let notes = Notes { formulas: doc.formulas, unset: drawing.unset, content_height_pt: content };
    Ok((Fallback { svg: svg.into_bytes(), png, width_pt: w, height_pt: h }, notes))
}

/// The width and height `data` needs, in points: at its window's width, or as wide as its longest
/// line without a window. Nothing is drawn.
pub fn measure(data: &MarkdownData, cx: &Context) -> Result<(f64, f64), Error> {
    let style = data.style.resolve(&cx.settings)?;
    let data = &MarkdownData { style, ..data.clone() };
    data.check()?;
    let look = look(&data.style, cx);
    let d = layout::draw(&parse::parse(&data.text), &look, data.view.map(|v| v.width_pt), Some(-1.0));
    Ok((d.width_pt, d.height_pt))
}

/// The links of `data`'s text and where their pieces are, in points from the top left of the
/// whole text (not scrolled) at its window's width.
pub fn links(data: &MarkdownData, cx: &Context) -> Result<Vec<(String, [f64; 4])>, Error> {
    let style = data.style.resolve(&cx.settings)?;
    let data = &MarkdownData { style, ..data.clone() };
    data.check()?;
    let look = look(&data.style, cx);
    Ok(layout::draw(&parse::parse(&data.text), &look, data.view.map(|v| v.width_pt), None).links)
}

/// The `edu.markdown` kind (or `edu.docs`, the same drawing) for the `edu-core` registry.
pub struct MarkdownKind(pub &'static str);

impl ExtensionKind for MarkdownKind {
    fn kind(&self) -> &'static str {
        self.0
    }
    fn version(&self) -> u32 {
        VERSION
    }
    /// The window takes the shape's size: the text reflows at the new width.
    fn fit(&self, mut envelope: Envelope, w: f64, h: f64) -> Result<Envelope, Error> {
        let mut data: MarkdownData = serde_json::from_value(envelope.data.clone())?;
        if let Some(v) = data.view
            && (v.width_pt - w).abs() < FIT_TOLERANCE_PT
            && (v.height_pt - h).abs() < FIT_TOLERANCE_PT
        {
            return Ok(envelope);
        }
        let scroll = data.view.map_or(0.0, |v| v.scroll_pt);
        data.view = Some(View { scroll_pt: scroll, ..View::new(w, h) });
        envelope.data = serde_json::to_value(&data)?;
        Ok(envelope)
    }
    fn fallback(&self, envelope: &Envelope, cx: &Context) -> Result<Fallback, Error> {
        let data: MarkdownData = serde_json::from_value(envelope.data.clone())?;
        Ok(fallback(&data, cx)?.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data(text: &str) -> MarkdownData {
        MarkdownData { text: text.into(), ..Default::default() }
    }

    /// The x of the first glyph drawn, and the right end of the drawing's ink, from its SVG.
    fn ink_x(d: &MarkdownData) -> (f64, f64) {
        let (pics, _) = fallback(d, &Context::default()).unwrap();
        let svg = String::from_utf8(pics.svg).unwrap();
        let xs: Vec<f64> =
            svg.split(['M', 'L', 'C', 'Q']).skip(1).filter_map(|t| t.trim().split([' ', ',']).next().and_then(|n| n.parse().ok())).collect();
        (xs.iter().copied().fold(f64::MAX, f64::min), xs.iter().copied().fold(f64::MIN, f64::max))
    }

    #[test]
    fn centred_text_starts_further_right_and_justified_text_reaches_further_right() {
        let text = "Several short words that fill more than one line of this narrow column, and a last one.";
        let mut d = data(text);
        d.view = Some(View::new(260.0, 200.0));
        let (left, right) = ink_x(&d);
        d.style.align = Some("center".into());
        assert!(ink_x(&d).0 > left + 1.0);
        d.style.align = Some("justify".into());
        let (j_left, j_right) = ink_x(&d);
        assert!((j_left - left).abs() < 0.5 && j_right > right + 1.0, "{right} → {j_right}");
        d.style.color = Some("red".into());
        assert!(d.check().is_err());
    }

    #[test]
    fn a_narrower_window_reflows_the_text_into_more_lines() {
        let text = "A paragraph with enough words to need several lines in a narrow window.";
        let mut d = data(text);
        d.view = Some(View::new(600.0, 100.0));
        let (_, wide) = fallback(&d, &Context::default()).unwrap();
        d.view = Some(View::new(200.0, 100.0));
        let (pic, narrow) = fallback(&d, &Context::default()).unwrap();
        assert!(narrow.content_height_pt > wide.content_height_pt, "{narrow:?} vs {wide:?}");
        assert_eq!((pic.width_pt, pic.height_pt), (200.0, 100.0), "the picture is the window, not the content");
    }

    #[test]
    fn every_construct_draws_ink_and_formulas_are_reported() {
        let text = "# Title\n\nText with **bold**, *italic*, `code` and [a link](https://x).\n\n\
                    1. first\n2. second\n\n- [ ] todo\n- [x] done\n\n> quote\n\n```rust\nfn main() {}\n```\n\n\
                    | a | b |\n|---|--:|\n| 1 | 2 |\n\n---\n\nArea $pi r^2$.\n";
        let (pic, notes) = fallback(&data(text), &Context::default()).unwrap();
        let svg = String::from_utf8(pic.svg).unwrap();
        assert!(svg.matches("<path").count() > 20 && svg.contains("<rect"));
        assert!(!svg.contains("<text"), "text is drawn as outlines");
        assert_eq!(notes.formulas, 1);
        assert!(notes.unset.is_empty(), "{:?}", notes.unset);
    }

    #[test]
    fn formulas_are_typeset_in_typst_or_latex_and_refused_ones_are_reported_as_source() {
        let height = |text: &str| fallback(&data(text), &Context::default()).unwrap().1;
        let plain = height("Sum x here.");
        let inline = height("Sum $sum_(i=1)^n x_i$ here.");
        let display = height("Sum $$sum_(i=1)^n x_i$$ here.");
        assert!(inline.unset.is_empty() && display.unset.is_empty(), "{:?} {:?}", inline.unset, display.unset);
        assert!(display.content_height_pt > inline.content_height_pt, "a display formula takes its own, taller line");
        assert!(inline.content_height_pt >= plain.content_height_pt);
        let latex = height(r"Ratio $\frac{a}{b}$ and $\alpha^2$.");
        assert!(latex.unset.is_empty(), "LaTeX is accepted when Typst refuses: {:?}", latex.unset);
        let wrong = height("Bad $frobnicate(x)$ and $frobnicate(x)$.");
        assert_eq!(wrong.formulas, 2);
        assert_eq!(wrong.unset.len(), 1, "each source reported once");
        assert!(wrong.unset[0].1.contains("frobnicate"), "{:?}", wrong.unset);
        let ascii = height("Matrix asciimath:[[[a,b],[c,d]]] and stem:[sqrt(x)/2] here.");
        assert!(ascii.formulas == 2 && ascii.unset.is_empty(), "named AsciiMath is typeset: {:?}", ascii.unset);
        let mut d = data("Product $xy$.");
        assert_eq!(fallback(&d, &Context::default()).unwrap().1.unset.len(), 1, "`xy` is no Typst name");
        d.style.math = Some("asciimath".into());
        assert!(fallback(&d, &Context::default()).unwrap().1.unset.is_empty(), "the element reads $…$ as AsciiMath");
    }

    #[test]
    fn highlighted_words_get_a_background_only_as_whole_words() {
        let ink = |words: &[&str]| {
            let mut d = data("Use ksize, not ksizes.");
            d.highlight = words.iter().map(|w| w.to_string()).collect();
            String::from_utf8(fallback(&d, &Context::default()).unwrap().0.svg).unwrap().matches("<rect").count()
        };
        assert!(ink(&["ksize"]) > ink(&[]), "a whole word is marked");
        assert_eq!(ink(&["ksiz"]), ink(&[]), "part of a word is not");
    }

    #[test]
    fn a_bigger_size_takes_more_room() {
        let (small, _) = fallback(&data("Some words here"), &Context::default()).unwrap();
        let mut big = data("Some words here");
        big.style.size_pt = Some(40.0);
        let (big, _) = fallback(&big, &Context::default()).unwrap();
        assert!(big.width_pt > small.width_pt && big.height_pt > small.height_pt);
    }

    #[test]
    fn oversized_text_and_absurd_sizes_are_refused() {
        assert!(matches!(fallback(&data(&"x".repeat(MAX_TEXT + 1)), &Context::default()), Err(Error::Invalid(_))));
        for size in [0.0, 1e9, f64::NAN] {
            let mut d = data("x");
            d.style.size_pt = Some(size);
            assert!(matches!(fallback(&d, &Context::default()), Err(Error::Invalid(_))), "{size}");
        }
    }

    #[test]
    fn hostile_markdown_draws_without_panicking() {
        for text in [
            ">".repeat(3000) + " x",
            "- ".repeat(2000) + "x",
            "|a|".repeat(500) + "\n" + &"|-|".repeat(500),
            "`".repeat(5000),
            "a".repeat(60_000),
            "\u{0}\u{FFFF}\u{202E}".repeat(100),
        ] {
            let mut d = data(&text);
            d.view = Some(View::new(300.0, 200.0));
            let r = fallback(&d, &Context::default());
            assert!(r.is_ok(), "{}: {:?}", &text[..8], r.err());
        }
    }
}
