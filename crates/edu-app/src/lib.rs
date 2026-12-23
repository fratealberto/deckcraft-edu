//! # edu-app — DeckCraft Edu as the apps see it
//!
//! ## What it does
//! One [`register`] call makes every Edu element kind and command known; the desktop, CLI and web
//! apps call it at the top of `main`. The crate also holds the commands that work on all kinds:
//! - `edu.check` lists the Edu elements whose pictures are out of date (lost SVG, resized or
//!   cropped in another app, old payload version) and those that can't be read;
//! - `edu.refresh` redraws them from their payloads, in one undo step;
//! - `edu.convert` turns a text box, Markdown text or code block into another of them (`convert`);
//! - `edu.importDocs` / `edu.docsReimport` put a looked-up documentation page on the slide and
//!   refresh it on request (`import_docs`);
//! - `edu.exportElement` gives an element's source or picture out as a file (`export`).
//!
//! Nothing is repaired on open (D-034): the GUI runs `edu.check` and asks the user first.
//!
//! ## Libraries used and why
//! `deckcraft-engine` (`CommandSpec`, `Session::edit`), `edu-core` (`repair`), and each kind crate
//! (`edu-code`) for its own registration.
//!
//! ## Rust concepts used here
//! - `?` on `Result<(), &'static str>` stops at the first registration that fails.
//!
//! ## Upstream touch points
//! - `deckcraft_engine::register_specs` (seam S4); the apps' `main` calls [`register`] (seam S6).
//! - `xtask/src/layers.rs` (seam S6): layer L6, after `edu-code` in `INTRA_LAYER_ORDER`.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
#![forbid(unsafe_code)]

mod convert;
mod export;
mod import_docs;
mod text_size;

use deckcraft_engine::cmd::{CommandSpec, has_doc};
use deckcraft_engine::model::ShapeId;
use deckcraft_engine::{EngineError, Session};
use std::collections::BTreeMap;

use deckcraft_engine::model::{Presentation, Shape};
use edu_core::element::{self, Envelope};
use edu_core::repair;
use edu_core::settings::Settings;
use serde_json::{Value, json};

const CHECK: &str = "edu.check";
const REFRESH: &str = "edu.refresh";
const PRESETS: &str = "edu.presets";
const REDRAW: &str = "edu.redraw";
const SET_PRESET: &str = "edu.setPreset";
const LABEL: &str = "edu.labelElements";

/// Make every Edu kind and command known. Call it once, before the first command runs.
pub fn register() -> Result<(), &'static str> {
    edu_code::register()?;
    edu_markdown::register()?;
    edu_diagram::register()?;
    edu_docs::register()?;
    edu_console::register()?;
    edu_export::register()?;
    edu_adoc::register()?;
    edu_library::register()?;
    deckcraft_engine::register_specs(specs)
}

fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec {
            id: CHECK,
            label: "Check Edu Elements",
            menu: &[],
            shortcut: None,
            params: "{} → {elements: n, repairable: n, findings: [{slide (from 0), id, kind, problems: [no_vector|no_picture|resized|reshaped|tags|outdated], error?}]} (an element with `error` can't be repaired here)",
            enabled: has_doc,
            run: check,
            journal: false,
            undoable: false,
        },
        CommandSpec {
            id: REFRESH,
            label: "Repair Edu Elements",
            menu: &[],
            shortcut: None,
            params: "{ids?: [shape id] (default: every repairable element)} → {repaired: [id]}",
            enabled: has_doc,
            run: refresh,
            journal: true,
            undoable: true,
        },
        CommandSpec {
            id: REDRAW,
            label: "Redraw Edu Elements",
            menu: &[],
            shortcut: None,
            params: "{ids?: [shape id] (default: every Edu element)} → {redrawn: [id]} (after a change of the deck theme, for elements drawn with its colours; one undo step)",
            enabled: has_doc,
            run: redraw,
            journal: true,
            undoable: true,
        },
        CommandSpec {
            id: PRESETS,
            label: "Edu Style Presets",
            menu: &[],
            shortcut: None,
            params: "{} → {presets: {name: style}, used: {name: [shape id]}}",
            enabled: has_doc,
            run: presets,
            journal: false,
            undoable: false,
        },
        CommandSpec {
            id: SET_PRESET,
            label: "Set Edu Style Preset",
            menu: &[],
            shortcut: None,
            params: "{name: letters, digits, _ - ., style: {font?, size_pt?, theme?, line_numbers?, wrap?} | null (null deletes; refused while elements use it)} → {name, redrawn: [shape id]} (every element using it is redrawn, one undo step)",
            enabled: has_doc,
            run: set_preset,
            journal: true,
            undoable: true,
        },
        convert::spec(),
        export::spec(),
        text_size::spec(),
        CommandSpec {
            id: LABEL,
            label: "Label Edu Elements",
            menu: &[],
            shortcut: None,
            params: "{} → {labelled: [id]} (elements with an automatic name such as `Code 265` get `code#1`, `md#1`…; names you chose stay; one undo step)",
            enabled: has_doc,
            run: label_elements,
            journal: true,
            undoable: true,
        },
    ]
    .into_iter()
    .chain(import_docs::specs())
    .collect()
}

/// The preset an element's style names.
fn preset_of(envelope: &Envelope) -> Option<&str> {
    envelope.data.get("style")?.get("preset")?.as_str()
}

