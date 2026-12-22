//! # command — `edu.renderers`, `edu.insertDiagram`, `edu.updateDiagram`
//!
//! ## What it does
//! `edu.renderers` lists the renderers of the user's `tools.toml`. `edu.insertDiagram` renders the
//! source and adds the element (its own aspect, fitted to 60 % of the slide, or a `rect`);
//! `edu.updateDiagram` renders again when the source, language or renderer change (or `render`
//! is true) and keeps the shape's place and width. A render waits for the renderer (at most its
//! timeout per server), so it runs only when asked: opening a deck never renders (C5).
//!
//! ## Libraries used and why
//! `deckcraft-engine`, `edu-core`, `edu-tools`.
//!
//! ## Rust concepts used here
//! Same patterns as `edu_code::command`.
//!
//! ## Upstream touch points
//! Registered through `deckcraft_engine::register_specs` (seam S4).

use deckcraft_engine::cmd::{CommandSpec, always, has_doc, has_slide};
use deckcraft_engine::model::style::PictureFill;
use deckcraft_engine::model::{Presentation, Shape, ShapeId, ShapeKind, Xfrm};
use deckcraft_engine::{EngineError, Session};
use edu_core::element::{self, Envelope};
use edu_core::fallback::Fallback;
use edu_tools::config;
use serde_json::{Value, json};

use crate::kind::{self, DiagramData};

const RENDERERS: &str = "edu.renderers";
const INSERT: &str = "edu.insertDiagram";
const UPDATE: &str = "edu.updateDiagram";
const TEMPLATES: &str = "edu.diagramTemplates";
/// Longest alt-text excerpt, in characters.
const ALT_TEXT: usize = 200;
/// Without a `rect`, a new diagram fits this share of the slide.
const SHARE: f64 = 0.6;

pub(crate) fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec {
            id: TEMPLATES,
            label: "Diagram Templates",
            menu: &[],
            shortcut: None,
            params: "{language?: only this language's} → {templates: [{language, name, source}]} (example diagrams to start from)",
            enabled: always,
            run: templates,
            journal: false,
            undoable: false,
        },
        CommandSpec {
            id: RENDERERS,
            label: "Diagram Renderers",
            menu: &[],
            shortcut: None,
            params: "{} → {path: the user's tools.toml, renderers: [{name, label, kind: kroki|program}]}",
            enabled: always,
            run: renderers,
            journal: false,
            undoable: false,
        },
        CommandSpec {
            id: INSERT,
            label: "Diagram",
            menu: &[],
            shortcut: None,
            params: "{language: renderer language (graphviz, plantuml, mermaid…), source: text, renderer?: tools.toml renderer name (default: the only one), rect?: [x,y,w,h] (default: the diagram's aspect in 60 % of the slide)} → {id, by: the URL or program that drew it} (renders now; desktop only)",
            enabled: has_slide,
            run: insert,
            journal: true,
            undoable: true,
        },
        CommandSpec {
            id: UPDATE,
            label: "Update Diagram",
            menu: &[],
            shortcut: None,
            params: "{id: shape id, source?, language?, renderer?, render?: bool (render again even if nothing changed), rect?: [x,y,w,h] (default: the shape's place and width, the new diagram's aspect)} → {id, by?}",
            enabled: has_doc,
            run: update,
            journal: true,
            undoable: true,
        },
    ]
}

fn bad(cmd: &str, msg: impl std::fmt::Display) -> EngineError {
    EngineError::BadParams { cmd: cmd.into(), msg: msg.to_string() }
}

fn templates(_: &mut Session, p: &Value) -> deckcraft_engine::Result<Value> {
    let only = p.get("language").and_then(Value::as_str);
    let list: Vec<Value> = crate::templates::TEMPLATES
        .iter()
        .filter(|t| only.is_none_or(|l| l == t.language))
        .map(|t| serde_json::json!({"language": t.language, "name": t.name, "source": t.source}))
        .collect();
    Ok(serde_json::json!({ "templates": list }))
}

