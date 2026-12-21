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
const DOCSETS: &str = "edu.docsets";
const DOCSET_SEARCH: &str = "edu.docsetSearch";
const SET_FOLDER: &str = "edu.docsSetFolder";
const PROVIDERS: &str = "edu.docsProviders";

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
            "{source: \"python\", env: tools.toml env | source: \"docset\", docset: name | source: \"command\", provider: [docs.providers] name, symbol, sections?: [title]} → {symbol, kind, version, style, text, sections: [title], converted, kept} (python runs the env's interpreter, which imports the symbol's module, waiting up to 2 minutes; docset only reads files; command runs the provider (man, --help) with the symbol, up to 30 s; desktop only)",
            lookup,
        ),
        spec(
            DOCSETS,
            "Docsets",
            "{} → {setting, folder, docsets: [{name, title}]} (`setting` as written in `[docs] docsets` of tools.toml, `folder` as read here; desktop only)",
            docsets,
        ),
        spec(PROVIDERS, "Documentation Commands", "{} → {providers: [{name, label, command}]} (`[docs.providers]` of tools.toml)", providers),
        spec(DOCSET_SEARCH, "Search a Docset", "{docset: name, query, limit?: 30} → {results: [{name, kind, path}]} (desktop only)", docset_search),
        spec(
            SET_FOLDER,
            "Set the Docsets Folder",
            "{path: folder with *.docset (Zeal's, Dash's…), empty to unset} → {folder, docsets: n} (saved as `[docs] docsets` in the user's tools.toml)",
            set_folder,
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
        "docset" => return docset_lookup(p, symbol),
        "command" => return command_lookup(p, symbol),
        other => return Err(bad(LOOKUP, format!("unknown source `{other}` (python, docset, command)"))),
    };
    let page = crate::normalize::page(&raw);
    page_result(p, &raw.symbol, raw.kind.as_deref(), raw.version.as_deref(), &page)
}

/// The command result for a page, cut to the asked `sections`.
fn page_result(p: &Value, symbol: &str, kind: Option<&str>, version: Option<&str>, page: &crate::normalize::Page) -> deckcraft_engine::Result<Value> {
    let wanted: Vec<String> =
        p.get("sections").and_then(Value::as_array).into_iter().flatten().filter_map(|s| s.as_str().map(str::to_string)).collect();
    let titles: Vec<String> = page::sections(&page.text).into_iter().map(|s| s.title).filter(|t| !t.is_empty()).collect();
    let text = if wanted.is_empty() { page.text.clone() } else { page::excerpt(&page.text, &wanted, None).0 };
    Ok(json!({
        "symbol": symbol, "kind": kind, "version": version, "style": page.style, "text": text,
        "sections": titles, "converted": page.converted, "kept": page.kept,
    }))
}

/// The docsets folder as written in `tools.toml`.
#[cfg(not(target_arch = "wasm32"))]
fn docsets_setting(cmd: &str) -> Result<String, EngineError> {
    let tools = edu_tools::config::load().map_err(|e| bad(cmd, e))?;
    tools.docs.docsets.ok_or_else(|| {
        bad(cmd, "no docsets folder is set: give one with `edu.docsSetFolder` (or `[docs] docsets` in tools.toml), e.g. Zeal's docset folder")
    })
}

/// The docsets folder as this system sees it (a Windows path through `/mnt/<drive>` on WSL).
#[cfg(not(target_arch = "wasm32"))]
fn docsets_folder(cmd: &str) -> Result<std::path::PathBuf, EngineError> {
    let dir = crate::source::docset::folder(&docsets_setting(cmd)?);
    deckcraft_engine::file_access::check_read(&dir.to_string_lossy()).map_err(|e| bad(cmd, e))?;
    Ok(dir)
}

#[cfg(not(target_arch = "wasm32"))]
fn docset_lookup(p: &Value, symbol: &str) -> deckcraft_engine::Result<Value> {
    use crate::source::docset;
    let dir = docsets_folder(LOOKUP)?;
    let ds = docset::find(&dir, text(LOOKUP, p, "docset")?).map_err(|e| bad(LOOKUP, e))?;
    let mut ctx = crate::normalize::Ctx::default();
    let (hit, doc) = docset::lookup(&ds, symbol, &mut ctx).map_err(|e| bad(LOOKUP, e))?;
    let page = crate::normalize::page_from_doc(&hit.name, Some(&format!("{} (docset)", ds.title)), &doc, "docset", ctx);
    page_result(p, &hit.name, Some(&hit.kind), None, &page)
}

