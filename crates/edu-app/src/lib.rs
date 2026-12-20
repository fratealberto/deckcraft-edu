//! # edu-app — DeckCraft Edu as the apps see it
//!
//! ## What it does
//! One [`register`] call makes every Edu element kind and command known; the desktop, CLI and web
//! apps call it at the top of `main`. The crate also holds the commands that work on all kinds:
//! - `edu.check` lists the Edu elements whose pictures are out of date (lost SVG, resized or
//!   cropped in another app, old payload version) and those that can't be read;
//! - `edu.refresh` redraws them from their payloads, in one undo step.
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

use deckcraft_engine::cmd::{CommandSpec, has_doc};
use deckcraft_engine::model::ShapeId;
use deckcraft_engine::{EngineError, Session};
use edu_core::repair;
use serde_json::{Value, json};

const CHECK: &str = "edu.check";
const REFRESH: &str = "edu.refresh";

/// Make every Edu kind and command known. Call it once, before the first command runs.
pub fn register() -> Result<(), &'static str> {
    edu_code::register()?;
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
    ]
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

fn refresh(s: &mut Session, p: &Value) -> deckcraft_engine::Result<Value> {
    let only = match p.get("ids").filter(|v| !v.is_null()) {
        None => None,
        Some(v) => {
            let id = |v: &Value| v.as_u64().and_then(|n| u32::try_from(n).ok()).map(ShapeId);
            let ids = v.as_array().and_then(|a| a.iter().map(id).collect::<Option<Vec<_>>>());
            Some(ids.ok_or_else(|| bad(REFRESH, "`ids` must be a list of shape ids"))?)
        }
    };
    let findings = repair::scan(&s.doc()?.doc);
    if !findings.iter().any(|f| f.repairable() && only.as_ref().is_none_or(|ids| ids.contains(&f.id))) {
        return Ok(json!({"repaired": []}));
    }
    let done = s.edit(|doc, _| repair::repair(doc, &findings, only.as_deref()).map_err(|e| bad(REFRESH, e)))?;
    Ok(json!({"repaired": done.iter().map(|id| id.0).collect::<Vec<_>>()}))
}