fn renderers(_: &mut Session, _: &Value) -> deckcraft_engine::Result<Value> {
    let tools = config::load().map_err(|e| bad(RENDERERS, e))?;
    let list: Vec<Value> = tools
        .renderers
        .iter()
        .map(|(name, r)| json!({"name": name, "label": r.label, "kind": if r.urls.is_empty() { "program" } else { "kroki" }}))
        .collect();
    Ok(json!({"path": config::user_path().map(|p| p.display().to_string()), "renderers": list}))
}

/// Render `data.source` with its renderer into `data.svg`; returns who drew it.
fn render(cmd: &str, data: &mut DiagramData) -> Result<String, EngineError> {
    let tools = config::load().map_err(|e| bad(cmd, e))?;
    if data.renderer.is_empty() {
        match tools.renderers.keys().collect::<Vec<_>>()[..] {
            [only] => data.renderer = only.clone(),
            _ => return Err(bad(cmd, "`renderer` is required: name one of tools.toml's renderers (see edu.renderers)")),
        }
    }
    let renderer = tools.renderer(&data.renderer).map_err(|e| bad(cmd, e))?;
    let rendered = edu_tools::render::render(renderer, &data.language, &data.source).map_err(|e| EngineError::Other(format!("{cmd}: {e}")))?;
    data.svg = crate::outline::outline_text(&rendered.svg);
    Ok(rendered.by)
}

fn string(cmd: &str, p: &Value, key: &str) -> Result<Option<String>, EngineError> {
    p.get(key)
        .filter(|v| !v.is_null())
        .map(|v| v.as_str().map(str::to_string).ok_or_else(|| bad(cmd, format!("`{key}` must be a string"))))
        .transpose()
}

fn rect(cmd: &str, p: &Value) -> Result<Option<Xfrm>, EngineError> {
    let Some(v) = p.get("rect").filter(|v| !v.is_null()) else { return Ok(None) };
    let n: Vec<f64> = v.as_array().map(|a| a.iter().filter_map(Value::as_f64).filter(|x| x.is_finite()).collect()).unwrap_or_default();
    match n[..] {
        [x, y, w, h] if (1.0..=10_000.0).contains(&w) && (1.0..=10_000.0).contains(&h) => Ok(Some(Xfrm::new(x, y, w, h))),
        _ => Err(bad(cmd, "`rect` must be [x, y, w, h] in points, with w and h from 1 to 10000")),
    }
}

fn dress(doc: &mut Presentation, cmd: &str, shape: &mut Shape, data: &DiagramData, pictures: Fallback) -> Result<(), EngineError> {
    edu_core::repair::set_pictures(doc, shape, pictures).map_err(|e| bad(cmd, e))?;
    let excerpt: String = data.source.chars().take(ALT_TEXT).collect();
    shape.descr = format!("Diagram ({}): {excerpt}", data.language);
    let envelope = Envelope { kind: kind::KIND.into(), version: kind::VERSION, data: serde_json::to_value(data).map_err(|e| bad(cmd, e))? };
    element::write(shape, &envelope).map_err(|e| bad(cmd, e))
}

fn check_input(cmd: &str, data: &DiagramData) -> Result<(), EngineError> {
    if data.source.len() > kind::MAX_SOURCE {
        return Err(bad(cmd, format!("the diagram source is longer than {} KiB", kind::MAX_SOURCE / 1024)));
    }
    if !edu_tools::render::valid_language(&data.language) {
        return Err(bad(cmd, "`language` must be a renderer language name such as graphviz, plantuml or mermaid"));
    }
    Ok(())
}