/// The elements of `doc` using each preset.
fn users(doc: &Presentation) -> BTreeMap<String, Vec<u32>> {
    fn walk(shapes: &[Shape], out: &mut BTreeMap<String, Vec<u32>>) {
        for shape in shapes {
            if let Ok(Some(envelope)) = element::read(shape)
                && let Some(name) = preset_of(&envelope)
            {
                out.entry(name.to_string()).or_default().push(shape.id.0);
            }
            walk(shape.children(), out);
        }
    }
    let mut out = BTreeMap::new();
    for slide in &doc.slides {
        walk(&slide.shapes, &mut out);
    }
    out
}

/// The optional `ids` parameter of `cmd`.
fn ids(p: &Value, cmd: &str) -> deckcraft_engine::Result<Option<Vec<ShapeId>>> {
    match p.get("ids").filter(|v| !v.is_null()) {
        None => Ok(None),
        Some(v) => {
            let id = |v: &Value| v.as_u64().and_then(|n| u32::try_from(n).ok()).map(ShapeId);
            let ids = v.as_array().and_then(|a| a.iter().map(id).collect::<Option<Vec<_>>>());
            ids.map(Some).ok_or_else(|| bad(cmd, "`ids` must be a list of shape ids"))
        }
    }
}

fn redraw(s: &mut Session, p: &Value) -> deckcraft_engine::Result<Value> {
    let only = ids(p, REDRAW)?;
    let done = s.edit(|doc, _| repair::redraw_where(doc, &|id, _| only.as_ref().is_none_or(|ids| ids.contains(&id))).map_err(|e| bad(REDRAW, e)))?;
    Ok(json!({"redrawn": done.iter().map(|id| id.0).collect::<Vec<_>>()}))
}

fn presets(s: &mut Session, _: &Value) -> deckcraft_engine::Result<Value> {
    let doc = &s.doc()?.doc;
    let settings = Settings::read(doc).map_err(|e| bad(PRESETS, e))?;
    Ok(json!({"presets": settings.presets, "used": users(doc)}))
}

fn set_preset(s: &mut Session, p: &Value) -> deckcraft_engine::Result<Value> {
    let name = p.get("name").and_then(Value::as_str).unwrap_or_default().to_string();
    if name.is_empty() || !name.chars().all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '.')) {
        return Err(bad(SET_PRESET, "`name` must be one word of letters, digits, `_`, `-` or `.`"));
    }
    let style = match p.get("style") {
        None | Some(Value::Null) => None,
        Some(Value::Object(style)) => Some(style.clone()),
        Some(_) => return Err(bad(SET_PRESET, "`style` must be an object, or null to delete the preset")),
    };
    let doc = &s.doc()?.doc;
    let mut settings = Settings::read(doc).map_err(|e| bad(SET_PRESET, e))?;
    match style {
        Some(mut style) => {
            style.remove("preset");
            settings.presets.insert(name.clone(), style);
        }
        None => {
            if let Some(ids) = users(doc).get(&name) {
                return Err(bad(SET_PRESET, format!("preset `{name}` is used by shapes {ids:?}; give them another style first")));
            }
            if settings.presets.remove(&name).is_none() {
                return Err(bad(SET_PRESET, format!("no style preset `{name}`")));
            }
        }
    }
    let redrawn = s.edit(|doc, _| {
        settings.write(doc).map_err(|e| bad(SET_PRESET, e))?;
        // A style the elements can't use is refused here, before anything changes.
        repair::redraw_where(doc, &|_, e| preset_of(e) == Some(name.as_str())).map_err(|e| bad(SET_PRESET, e))
    })?;
    Ok(json!({"name": name, "redrawn": redrawn.iter().map(|id| id.0).collect::<Vec<_>>()}))
}

fn bad(cmd: &str, msg: impl std::fmt::Display) -> EngineError {
    EngineError::BadParams { cmd: cmd.into(), msg: msg.to_string() }
}

fn check(s: &mut Session, _: &Value) -> deckcraft_engine::Result<Value> {
    let doc = &s.doc()?.doc;
    let findings = repair::scan(doc);
    let elements = doc.slides.iter().map(|slide| count(&slide.shapes)).sum::<usize>();
    let repairable = findings.iter().filter(|f| f.repairable()).count();
    Ok(json!({"elements": elements, "repairable": repairable, "findings": findings}))
}

/// The Edu elements among `shapes`, inside groups too.
fn count(shapes: &[deckcraft_engine::model::Shape]) -> usize {
    shapes.iter().map(|x| usize::from(edu_core::element::is_element(x) || edu_core::element::is_stripped(x)) + count(x.children())).sum()
}

fn label_elements(s: &mut Session, _: &Value) -> deckcraft_engine::Result<Value> {
    if edu_core::label::plan(&s.doc()?.doc).is_empty() {
        return Ok(json!({"labelled": []}));
    }
    let done = s.edit(|doc, _| Ok(edu_core::label::automatic_to_labels(doc)))?;
    Ok(json!({"labelled": done.iter().map(|id| id.0).collect::<Vec<_>>()}))
}

fn refresh(s: &mut Session, p: &Value) -> deckcraft_engine::Result<Value> {
    let only = ids(p, REFRESH)?;
    let findings = repair::scan(&s.doc()?.doc);
    if !findings.iter().any(|f| f.repairable() && only.as_ref().is_none_or(|ids| ids.contains(&f.id))) {
        return Ok(json!({"repaired": []}));
    }
    let done = s.edit(|doc, _| repair::repair(doc, &findings, only.as_deref()).map_err(|e| bad(REFRESH, e)))?;
    Ok(json!({"repaired": done.iter().map(|id| id.0).collect::<Vec<_>>()}))
}
