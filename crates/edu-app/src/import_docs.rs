//! # import_docs — put a documentation page on the slide, and reimport it (F6, P5.4, D-061)
//!
//! ## What it does
//! - `edu.importDocs {source, symbol, env | docset, sections?, highlight?, rect?}` looks the
//!   symbol up (`edu.docsLookup`) and inserts the page as an `edu.docs` element
//!   (`edu.insertDocs`) with its `origin`, in one undo step. A page longer than an element holds
//!   (`edu_markdown::kind::MAX_TEXT`) keeps its whole sections that fit and says which it left out.
//! - `edu.docsReimport {id, confirm?}` looks the element's `origin` up again. Without `confirm` it
//!   only answers what would change (lines added and removed), since the new page replaces hand
//!   edits; with it, it replaces the text and keeps highlights, style and window.
//!
//! Both run a lookup only when called: never on open (C5). A Python lookup runs an interpreter of
//! the user's `tools.toml`, chosen by the caller.
//!
//! ## Libraries used and why
//! `edu-docs` (`page::sections`), `edu-markdown` (the kind and its limit), `chrono` (the import's
//! date, desktop only: the web build has no lookup and no clock).
//!
//! ## Rust concepts used here
//! - `#[cfg(target_arch = "wasm32")]` gives a function two bodies, one per target.

use std::collections::BTreeSet;

use deckcraft_engine::cmd::{CommandSpec, has_doc, has_slide};
use deckcraft_engine::{EngineError, Session};
use edu_core::element;
use edu_markdown::kind::{DOCS_KIND, MAX_TEXT};
use serde_json::{Map, Value, json};

const IMPORT: &str = "edu.importDocs";
const REIMPORT: &str = "edu.docsReimport";
/// Room kept under the limit for the note about left-out sections.
const NOTE_ROOM: usize = 1024;
/// Changed lines listed by a reimport's answer, each way.
const DIFF_LINES: usize = 20;

pub(crate) fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec {
            id: IMPORT,
            label: "Import Documentation",
            menu: &[],
            shortcut: None,
            params: "{source: \"python\", env: tools.toml env | source: \"docset\", docset: name | source: \"command\", provider: [docs.providers] name, symbol, sections?: [title], text?: the page as edited (replaces the looked-up text), highlight?: [word], rect?: [x,y,w,h], size?, font?, theme?, preset? (as edu.insertMarkdown)} → {id, symbol, version, sections: [title], left_out: [title], formulas} (looks the symbol up, as edu.docsLookup, and inserts the page as an edu.docs element; desktop only)",
            enabled: has_slide,
            run: import,
            journal: true,
            undoable: true,
        },
        CommandSpec {
            id: REIMPORT,
            label: "Reimport Documentation",
            menu: &[],
            shortcut: None,
            params: "{id: edu.docs element, confirm?: bool} → {changed, added: [line], removed: [line], replaced} (looks its origin up again; replaces the text, hand edits included, only with confirm)",
            enabled: has_doc,
            run: reimport,
            journal: true,
            undoable: true,
        },
    ]
}

fn bad(cmd: &str, msg: impl std::fmt::Display) -> EngineError {
    EngineError::BadParams { cmd: cmd.into(), msg: msg.to_string() }
}

/// The import's date (UTC, RFC 3339), where there is a clock.
#[cfg(not(target_arch = "wasm32"))]
fn now() -> Option<String> {
    Some(chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true))
}

#[cfg(target_arch = "wasm32")]
fn now() -> Option<String> {
    None
}

/// `text` cut to what an element holds: its first sections, whole, and a note naming the
/// sections left out. A first section too long by itself is cut at a line.
pub(crate) fn cap(text: &str, limit: usize) -> (String, Vec<String>) {
    if text.len() <= limit {
        return (text.to_string(), vec![]);
    }
    let room = limit.saturating_sub(NOTE_ROOM);
    let (mut out, mut left_out) = (String::new(), Vec::new());
    for s in edu_docs::page::sections(text) {
        let part = if s.title.is_empty() { s.body.clone() } else { format!("## {}\n{}", s.title, s.body) };
        if left_out.is_empty() && out.len() + part.len() <= room {
            out.push_str(&part);
        } else {
            left_out.push(if s.title.is_empty() { "(introduction)".to_string() } else { s.title });
        }
    }
    if out.is_empty() {
        for line in text.lines() {
            if out.len() + line.len() + 1 > room {
                break;
            }
            out.push_str(line);
            out.push('\n');
        }
    }
    let note = format!("\n\n*Page cut to fit the slide. Left out: {}. Import fewer sections to see them.*\n", left_out.join(", "));
    out.push_str(&note);
    (out, left_out)
}

/// The `edu.docsLookup` parameters an import or an `origin` names.
fn lookup_params(cmd: &str, source: &str, tool: &str, symbol: &str, sections: &Value) -> Result<Value, EngineError> {
    let mut p = json!({"source": source, "symbol": symbol, "sections": sections});
    match source {
        "python" => p["env"] = json!(tool),
        "docset" => p["docset"] = json!(tool),
        "command" => p["provider"] = json!(tool),
        other => return Err(bad(cmd, format!("unknown source `{other}` (python, docset, command)"))),
    }
    Ok(p)
}

