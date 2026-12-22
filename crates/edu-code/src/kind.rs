//! # kind — the `edu.code` payload (FORMATS.md §1, version 1)
//!
//! ## What it does
//! [`CodeData`] is the `data` of an `edu.code` envelope. [`fallback`] turns it into the element's
//! pictures; [`Code`] plugs both into the `edu-core` registry.
//!
//! ## Libraries used and why
//! `serde` for the JSON schema; `edu-core` for the envelope and the text-to-picture fallback.
//!
//! ## Rust concepts used here
//! - `#[serde(flatten)] other: Map<..>` collects every key the struct doesn't name, and writes
//!   them back on save: fields this version doesn't use yet (`source`, `runner`, `env`, style
//!   presets) survive an edit instead of being dropped.
//! - `#[serde(default)]` lets a missing key take the type's `Default` value.
//!
//! ## Upstream touch points
//! None.

use edu_core::Error;
use edu_core::element::Envelope;
use edu_core::fallback::{self, Fallback, TextBlock, TextStyle};
use edu_core::registry::ExtensionKind;
use edu_core::settings::{Context, Settings};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::highlight;
use crate::source::Select;

/// The kind id stored in `EDU_KIND`.
pub const KIND: &str = "edu.code";
/// The payload schema version this crate writes.
pub const VERSION: u32 = 1;
/// The longest code text accepted, in bytes: a slide holds a page of code, not a whole project.
pub const MAX_TEXT: usize = 64 * 1024;
/// Font family when the element names none (`document_face` substitutes a metric twin if absent).
pub const DEFAULT_FONT: &str = "Courier New";
/// Font size in points when the element names none.
pub const DEFAULT_SIZE_PT: f64 = 14.0;
/// Accepted font sizes in points.
const SIZE_RANGE: std::ops::RangeInclusive<f64> = 4.0..=200.0;
/// Accepted window sides in points (a slide is at most a few thousand points wide).
pub const VIEW_RANGE: std::ops::RangeInclusive<f64> = 1.0..=10_000.0;
/// Size differences smaller than this, in points, don't count as a resize.
const FIT_TOLERANCE_PT: f64 = 0.5;
/// Most highlighted ranges an element may carry.
const MAX_RANGES: usize = 1000;

/// The `data` of an `edu.code` element.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CodeData {
    /// A grammar name or file extension; empty means plain text.
    #[serde(default)]
    pub language: String,
    pub text: String,
    #[serde(default, skip_serializing_if = "CodeStyle::is_empty")]
    pub style: CodeStyle,
    /// The window on the code; `None` shows all of it at its natural size.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view: Option<View>,
    /// 1-based inclusive line ranges drawn on a band.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub highlight: Vec<[usize; 2]>,
    /// In the slide show, each `highlight` range is a step: the block starts with none and each
    /// advance highlights the next one alone (D-040). Pictures and exports show them all.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub interactive: bool,
    /// The file this code comes from; `text` is then its snapshot (F2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<Source>,
    /// The `tools.toml` runner that runs this block (empty: chosen by the language), and its
    /// environment (empty: the runner's default). A console's own choice comes after these.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub runner: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub env: String,
    /// How long a run of this block may live (D-073): `0` stops it when its slide is left in the
    /// show, `N` stops it after N seconds; unset, the runner's timeout. Runs stop at the show's end.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeout_s: Option<u64>,
    /// Keys this version doesn't interpret, kept as they are.
    #[serde(flatten)]
    pub other: Map<String, Value>,
}

/// The `style` of an element. An unset field takes the value of the deck preset named by
/// `preset`, then the defaults above (F8).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CodeStyle {
    /// A deck-level style preset (`edu_core::settings`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preset: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size_pt: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub theme: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line_numbers: Option<bool>,
    /// Long lines continue on the next rows instead of being cut at the window's edge.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wrap: Option<bool>,
    #[serde(flatten)]
    pub other: Map<String, Value>,
}

