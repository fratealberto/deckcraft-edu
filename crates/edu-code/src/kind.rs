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
use edu_core::fallback::{self, Fallback, TextStyle};
use edu_core::registry::ExtensionKind;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::highlight;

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

/// The `data` of an `edu.code` element.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CodeData {
    /// A grammar name or file extension; empty means plain text.
    #[serde(default)]
    pub language: String,
    pub text: String,
    #[serde(default, skip_serializing_if = "CodeStyle::is_empty")]
    pub style: CodeStyle,
    /// Keys this version doesn't interpret (`source`, `runner`, `env`…), kept as they are.
    #[serde(flatten)]
    pub other: Map<String, Value>,
}

/// The `style` of an element; unset fields use the defaults above (presets come with F8).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CodeStyle {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size_pt: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub theme: Option<String>,
    #[serde(flatten)]
    pub other: Map<String, Value>,
}

impl CodeStyle {
    fn is_empty(&self) -> bool {
        *self == Self::default()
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
        Ok(())
    }
}

/// The pictures of `data` and the name of the grammar used to colour it.
pub fn fallback(data: &CodeData) -> Result<(Fallback, String), Error> {
    data.check()?;
    let theme = data.style.theme.as_deref().unwrap_or(highlight::DEFAULT_THEME);
    let h = highlight::highlight(&data.text, &data.language, theme)?;
    let size_pt = data.style.size_pt.unwrap_or(DEFAULT_SIZE_PT);
    let style = TextStyle {
        family: data.style.font.clone().unwrap_or_else(|| DEFAULT_FONT.into()),
        size_pt,
        line_height: 1.25,
        padding_pt: size_pt * 0.6,
        background: h.background,
    };
    Ok((fallback::text_lines(&h.lines, &style)?, h.syntax))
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
    fn fallback(&self, envelope: &Envelope) -> Result<Fallback, Error> {
        let data: CodeData = serde_json::from_value(envelope.data.clone())?;
        Ok(fallback(&data)?.0)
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
        let (small, syntax) = fallback(&data).unwrap();
        assert_eq!(syntax, "Rust");
        data.style.size_pt = Some(28.0);
        let (big, _) = fallback(&data).unwrap();
        assert!(big.width_pt > small.width_pt && big.height_pt > small.height_pt);
    }

    #[test]
    fn oversized_text_and_absurd_sizes_are_refused() {
        let long = CodeData { text: "x".repeat(MAX_TEXT + 1), ..Default::default() };
        assert!(matches!(fallback(&long), Err(Error::Invalid(_))));
        for size in [0.0, -3.0, 1e9, f64::NAN] {
            let data = CodeData { text: "x".into(), style: CodeStyle { size_pt: Some(size), ..Default::default() }, ..Default::default() };
            assert!(matches!(fallback(&data), Err(Error::Invalid(_))), "{size}");
        }
    }
}
