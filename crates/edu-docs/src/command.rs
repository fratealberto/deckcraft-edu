//! # command — the documentation commands
//!
//! Each command names the bundle folder (`path`) and opens it again, so they hold no state and
//! work the same from the window, the CLI and agents. Reading the folder is checked against the
//! automation read roots.

use std::path::Path;

use deckcraft_engine::cmd::{CommandSpec, always};
use deckcraft_engine::{EngineError, Session};
use serde_json::{Value, json};

use crate::bundle::Bundle;
use crate::{page, search};

const OPEN: &str = "edu.docsOpen";
const SEARCH: &str = "edu.docsSearch";
const PAGE: &str = "edu.docsPage";
const LOOKUP: &str = "edu.docsLookup";

pub(crate) fn specs() -> Vec<CommandSpec> {
    let spec =
        |id, label, params, run| CommandSpec { id, label, menu: &[], shortcut: None, params, enabled: always, run, journal: false, undoable: false };
    vec![
        spec(
            OPEN,
            "Open Documentation",
            "{path: bundle folder, parent?: id} → {library, library_version, generated, count, children: [{id, kind, summary}]} (the top level, or `parent`'s children)",
            open,
        ),
        spec(SEARCH, "Search Documentation", "{path, query, limit?: 20} → {results: [{id, kind, summary}]}", find),
        spec(
            PAGE,
            "Documentation Page",
            "{path, id, sections?: [title], max_lines?} → {id, kind, signatures, sections: [title], text, cut, links: [{id, known}]}",
            show,
        ),
        spec(
            LOOKUP,
            "Look Up Documentation",
            "{source: \"python\", env: tools.toml env, symbol: dotted name, sections?: [title]} → {symbol, kind, version, style, text, sections: [title], converted, kept} (runs the env's Python, which imports the symbol's module; waits up to 2 minutes; desktop only)",
            lookup,
        ),
    ]
}

fn bad(cmd: &str, msg: impl std::fmt::Display) -> EngineError {
    EngineError::BadParams { cmd: cmd.into(), msg: msg.to_string() }
}

fn text<'a>(cmd: &str, p: &'a Value, key: &str) -> Result<&'a str, EngineError> {
    p.get(key).and_then(Value::as_str).ok_or_else(|| bad(cmd, format!("`{key}` (a string) is required")))
}

fn bundle(cmd: &str, p: &Value) -> Result<Bundle, EngineError> {
    let path = text(cmd, p, "path")?;
    deckcraft_engine::file_access::check_read(path).map_err(|e| bad(cmd, e))?;
    Bundle::open(Path::new(path)).map_err(|e| bad(cmd, e))
}

fn brief(e: &crate::bundle::Entry) -> Value {
    json!({"id": e.id, "kind": e.kind, "summary": e.summary})
}

fn open(_: &mut Session, p: &Value) -> deckcraft_engine::Result<Value> {
    let b = bundle(OPEN, p)?;
    let parent = p.get("parent").and_then(Value::as_str);
    let m = &b.manifest;
    Ok(json!({
        "library": m.library, "library_version": m.library_version, "generated": m.generated, "count": m.entries.len(),
        "children": b.children(parent).into_iter().map(brief).collect::<Vec<_>>(),
    }))
}

fn find(_: &mut Session, p: &Value) -> deckcraft_engine::Result<Value> {
    let b = bundle(SEARCH, p)?;
    let query = text(SEARCH, p, "query")?;
    let limit = p.get("limit").and_then(Value::as_u64).map_or(20, |l| l.min(500) as usize);
    Ok(json!({"results": search::search(&b.manifest.entries, query, limit).into_iter().map(brief).collect::<Vec<_>>()}))
}

fn show(_: &mut Session, p: &Value) -> deckcraft_engine::Result<Value> {
    let b = bundle(PAGE, p)?;
    let id = text(PAGE, p, "id")?;
    let e = b.entry(id).ok_or_else(|| bad(PAGE, format!("no entry `{id}` in the bundle")))?;
    let full = b.page(id).map_err(|e| bad(PAGE, e))?;
    let wanted: Vec<String> =
        p.get("sections").and_then(Value::as_array).into_iter().flatten().filter_map(|s| s.as_str().map(str::to_string)).collect();
    let max_lines = p.get("max_lines").and_then(Value::as_u64).map(|m| m as usize);
    let (excerpt, cut) = page::excerpt(&full, &wanted, max_lines);
    let titles: Vec<String> = page::sections(&full).into_iter().map(|s| s.title).filter(|t| !t.is_empty()).collect();
    let links: Vec<Value> = page::links(&full).into_iter().map(|l| json!({"known": b.entry(&l).is_some(), "id": l})).collect();
    Ok(json!({"id": e.id, "kind": e.kind, "signatures": e.signatures, "sections": titles, "text": excerpt, "cut": cut, "links": links}))
}

fn lookup(_: &mut Session, p: &Value) -> deckcraft_engine::Result<Value> {
    let symbol = text(LOOKUP, p, "symbol")?;
    let raw = match text(LOOKUP, p, "source")? {
        "python" => {
            let env = text(LOOKUP, p, "env")?;
            let tools = edu_tools::config::load().map_err(|e| bad(LOOKUP, e))?;
            crate::source::python::lookup(&tools, env, symbol).map_err(|e| bad(LOOKUP, e))?
        }
        other => return Err(bad(LOOKUP, format!("unknown source `{other}` (python)"))),
    };
    let page = crate::normalize::page(&raw);
    let wanted: Vec<String> =
        p.get("sections").and_then(Value::as_array).into_iter().flatten().filter_map(|s| s.as_str().map(str::to_string)).collect();
    let titles: Vec<String> = page::sections(&page.text).into_iter().map(|s| s.title).filter(|t| !t.is_empty()).collect();
    let text = if wanted.is_empty() { page.text.clone() } else { page::excerpt(&page.text, &wanted, None).0 };
    Ok(json!({
        "symbol": raw.symbol, "kind": raw.kind, "version": raw.version, "style": page.style, "text": text,
        "sections": titles, "converted": page.converted, "kept": page.kept,
    }))
}