/// A `[docs.providers]` command's output as a page (P5.3c).
#[cfg(not(target_arch = "wasm32"))]
fn command_lookup(p: &Value, symbol: &str) -> deckcraft_engine::Result<Value> {
    let provider = text(LOOKUP, p, "provider")?;
    let tools = edu_tools::config::load().map_err(|e| bad(LOOKUP, e))?;
    let (output, _) = crate::source::command::lookup(&tools, provider, symbol).map_err(|e| bad(LOOKUP, e))?;
    let doc = crate::normalize::man::doc(&output);
    let style = if doc.signatures.is_empty() && doc.brief.is_empty() { "plain" } else { "man" };
    let page = crate::normalize::page_from_doc(symbol, Some(&format!("{provider} (command)")), &doc, style, crate::normalize::Ctx::default());
    page_result(p, symbol, None, None, &page)
}

#[cfg(target_arch = "wasm32")]
fn command_lookup(_: &Value, _: &str) -> deckcraft_engine::Result<Value> {
    Err(bad(LOOKUP, "documentation commands run in the desktop app only"))
}

fn providers(_: &mut Session, _: &Value) -> deckcraft_engine::Result<Value> {
    let tools = edu_tools::config::load().map_err(|e| bad(PROVIDERS, e))?;
    let list: Vec<Value> = tools
        .docs
        .providers
        .iter()
        .map(|(name, r)| json!({"name": name, "label": r.label, "command": format!("{} {}", r.cmd.clone().unwrap_or_default(), r.args.join(" "))}))
        .collect();
    Ok(json!({"providers": list}))
}

#[cfg(target_arch = "wasm32")]
fn docset_lookup(_: &Value, _: &str) -> deckcraft_engine::Result<Value> {
    Err(bad(LOOKUP, "docsets are read by the desktop app only"))
}

#[cfg(not(target_arch = "wasm32"))]
fn docsets(_: &mut Session, _: &Value) -> deckcraft_engine::Result<Value> {
    let setting = docsets_setting(DOCSETS)?;
    let dir = docsets_folder(DOCSETS)?;
    let list = crate::source::docset::list(&dir).map_err(|e| bad(DOCSETS, e))?;
    Ok(
        json!({"setting": setting, "folder": dir.to_string_lossy(), "docsets": list.iter().map(|d| json!({"name": d.name, "title": d.title})).collect::<Vec<_>>()}),
    )
}

#[cfg(not(target_arch = "wasm32"))]
fn docset_search(_: &mut Session, p: &Value) -> deckcraft_engine::Result<Value> {
    use crate::source::docset;
    let dir = docsets_folder(DOCSET_SEARCH)?;
    let ds = docset::find(&dir, text(DOCSET_SEARCH, p, "docset")?).map_err(|e| bad(DOCSET_SEARCH, e))?;
    let limit = p.get("limit").and_then(Value::as_u64).map_or(30, |l| l.min(500) as usize);
    let hits = docset::search(&ds, text(DOCSET_SEARCH, p, "query")?, limit).map_err(|e| bad(DOCSET_SEARCH, e))?;
    Ok(json!({"results": hits.iter().map(|h| json!({"name": h.name, "kind": h.kind, "path": h.path})).collect::<Vec<_>>()}))
}

#[cfg(not(target_arch = "wasm32"))]
fn set_folder(_: &mut Session, p: &Value) -> deckcraft_engine::Result<Value> {
    let path = text(SET_FOLDER, p, "path")?.trim();
    let count = if path.is_empty() {
        0
    } else {
        let dir = crate::source::docset::folder(path);
        let n = crate::source::docset::list(&dir).map_err(|e| bad(SET_FOLDER, e))?.len();
        if n == 0 {
            return Err(bad(SET_FOLDER, format!("{} holds no docsets (folders named *.docset)", dir.display())));
        }
        n
    };
    let mut file =
        edu_tools::edit::ToolsFile::parse(&edu_tools::edit::read_user().map_err(|e| bad(SET_FOLDER, e))?).map_err(|e| bad(SET_FOLDER, e))?;
    file.set_docsets((!path.is_empty()).then_some(path)).map_err(|e| bad(SET_FOLDER, e))?;
    edu_tools::edit::save(&file.text()).map_err(|e| bad(SET_FOLDER, e))?;
    Ok(json!({"folder": path, "docsets": count}))
}

#[cfg(target_arch = "wasm32")]
fn docsets(_: &mut Session, _: &Value) -> deckcraft_engine::Result<Value> {
    Err(bad(DOCSETS, "docsets are read by the desktop app only"))
}

#[cfg(target_arch = "wasm32")]
fn docset_search(_: &mut Session, _: &Value) -> deckcraft_engine::Result<Value> {
    Err(bad(DOCSET_SEARCH, "docsets are read by the desktop app only"))
}

#[cfg(target_arch = "wasm32")]
fn set_folder(_: &mut Session, _: &Value) -> deckcraft_engine::Result<Value> {
    Err(bad(SET_FOLDER, "docsets are read by the desktop app only"))
}
