//! # command — `edu.insertCode`
//!
//! ## What it does
//! Builds an `edu.code` element from the parameters and adds it to the current slide: the PNG
//! and SVG pictures become media, the shape is a picture carrying the envelope in its tags, and
//! it ends up selected. `Session::execute` makes the whole command one undo step and puts the
//! presentation back if any part fails.
//!
//! ## Libraries used and why
//! `deckcraft-engine` (`CommandSpec`, `Session::edit`), `deckcraft-model` (shapes), `edu-core`.
//!
//! ## Rust concepts used here
//! - A `CommandSpec` stores plain `fn` pointers (`run`, `enabled`), so the command body is a free
//!   function rather than a closure capturing state.
//!
//! ## Upstream touch points
//! - Registered through `deckcraft_engine::register_specs` (seam S4).
//! - Follows `insert.picture` (`crates/engine/src/cmd/insert/picture.rs`) for media and shape.

use deckcraft_engine::cmd::{CommandSpec, has_slide};
use deckcraft_engine::model::style::PictureFill;
use deckcraft_engine::model::{Shape, ShapeId, ShapeKind, Xfrm};
use deckcraft_engine::{EngineError, Session};
use edu_core::element::{self, Envelope};
use serde_json::{Value, json};

use crate::kind::{self, CodeData, CodeStyle};

const ID: &str = "edu.insertCode";
/// Longest alt-text excerpt of the code, in characters.
const ALT_TEXT: usize = 200;

pub(crate) fn specs() -> Vec<CommandSpec> {
    vec![CommandSpec {
        id: ID,
        label: "Code Block",
        // No menu place until the Edu panel exists (P1.8): the command is headless-only for now.
        menu: &[],
        shortcut: None,
        params: "{text: string, language?: name or file extension, font?: family, size?: pt, theme?: name, rect?: [x,y,w,h]} → {id, syntax}",
        enabled: has_slide,
        run: insert_code,
        journal: true,
        undoable: true,
    }]
}

fn bad(msg: impl std::fmt::Display) -> EngineError {
    EngineError::BadParams { cmd: ID.into(), msg: msg.to_string() }
}

fn string(p: &Value, key: &str) -> Result<Option<String>, EngineError> {
    match p.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.clone())),
        Some(_) => Err(bad(format!("`{key}` must be a string"))),
    }
}

/// The `rect` parameter: four finite numbers with a width and height of at least 1 pt.
fn rect(p: &Value) -> Result<Option<Xfrm>, EngineError> {
    let Some(v) = p.get("rect").filter(|v| !v.is_null()) else { return Ok(None) };
    let n: Vec<f64> = v.as_array().map(|a| a.iter().filter_map(Value::as_f64).filter(|x| x.is_finite()).collect()).unwrap_or_default();
    match n[..] {
        [x, y, w, h] if w >= 1.0 && h >= 1.0 => Ok(Some(Xfrm::new(x, y, w, h))),
        _ => Err(bad("`rect` must be [x, y, w, h] in points, with w and h at least 1")),
    }
}

fn data(p: &Value) -> Result<CodeData, EngineError> {
    let text = string(p, "text")?.ok_or_else(|| bad("`text` is required"))?;
    let size_pt = match p.get("size") {
        None | Some(Value::Null) => None,
        Some(v) => Some(v.as_f64().ok_or_else(|| bad("`size` must be a number of points"))?),
    };
    let style = CodeStyle { font: string(p, "font")?, size_pt, theme: string(p, "theme")?, ..Default::default() };
    Ok(CodeData { language: string(p, "language")?.unwrap_or_default(), text, style, ..Default::default() })
}

fn insert_code(s: &mut Session, p: &Value) -> deckcraft_engine::Result<Value> {
    let data = data(p)?;
    let rect = rect(p)?;
    let (pictures, syntax) = kind::fallback(&data).map_err(bad)?;
    let envelope = Envelope { kind: kind::KIND.into(), version: kind::VERSION, data: serde_json::to_value(&data).map_err(bad)? };
    let slide = s.doc()?.doc.slide_size;
    // By default the block keeps its natural size, shrunk to fit 90 % of the slide, centred.
    let rect = rect.unwrap_or_else(|| {
        let k = (slide.width * 0.9 / pictures.width_pt).min(slide.height * 0.9 / pictures.height_pt).min(1.0);
        let (w, h) = (pictures.width_pt * k, pictures.height_pt * k);
        Xfrm::new((slide.width - w) / 2.0, (slide.height - h) / 2.0, w, h)
    });
    let excerpt: String = data.text.chars().take(ALT_TEXT).collect();
    let id = s.edit(|doc, sel| {
        let full = || bad("the presentation has no room for more objects");
        let png = doc.add_media("code.png", "image/png", pictures.png).ok_or_else(full)?;
        let svg = doc.add_media("code.svg", "image/svg+xml", pictures.svg).ok_or_else(full)?;
        let id = ShapeId(doc.alloc_id().ok_or_else(full)?);
        let mut shape = Shape {
            id,
            name: format!("Code {}", id.0),
            descr: format!("Code ({syntax}): {excerpt}"),
            xfrm: Some(rect),
            kind: ShapeKind::Picture { fill: PictureFill { media: png, svg: Some(svg), ..Default::default() } },
            ..Default::default()
        };
        element::write(&mut shape, &envelope).map_err(bad)?;
        deckcraft_engine::shapes_mut(doc, sel).ok_or_else(|| bad("no slide"))?.push(shape);
        sel.shapes = vec![id];
        sel.text = None;
        Ok(id)
    })?;
    Ok(json!({"id": id.0, "syntax": syntax}))
}