fn origin(source: &str, tool: &str, page: &Value, sections: &Value) -> Value {
    let mut o = Map::new();
    o.insert("source".into(), json!(source));
    o.insert("tool".into(), json!(tool));
    o.insert("symbol".into(), page["symbol"].clone());
    if let Some(v) = page["version"].as_str() {
        o.insert("version".into(), json!(v));
    }
    if sections.as_array().is_some_and(|a| !a.is_empty()) {
        o.insert("sections".into(), sections.clone());
    }
    if let Some(d) = now() {
        o.insert("imported".into(), json!(d));
    }
    Value::Object(o)
}

fn import(s: &mut Session, p: &Value) -> deckcraft_engine::Result<Value> {
    let get = |k: &str| p.get(k).and_then(Value::as_str).filter(|v| !v.is_empty());
    let source = get("source").ok_or_else(|| bad(IMPORT, "`source` is required (python, docset, command)"))?;
    let symbol = get("symbol").ok_or_else(|| bad(IMPORT, "`symbol` is required"))?;
    let key = match source {
        "docset" => "docset",
        "command" => "provider",
        _ => "env",
    };
    let tool = get(key).ok_or_else(|| bad(IMPORT, "`env` (python), `docset` or `provider` (command) is required"))?;
    let sections = p.get("sections").cloned().unwrap_or_else(|| json!([]));
    let page = s.execute("edu.docsLookup", &lookup_params(IMPORT, source, tool, symbol, &sections)?)?;
    // The page as the user edited it before inserting (UX30), else as looked up.
    let given = p.get("text").and_then(Value::as_str).filter(|v| !v.trim().is_empty());
    let (text, left_out) = cap(given.unwrap_or_else(|| page["text"].as_str().unwrap_or_default()), MAX_TEXT);
    let mut insert = json!({"text": text, "origin": origin(source, tool, &page, &sections)});
    for key in ["highlight", "rect", "size", "font", "theme", "preset"] {
        if let Some(v) = p.get(key).filter(|v| !v.is_null()) {
            insert[key] = v.clone();
        }
    }
    let done = s.execute("edu.insertDocs", &insert)?;
    Ok(json!({
        "id": done["id"], "symbol": page["symbol"], "version": page["version"], "sections": page["sections"],
        "left_out": left_out, "formulas": done["formulas"],
    }))
}

fn reimport(s: &mut Session, p: &Value) -> deckcraft_engine::Result<Value> {
    let id = p.get("id").and_then(Value::as_u64).and_then(|n| u32::try_from(n).ok()).ok_or_else(|| bad(REIMPORT, "`id` (a shape id) is required"))?;
    let shape = s.doc()?.current_slide().and_then(|sl| sl.shapes.iter().find(|x| x.id.0 == id)).cloned();
    let data = shape
        .as_ref()
        .and_then(|x| element::read(x).ok().flatten())
        .filter(|e| e.kind == DOCS_KIND)
        .map(|e| e.data)
        .ok_or_else(|| bad(REIMPORT, format!("shape {id} is not a documentation page on the current slide")))?;
    let o = &data["origin"];
    let field = |k: &str| o[k].as_str().unwrap_or_default().to_string();
    let (source, tool, symbol) = (field("source"), field("tool"), field("symbol"));
    if symbol.is_empty() {
        return Err(bad(REIMPORT, "the page has no origin to import it from again"));
    }
    let sections = o.get("sections").cloned().unwrap_or_else(|| json!([]));
    let page = s.execute("edu.docsLookup", &lookup_params(REIMPORT, &source, &tool, &symbol, &sections)?)?;
    let (text, _) = cap(page["text"].as_str().unwrap_or_default(), MAX_TEXT);
    let old = data["text"].as_str().unwrap_or_default();
    let (was, fresh): (BTreeSet<&str>, BTreeSet<&str>) = (old.lines().collect(), text.lines().collect());
    let (added, removed) = (only_in(&fresh, &was), only_in(&was, &fresh));
    let changed = text.trim_end() != old.trim_end();
    let replaced = changed && p.get("confirm").and_then(Value::as_bool) == Some(true);
    if replaced {
        s.execute("edu.updateMarkdown", &json!({"id": id, "text": text, "origin": origin(&source, &tool, &page, &sections)}))?;
    }
    Ok(json!({"changed": changed, "added": added, "removed": removed, "replaced": replaced}))
}

/// The non-blank lines of `a` that `b` lacks (the first few).
fn only_in<'a>(a: &BTreeSet<&'a str>, b: &BTreeSet<&'a str>) -> Vec<&'a str> {
    a.difference(b).filter(|l| !l.trim().is_empty()).take(DIFF_LINES).copied().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_page_keeps_whole_first_sections_and_names_the_rest() {
        let body = "word ".repeat(400);
        let page = format!("# f\n\n## Signature\n{body}\n## Parameters\n{body}\n## Notes\n{body}\n");
        let (text, left_out) = cap(&page, 2 * body.len() + 1500);
        assert!(text.contains("## Signature") && !text.contains("## Notes"), "{text}");
        assert!(text.len() <= 2 * body.len() + 1500);
        assert!(left_out.contains(&"Notes".to_string()) && text.contains("Left out: "), "{left_out:?}");
        assert_eq!(cap("short", 100), ("short".to_string(), vec![]), "a page that fits is kept as is");
    }
}