/// Where a file-backed block's code comes from (FORMATS.md §1).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Source {
    /// Relative to the deck's folder, with `/`; absolute while the deck has never been saved.
    pub path: String,
    #[serde(default)]
    pub select: Select,
    /// `sha256:<hex>` of the selected text when the snapshot was taken.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hash: Option<String>,
    #[serde(flatten)]
    pub other: Map<String, Value>,
}

/// A window on the code (D-033): the pictures are drawn at this size, never stretched.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct View {
    pub width_pt: f64,
    pub height_pt: f64,
    /// The first line shown, from 1.
    #[serde(default = "first", skip_serializing_if = "is_first")]
    pub first_line: usize,
}

fn first() -> usize {
    1
}

fn is_first(n: &usize) -> bool {
    *n == 1
}

impl CodeStyle {
    fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// This style with its unset fields taken from its preset in `settings`.
    pub fn resolve(&self, settings: &Settings) -> Result<CodeStyle, Error> {
        let Some(name) = &self.preset else { return Ok(self.clone()) };
        let preset: CodeStyle = serde_json::from_value(Value::Object(settings.preset(name)?.clone()))
            .map_err(|e| Error::Invalid(format!("style preset `{name}`: {e}")))?;
        Ok(CodeStyle {
            preset: self.preset.clone(),
            font: self.font.clone().or(preset.font),
            size_pt: self.size_pt.or(preset.size_pt),
            theme: self.theme.clone().or(preset.theme),
            line_numbers: self.line_numbers.or(preset.line_numbers),
            wrap: self.wrap.or(preset.wrap),
            other: self.other.clone(),
        })
    }
}

impl CodeData {
    /// Refuse what [`fallback`] cannot draw well: too much text or an unusable size.
    pub fn check(&self) -> Result<(), Error> {
        if self.text.len() > MAX_TEXT {
            return Err(Error::Invalid(format!("the code is longer than {} KiB", MAX_TEXT / 1024)));
        }
        if let Some(size) = self.style.size_pt.filter(|s| !SIZE_RANGE.contains(s)) {
            return Err(Error::Invalid(format!("size {size} pt is outside {}–{} pt", SIZE_RANGE.start(), SIZE_RANGE.end())));
        }
        if let Some(v) = self.view {
            if !VIEW_RANGE.contains(&v.width_pt) || !VIEW_RANGE.contains(&v.height_pt) {
                return Err(Error::Invalid(format!("the window must be {}–{} pt on each side", VIEW_RANGE.start(), VIEW_RANGE.end())));
            }
            if v.first_line == 0 {
                return Err(Error::Invalid("lines are numbered from 1".into()));
            }
        }
        if self.highlight.len() > MAX_RANGES {
            return Err(Error::Invalid(format!("at most {MAX_RANGES} highlighted ranges")));
        }
        if let Some([a, b]) = self.highlight.iter().find(|[a, b]| *a == 0 || a > b) {
            return Err(Error::Invalid(format!("highlight [{a}, {b}] must be lines from 1, first ≤ last")));
        }
        Ok(())
    }
}

/// The pictures of `data`, drawn with the deck's presets (`cx`), and the name of the grammar used
/// to colour it.
pub fn fallback(data: &CodeData, cx: &Context) -> Result<(Fallback, String), Error> {
    let style = data.style.resolve(&cx.settings)?;
    let data = &CodeData { style, ..data.clone() };
    data.check()?;
    let theme = data.style.theme.as_deref().unwrap_or(highlight::DEFAULT_THEME);
    let h = highlight::highlight_in(&data.text, &data.language, theme, cx.colors.as_ref())?;
    let size_pt = data.style.size_pt.unwrap_or(DEFAULT_SIZE_PT);
    let style = TextStyle {
        family: data.style.font.clone().unwrap_or_else(|| DEFAULT_FONT.into()),
        size_pt,
        line_height: 1.25,
        padding_pt: size_pt * 0.6,
        background: h.background,
    };
    let bands: Vec<(usize, usize)> = data.highlight.iter().map(|[a, b]| (a - 1, b - 1)).collect();
    let block = TextBlock {
        lines: &h.lines,
        style: &style,
        size: data.view.map(|v| (v.width_pt, v.height_pt)),
        first_line: data.view.map_or(0, |v| v.first_line - 1),
        numbers: data.style.line_numbers.unwrap_or(false).then_some(h.muted),
        bands: &bands,
        band: h.band,
        wrap: data.style.wrap.unwrap_or(false),
    };
    Ok((fallback::text_block(&block)?, h.syntax))
}