fn insert(s: &mut Session, p: &Value) -> deckcraft_engine::Result<Value> {
    let mut data = DiagramData {
        language: string(INSERT, p, "language")?.ok_or_else(|| bad(INSERT, "`language` is required"))?,
        source: string(INSERT, p, "source")?.ok_or_else(|| bad(INSERT, "`source` is required"))?,
        renderer: string(INSERT, p, "renderer")?.unwrap_or_default(),
        ..Default::default()
    };
    check_input(INSERT, &data)?;
    let rect = rect(INSERT, p)?;
    let by = render(INSERT, &mut data)?;
    let pictures = kind::fallback(&data).map_err(|e| bad(INSERT, e))?;
    let slide = s.doc()?.doc.slide_size;
    let xfrm = rect.unwrap_or_else(|| {
        let k = (slide.width * SHARE / pictures.width_pt).min(slide.height * SHARE / pictures.height_pt);
        let (w, h) = (pictures.width_pt * k, pictures.height_pt * k);
        Xfrm::new((slide.width - w) / 2.0, (slide.height - h) / 2.0, w, h)
    });
    let id = s.edit(|doc, sel| {
        let id = ShapeId(doc.alloc_id().ok_or_else(|| bad(INSERT, "the presentation has no room for more objects"))?);
        let mut shape = Shape { id, name: edu_core::label::next(doc, crate::kind::KIND).unwrap_or_default(), xfrm: Some(xfrm), ..Default::default() };
        shape.kind = ShapeKind::Picture { fill: PictureFill::default() };
        dress(doc, INSERT, &mut shape, &data, pictures)?;
        deckcraft_engine::shapes_mut(doc, sel).ok_or_else(|| bad(INSERT, "no slide"))?.push(shape);
        sel.shapes = vec![id];
        sel.text = None;
        Ok(id)
    })?;
    Ok(json!({"id": id.0, "by": by}))
}

fn update(s: &mut Session, p: &Value) -> deckcraft_engine::Result<Value> {
    let id = p.get("id").and_then(Value::as_u64).and_then(|n| u32::try_from(n).ok()).ok_or_else(|| bad(UPDATE, "`id` (a shape id) is required"))?;
    let not_diagram = || bad(UPDATE, format!("shape {id} is not a diagram on the current slide"));
    let shape = s.doc()?.current_slide().and_then(|slide| slide.shapes.iter().find(|x| x.id.0 == id)).cloned().ok_or_else(not_diagram)?;
    let envelope = element::read(&shape).map_err(|e| bad(UPDATE, e))?.filter(|e| e.kind == kind::KIND).ok_or_else(not_diagram)?;
    let mut data: DiagramData = serde_json::from_value(envelope.data).map_err(|e| bad(UPDATE, e))?;
    let before = data.clone();
    if let Some(v) = string(UPDATE, p, "source")? {
        data.source = v;
    }
    if let Some(v) = string(UPDATE, p, "language")? {
        data.language = v;
    }
    if let Some(v) = string(UPDATE, p, "renderer")? {
        data.renderer = v;
    }
    check_input(UPDATE, &data)?;
    let again = p.get("render").and_then(Value::as_bool).unwrap_or(false);
    let changed = (&data.source, &data.language, &data.renderer) != (&before.source, &before.language, &before.renderer);
    let by = if again || changed || data.svg.is_empty() { Some(render(UPDATE, &mut data)?) } else { None };
    let pictures = kind::fallback(&data).map_err(|e| bad(UPDATE, e))?;
    let mut xfrm = shape.xfrm.unwrap_or_default();
    match rect(UPDATE, p)? {
        Some(r) => (xfrm.x, xfrm.y, xfrm.w, xfrm.h) = (r.x, r.y, r.w, r.h),
        // The same width, the new diagram's aspect.
        None if by.is_some() => xfrm.h = (xfrm.w * pictures.height_pt / pictures.width_pt).clamp(1.0, 10_000.0),
        None => {}
    }
    s.edit(|doc, sel| {
        let list = deckcraft_engine::shapes_mut(doc, sel).ok_or_else(|| bad(UPDATE, "no slide"))?;
        let mut target = list.iter().find(|x| x.id.0 == id).cloned().ok_or_else(not_diagram)?;
        target.xfrm = Some(xfrm);
        dress(doc, UPDATE, &mut target, &data, pictures)?;
        let list = deckcraft_engine::shapes_mut(doc, sel).ok_or_else(|| bad(UPDATE, "no slide"))?;
        if let Some(slot) = list.iter_mut().find(|x| x.id.0 == id) {
            *slot = target;
        }
        Ok(())
    })?;
    Ok(json!({"id": id, "by": by}))
}
