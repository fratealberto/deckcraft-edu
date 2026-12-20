//! # kind — the `edu.diagram` payload (FORMATS.md §2, version 1)
//!
//! ## What it does
//! [`DiagramData`] holds the source, its language, the renderer's name and the SVG it last
//! returned. [`fallback`] makes the pictures from that SVG alone (no renderer runs): the SVG is
//! checked (it must draw, and carry no script) and rasterised for the PNG.
//!
//! ## Libraries used and why
//! `serde`; `deckcraft-render::rasterize_svg` (seam S2) to measure and check the SVG.
//!
//! ## Rust concepts used here
//! `#[serde(flatten)] other` keeps unknown keys, as in the other kinds.

use edu_core::Error;
use edu_core::element::Envelope;
use edu_core::fallback::{self, Fallback};
use edu_core::registry::ExtensionKind;
use edu_core::settings::Context;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

pub const KIND: &str = "edu.diagram";
pub const VERSION: u32 = 1;
/// The longest source accepted, in bytes.
pub const MAX_SOURCE: usize = 64 * 1024;
/// The largest SVG kept in an element, in bytes (it travels in the shape's tags).
pub const MAX_SVG: usize = 2 << 20;
/// The longer side of the nominal picture size, in points (the shape scales it).
const NOMINAL_PT: f64 = 480.0;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct DiagramData {
    /// The renderer's language name (`graphviz`, `plantuml`, `mermaid`…).
    pub language: String,
    pub source: String,
    /// The `tools.toml` renderer that drew it.
    pub renderer: String,
    /// The SVG it returned, kept so the diagram shows without the renderer.
    #[serde(default)]
    pub svg: String,
    #[serde(flatten)]
    pub other: Map<String, Value>,
}

impl DiagramData {
    pub fn check(&self) -> Result<(), Error> {
        if self.source.len() > MAX_SOURCE {
            return Err(Error::Invalid(format!("the diagram source is longer than {} KiB", MAX_SOURCE / 1024)));
        }
        if self.svg.len() > MAX_SVG {
            return Err(Error::Invalid(format!("the rendered SVG is larger than {} MiB", MAX_SVG >> 20)));
        }
        if self.svg.is_empty() {
            return Err(Error::Invalid("the diagram has not been rendered".into()));
        }
        if self.svg.to_ascii_lowercase().contains("<script") {
            return Err(Error::Invalid("the rendered SVG contains a script".into()));
        }
        Ok(())
    }
}

/// The pictures of `data`, from its stored SVG.
pub fn fallback(data: &DiagramData) -> Result<Fallback, Error> {
    data.check()?;
    let probe = deckcraft_render::rasterize_svg(data.svg.as_bytes(), 256).ok_or_else(|| Error::Fallback("the rendered SVG can't be drawn".into()))?;
    let (pw, ph) = (f64::from(probe.width().max(1)), f64::from(probe.height().max(1)));
    let k = NOMINAL_PT / pw.max(ph);
    let (w, h) = (pw * k, ph * k);
    let png = fallback::png(data.svg.as_bytes(), w.max(h))?;
    Ok(Fallback { svg: data.svg.clone().into_bytes(), png, width_pt: w, height_pt: h })
}

pub struct DiagramKind;

impl ExtensionKind for DiagramKind {
    fn kind(&self) -> &'static str {
        KIND
    }
    fn version(&self) -> u32 {
        VERSION
    }
    fn fallback(&self, envelope: &Envelope, _cx: &Context) -> Result<Fallback, Error> {
        let data: DiagramData = serde_json::from_value(envelope.data.clone())?;
        fallback(&data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SVG: &str =
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"200\" height=\"100\"><rect width=\"200\" height=\"100\" fill=\"#36c\"/></svg>";

    fn data(svg: &str) -> DiagramData {
        DiagramData { language: "graphviz".into(), source: "digraph{}".into(), renderer: "kroki".into(), svg: svg.into(), other: Map::new() }
    }

    #[test]
    fn the_pictures_keep_the_svgs_aspect() {
        let f = fallback(&data(SVG)).unwrap();
        assert!((f.width_pt / f.height_pt - 2.0).abs() < 0.05, "{} x {}", f.width_pt, f.height_pt);
        assert!(!f.png.is_empty());
    }

    #[test]
    fn unrendered_scripted_or_broken_svgs_are_refused() {
        assert!(fallback(&data("")).is_err());
        assert!(fallback(&data("<svg xmlns=\"http://www.w3.org/2000/svg\"><SCRIPT>x</SCRIPT></svg>")).is_err());
        assert!(fallback(&data("not an svg at all")).is_err());
    }
}