/// Where line `line` (from 1) of `data` is drawn, as (top, height) in points from the block's
/// top; `None` when it is scrolled out of the block's window or lines wrap (rows then move).
pub fn line_band(data: &CodeData, cx: &Context, line: usize) -> Option<(f64, f64)> {
    let style = data.style.resolve(&cx.settings).ok()?;
    if style.wrap.unwrap_or(false) || line == 0 {
        return None;
    }
    let size_pt = style.size_pt.unwrap_or(DEFAULT_SIZE_PT);
    let (pitch, pad) = (size_pt * 1.25, size_pt * 0.6);
    let first = data.view.map_or(1, |v| v.first_line);
    let top = pad + line.checked_sub(first)? as f64 * pitch;
    let fits = data.view.is_none_or(|v| top + pitch <= v.height_pt - pad + 0.5);
    fits.then_some((top, pitch))
}

/// Where a code block's window is in its text, in lines (UX24).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lines {
    /// The first line shown, from 1.
    pub first: usize,
    /// How many lines the window holds.
    pub visible: usize,
    pub total: usize,
}

impl Lines {
    /// The last first line that still fills the window.
    pub fn last_first(&self) -> usize {
        (self.total + 1).saturating_sub(self.visible).max(1)
    }
}

/// The window of `data` on its lines (wrapped rows count as their line).
pub fn lines(data: &CodeData, cx: &Context) -> Lines {
    let size_pt = data.style.resolve(&cx.settings).ok().and_then(|s| s.size_pt).unwrap_or(DEFAULT_SIZE_PT);
    let (pitch, pad) = (size_pt * 1.25, size_pt * 0.6);
    let total = data.text.lines().count().max(1);
    let visible = data.view.map_or(total, |v| (((v.height_pt - 2.0 * pad) / pitch).floor().max(1.0)) as usize);
    Lines { first: data.view.map_or(1, |v| v.first_line), visible, total }
}

/// The `edu.code` kind for the `edu-core` registry.
pub struct Code;

impl ExtensionKind for Code {
    fn kind(&self) -> &'static str {
        KIND
    }
    fn version(&self) -> u32 {
        VERSION
    }
    /// The window takes the shape's size; a difference under [`FIT_TOLERANCE_PT`] (PPTX stores
    /// sizes in whole EMUs) leaves the envelope unchanged.
    fn fit(&self, mut envelope: Envelope, w: f64, h: f64) -> Result<Envelope, Error> {
        let mut data: CodeData = serde_json::from_value(envelope.data.clone())?;
        let view = data.view.get_or_insert(View { width_pt: 0.0, height_pt: 0.0, first_line: 1 });
        if (view.width_pt - w).abs() < FIT_TOLERANCE_PT && (view.height_pt - h).abs() < FIT_TOLERANCE_PT {
            return Ok(envelope);
        }
        (view.width_pt, view.height_pt) = (w, h);
        envelope.data = serde_json::to_value(&data)?;
        Ok(envelope)
    }
    fn fallback(&self, envelope: &Envelope, cx: &Context) -> Result<Fallback, Error> {
        let data: CodeData = serde_json::from_value(envelope.data.clone())?;
        Ok(fallback(&data, cx)?.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn unknown_keys_survive_a_read_and_write() {
        let stored = json!({
            "language": "python", "text": "x = 1",
            "source": {"path": "a.py", "select": {"region": "r"}}, "runner": "python",
            "style": {"size_pt": 12.0, "line_numbers": true}
        });
        let data: CodeData = serde_json::from_value(stored.clone()).unwrap();
        assert_eq!(data.style.size_pt, Some(12.0));
        assert_eq!(serde_json::to_value(&data).unwrap(), stored);
    }

    #[test]
    fn a_bigger_font_gives_a_bigger_picture() {
        let mut data = CodeData { language: "rust".into(), text: "fn main() {}\n".into(), ..Default::default() };
        let (small, syntax) = fallback(&data, &Context::default()).unwrap();
        assert_eq!(syntax, "Rust");
        data.style.size_pt = Some(28.0);
        let (big, _) = fallback(&data, &Context::default()).unwrap();
        assert!(big.width_pt > small.width_pt && big.height_pt > small.height_pt);
    }

    #[test]
    fn a_window_keeps_the_type_size_whatever_its_size() {
        let text: String = (1..=30).map(|i| format!("value_{i} = {i}\n")).collect();
        let mut data = CodeData { language: "py".into(), text, ..Default::default() };
        let (whole, _) = fallback(&data, &Context::default()).unwrap();
        data.view = Some(View { width_pt: whole.width_pt / 2.0, height_pt: whole.height_pt / 3.0, first_line: 5 });
        let (window, _) = fallback(&data, &Context::default()).unwrap();
        assert_eq!((window.width_pt, window.height_pt), (whole.width_pt / 2.0, whole.height_pt / 3.0));
        let path_len = |svg: &[u8]| String::from_utf8_lossy(svg).matches("<path").count();
        assert!(path_len(&window.svg) < path_len(&whole.svg) / 2, "fewer lines shown");
    }

    #[test]
    fn oversized_text_and_absurd_sizes_are_refused() {
        let long = CodeData { text: "x".repeat(MAX_TEXT + 1), ..Default::default() };
        assert!(matches!(fallback(&long, &Context::default()), Err(Error::Invalid(_))));
        for size in [0.0, -3.0, 1e9, f64::NAN] {
            let data = CodeData { text: "x".into(), style: CodeStyle { size_pt: Some(size), ..Default::default() }, ..Default::default() };
            assert!(matches!(fallback(&data, &Context::default()), Err(Error::Invalid(_))), "{size}");
        }
        let base = CodeData { text: "x".into(), ..Default::default() };
        for view in [
            View { width_pt: 0.0, height_pt: 10.0, first_line: 1 },
            View { width_pt: 10.0, height_pt: 1e9, first_line: 1 },
            View { width_pt: 10.0, height_pt: 10.0, first_line: 0 },
        ] {
            assert!(matches!(fallback(&CodeData { view: Some(view), ..base.clone() }, &Context::default()), Err(Error::Invalid(_))), "{view:?}");
        }
        for highlight in [vec![[0, 1]], vec![[3, 2]], vec![[1, 1]; MAX_RANGES + 1]] {
            assert!(matches!(fallback(&CodeData { highlight, ..base.clone() }, &Context::default()), Err(Error::Invalid(_))));
        }
    }

    #[test]
    fn the_error_band_follows_the_line_and_the_scroll() {
        let cx = Context::default();
        let mut data: CodeData = serde_json::from_value(serde_json::json!({"text": "a\nb\nc\nd\n", "language": "py"})).unwrap();
        let (t1, h) = line_band(&data, &cx, 1).unwrap();
        let (t3, _) = line_band(&data, &cx, 3).unwrap();
        assert!(t3 > t1 && h > 0.0);
        data.view = Some(View { width_pt: 100.0, height_pt: 1000.0, first_line: 2 });
        assert!(line_band(&data, &cx, 1).is_none(), "scrolled out");
        assert!(line_band(&data, &cx, 2).unwrap().0 < t3);
    }
}
