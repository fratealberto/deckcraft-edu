//! # deck_tools — a copy of the tools a deck uses, and importing it (F4, C5, D-056)
//!
//! ## What it does
//! A deck that runs code names runners and environments of *someone's* `tools.toml`. So that it
//! still runs on another computer, the deck can carry a copy of those entries:
//! - `edu.embedTools` copies the entries the deck's consoles and launch buttons use (with the
//!   environments their runners default to) from the user's file into the deck's Edu settings
//!   (`EDU_SETTINGS` → `tools`), as one undo step. Entries already in the copy are replaced by
//!   the user's of the same name and otherwise kept, so embedding never loses a deck's tool.
//! - `edu.deckTools` lists the copy, each entry marked `missing` (the user has no entry of that
//!   name), `same` or `different`, with the command line it would run.
//! - `edu.importTools {entries, confirm: true}` writes chosen entries of the copy into the user's
//!   `tools.toml`. It refuses without `confirm` and does not replace a different entry of the
//!   same name unless `replace` is set: the copy comes from the deck's author, and a runner is a
//!   program that will run on this computer (C5).
//!
//! - `edu.trustDeckTools {confirm: true, copy?: bool}` lets runs use the copy's entries the
//!   user lacks, for this deck only (D-059, D-070), after the user has seen their commands;
//!   nothing is written to `tools.toml` unless `copy` asks for it. The choice is remembered in
//!   `trust.json` ([`crate::trust`]) so the same copy is trusted at the next open.
//! - `edu.trustSettings {remember?: bool, forget?: true}` reads or changes that memory.
//!
//! - `edu.embedToolsFrom {path, confirm?}` reads another `tools.toml` (a colleague's, the
//!   course's) and adds all its entries to the deck's copy, replacing entries of the same name;
//!   the user's file is not touched. Without `confirm` it only lists the entries and their command
//!   lines; with it, it writes them (one undo step) and lets this open deck use them, since the
//!   user has just seen what they run (UX8).
//!
//! Runs read [`tools_for`]: the user's file, plus, once the deck is trusted, the copy's entries
//! the user lacks (the user's entry wins on a name both have: it has this computer's paths). A
//! changed copy (another SHA-256) needs a new confirmation. Without `tools.toml` the trusted copy is enough.
//!
//! ## Libraries used and why
//! `edu-core` settings (the deck-level tag), `edu-tools` (types, edit, save).
//!
//! ## Rust concepts used here
//! - `BTreeSet` gathers names without duplicates, sorted, so the copy is written the same way
//!   every time.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Mutex, PoisonError};

use deckcraft_engine::cmd::{CommandSpec, always, has_doc};
use deckcraft_engine::model::Presentation;
use deckcraft_engine::{EngineError, Session};
use edu_core::element;
use edu_core::settings::Settings;
use edu_tools::config::{self, Env, Runner, Tools};
use edu_tools::edit::{self, ToolsFile};
use serde_json::{Map, Value, json};

use crate::command::bad;
use crate::kind::{self as console, ConsoleData};
use crate::launch::{self, LaunchData};

const EMBED: &str = "edu.embedTools";
const LIST: &str = "edu.deckTools";
const IMPORT: &str = "edu.importTools";
const TRUST: &str = "edu.trustDeckTools";
const FROM: &str = "edu.embedToolsFrom";
const SETTINGS: &str = "edu.trustSettings";
/// The key of the copy in the deck's Edu settings.
const KEY: &str = "tools";

pub(crate) fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec {
            id: EMBED,
            label: "Embed Tools in Presentation",
            menu: &[],
            shortcut: None,
            params: "{} → {runners: [name], envs: [name], kept: [name], unknown: [name]} (copies the entries the deck uses from tools.toml into the deck; the deck's own entries you lack are kept)",
            enabled: has_doc,
            run: embed,
            journal: true,
            undoable: true,
        },
        CommandSpec {
            id: FROM,
            label: "Import Tools from File",
            menu: &[],
            shortcut: None,
            params: "{path, confirm?: bool} → {entries: [{section, name, command}], embedded: bool} (adds a tools.toml's entries to the presentation's copy, not to your tools.toml; without confirm only lists them)",
            enabled: has_doc,
            run: embed_from,
            journal: true,
            undoable: true,
        },
        CommandSpec {
            id: LIST,
            label: "Presentation Tools",
            menu: &[],
            shortcut: None,
            params: "{} → {entries: [{section, name, state: missing|same|different, command, entry}]}",
            enabled: has_doc,
            run: list,
            journal: false,
            undoable: false,
        },
        CommandSpec {
            id: TRUST,
            label: "Use Presentation Tools",
            menu: &[],
            shortcut: None,
            params: "{confirm: true, copy?: bool} → {trusted: [name], imported?: [name], warning?} (runs may use the presentation's tools you lack, for this presentation only, remembered unless edu.trustSettings turned that off; copy also writes them into tools.toml)",
            enabled: has_doc,
            run: trust_cmd,
            journal: false,
            undoable: false,
        },
        CommandSpec {
            id: SETTINGS,
            label: "Trusted Presentations",
            menu: &[],
            shortcut: None,
            params: "{remember?: bool, forget?: true} → {remember, remembered, forgotten?} (whether enabled presentation tools are remembered across restarts; forget empties the list)",
            enabled: always,
            run: settings_cmd,
            journal: false,
            undoable: false,
        },
        CommandSpec {
            id: IMPORT,
            label: "Import Presentation Tools",
            menu: &[],
            shortcut: None,
            params: "{entries: [{section: envs|runners, name}], confirm: true, replace?: bool} → {imported: [name], path} (writes them into tools.toml)",
            enabled: always,
            run: import,
            journal: false,
            undoable: false,
        },
    ]
}

/// Document uid → hash of the copy the user agreed to use while the app runs.
static TRUSTED: Mutex<BTreeMap<u64, String>> = Mutex::new(BTreeMap::new());

fn trusted() -> std::sync::MutexGuard<'static, BTreeMap<u64, String>> {
    TRUSTED.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The copy's hash, the same for the same entries (an empty section counts as none).
fn hash(copy: &Map<String, Value>) -> String {
    let mut copy = copy.clone();
    copy.retain(|_, v| v.as_object().is_none_or(|m| !m.is_empty()));
    edu_code::file::hash(&Value::Object(copy).to_string())
}

/// Whether the user enabled this copy: for document `uid` in this run, or remembered.
fn is_trusted(uid: u64, copy: &Map<String, Value>) -> bool {
    let h = hash(copy);
    trusted().get(&uid) == Some(&h) || crate::trust::knows(&h)
}

/// The copy as tools (entries that don't read are left out: they can't run anyway).
fn copy_tools(copy: &Map<String, Value>) -> Tools {
    let mut t = Tools::default();
    for (name, e) in copy.get("envs").and_then(Value::as_object).into_iter().flatten() {
        if let Ok(env) = serde_json::from_value::<Env>(e.clone()) {
            t.envs.insert(name.clone(), env);
        }
    }
    for (name, r) in copy.get("runners").and_then(Value::as_object).into_iter().flatten() {
        if let Ok(runner) = serde_json::from_value::<Runner>(r.clone()) {
            t.runners.insert(name.clone(), runner);
        }
    }
    t
}

/// The tools runs of document `uid` use: the user's, plus the deck's copy's entries the user
/// lacks once the user trusted that copy.
pub fn tools_for(uid: u64, doc: &Presentation) -> Result<Tools, String> {
    let mut tools = config::load().map_err(|e| e.to_string())?;
    let Ok(copy) = copy(doc) else { return Ok(tools) };
    if copy.is_empty() || !is_trusted(uid, &copy) {
        return Ok(tools);
    }
    let deck = copy_tools(&copy);
    for (name, env) in deck.envs {
        tools.envs.entry(name).or_insert(env);
    }
    for (name, runner) in deck.runners {
        tools.runners.entry(name).or_insert(runner);
    }
    Ok(tools)
}

/// The copy's entries the user lacks, with their command lines, while the deck is not trusted:
/// what to show before asking to use them. Empty when there is nothing to confirm.
pub fn pending(uid: u64, doc: &Presentation) -> Vec<(String, String)> {
    let Ok(copy) = copy(doc) else { return vec![] };
    if copy.is_empty() || is_trusted(uid, &copy) {
        return vec![];
    }
    let user = config::load().unwrap_or_default();
    let mut out = Vec::new();
    for section in edit::SECTIONS {
        for (name, entry) in copy.get(section).and_then(Value::as_object).into_iter().flatten() {
            let have = if section == "envs" { user.envs.contains_key(name) } else { user.runners.contains_key(name) };
            if !have {
                out.push((name.clone(), command_line(section, entry)));
            }
        }
    }
    out
}

/// Let runs of document `uid` use its copy (the user saw its commands and agreed), and remember
/// the copy for the next open. It applies now even when remembering fails (the error says why).
pub fn trust(uid: u64, doc: &Presentation) -> Result<(), String> {
    let Ok(copy) = copy(doc) else { return Ok(()) };
    let h = hash(&copy);
    trusted().insert(uid, h.clone());
    crate::trust::add(&h)
}

/// The runner and environment names the deck's code blocks, consoles and launch buttons name. A launch button
/// without a runner uses the user's runner for its file's extension, when there is one.
fn used(doc: &Presentation, tools: &Tools) -> (BTreeSet<String>, BTreeSet<String>) {
    let (mut runners, mut envs) = (BTreeSet::new(), BTreeSet::new());
    for shape in doc.slides.iter().flat_map(|s| s.shapes.iter()) {
        let Ok(Some(e)) = element::read(shape) else { continue };
        let (runner, env) = match e.kind.as_str() {
            console::KIND => match serde_json::from_value::<ConsoleData>(e.data) {
                Ok(d) => (d.runner, d.env),
                Err(_) => continue,
            },
            // A block's own runner and environment (UX2), which its launch buttons use too.
            edu_code::kind::KIND => match serde_json::from_value::<edu_code::kind::CodeData>(e.data) {
                Ok(d) => (d.runner, Some(d.env).filter(|e| !e.is_empty())),
                Err(_) => continue,
            },
            launch::KIND => match serde_json::from_value::<LaunchData>(e.data) {
                Ok(d) if d.block.is_some() => (d.runner, d.env),
                Ok(d) if d.runner.is_empty() => {
                    let ext = std::path::Path::new(&d.file).extension().map(|x| x.to_string_lossy().into_owned()).unwrap_or_default();
                    (tools.runner_for(&[ext.as_str()]).map(|(n, _)| n.to_string()).unwrap_or_default(), d.env)
                }
                Ok(d) => (d.runner, d.env),
                Err(_) => continue,
            },
            _ => continue,
        };
        if let Some(default) = tools.runners.get(&runner).and_then(|r| r.default_env.clone()) {
            envs.insert(default);
        }
        if !runner.is_empty() {
            runners.insert(runner);
        }
        envs.extend(env);
    }
    (runners, envs)
}

/// The deck's copy: `{envs: {…}, runners: {…}}`.
fn copy(doc: &Presentation) -> Result<Map<String, Value>, String> {
    let settings = Settings::read(doc).map_err(|e| e.to_string())?;
    Ok(settings.other.get(KEY).and_then(Value::as_object).cloned().unwrap_or_default())
}

fn embed(s: &mut Session, _: &Value) -> deckcraft_engine::Result<Value> {
    let tools = config::parse(&edit::read_user().map_err(|e| bad(EMBED, e))?).map_err(|e| bad(EMBED, e))?;
    let doc = &s.doc()?.doc;
    let (runners, envs) = used(doc, &tools);
    // Start from the deck's copy: an entry the user lacks stays (it can't be made again here).
    let mut copy = copy(doc).map_err(|e| bad(EMBED, e))?;
    let (mut written, mut kept, mut unknown) = (Vec::new(), Vec::new(), Vec::new());
    for (section, names) in [("runners", &runners), ("envs", &envs)] {
        let target = copy.entry(section).or_insert_with(|| json!({}));
        let Some(target) = target.as_object_mut() else { continue };
        for name in names {
            let mine = if section == "envs" {
                tools.envs.get(name).and_then(|e| serde_json::to_value(e).ok())
            } else {
                tools.runners.get(name).and_then(|r| serde_json::to_value(r).ok())
            };
            match mine {
                Some(entry) => {
                    target.insert(name.clone(), entry);
                    written.push(json!({"section": section, "name": name}));
                }
                None if target.contains_key(name) => kept.push(name.clone()),
                None => unknown.push(name.clone()),
            }
        }
    }
    let names = |section: &str| written.iter().filter(|w| w["section"] == section).map(|w| w["name"].clone()).collect::<Vec<_>>();
    let answer = json!({"runners": names("runners"), "envs": names("envs"), "kept": kept, "unknown": unknown});
    copy.retain(|_, v| v.as_object().is_some_and(|m| !m.is_empty()));
    let mut settings = Settings::read(doc).map_err(|e| bad(EMBED, e))?;
    if copy.is_empty() {
        settings.other.remove(KEY);
    } else {
        settings.other.insert(KEY.into(), Value::Object(copy));
    }
    s.edit(|doc, _| settings.write(doc).map_err(|e| bad(EMBED, e)))?;
    Ok(answer)
}

fn embed_from(s: &mut Session, p: &Value) -> deckcraft_engine::Result<Value> {
    let path = p.get("path").and_then(Value::as_str).filter(|p| !p.is_empty()).ok_or_else(|| bad(FROM, "`path` is required"))?;
    let bytes = deckcraft_engine::io::read_file(path).map_err(|e| bad(FROM, e))?;
    let text = String::from_utf8(bytes).map_err(|_| bad(FROM, format!("{path} is not UTF-8 text")))?;
    let tools = config::parse(&text).map_err(|e| bad(FROM, format!("{path}: {e}")))?;
    let mut copy = copy(&s.doc()?.doc).map_err(|e| bad(FROM, e))?;
    let mut listed = Vec::new();
    // The copy carries what runs need; renderers stay in the user's file.
    for section in ["envs", "runners"] {
        let entries: Map<String, Value> = if section == "envs" {
            tools.envs.iter().filter_map(|(n, e)| Some((n.clone(), serde_json::to_value(e).ok()?))).collect()
        } else {
            tools.runners.iter().filter_map(|(n, r)| Some((n.clone(), serde_json::to_value(r).ok()?))).collect()
        };
        let target = copy.entry(section).or_insert_with(|| json!({}));
        for (name, entry) in entries {
            listed.push(json!({"section": section, "name": name, "command": command_line(section, &entry)}));
            if let Some(t) = target.as_object_mut() {
                t.insert(name, entry);
            }
        }
    }
    if listed.is_empty() {
        return Err(bad(FROM, format!("{path} has no [envs] or [runners] entries")));
    }
    if p.get("confirm").and_then(Value::as_bool) != Some(true) {
        return Ok(json!({"entries": listed, "embedded": false}));
    }
    let mut settings = Settings::read(&s.doc()?.doc).map_err(|e| bad(FROM, e))?;
    settings.other.insert(KEY.into(), Value::Object(copy));
    s.edit(|doc, _| settings.write(doc).map_err(|e| bad(FROM, e)))?;
    let d = s.doc()?;
    let remembered = trust(d.uid, &d.doc);
    Ok(json!({"entries": listed, "embedded": true, "warning": remembered.err()}))
}

/// The command line an entry stands for, to show before importing it.
fn command_line(section: &str, entry: &Value) -> String {
    let words = |key: &str| {
        entry.get(key).and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(" ")).unwrap_or_default()
    };
    let text = |key: &str| entry.get(key).and_then(Value::as_str).unwrap_or_default().to_string();
    let line = if section == "envs" { format!("{} {}", words("activate"), text("python")) } else { format!("{} {}", text("cmd"), words("args")) };
    let vars = entry
        .get("env_vars")
        .and_then(Value::as_object)
        .map(|m| m.iter().map(|(k, v)| format!("{k}={} ", v.as_str().unwrap_or_default())).collect::<String>())
        .unwrap_or_default();
    format!("{vars}{}", line.trim())
}

/// Each entry of the copy, with its state against the user's file.
fn entries(doc: &Presentation, tools: &Tools) -> Result<Vec<Value>, String> {
    let copy = copy(doc)?;
    let mut out = Vec::new();
    for section in edit::SECTIONS {
        for (name, entry) in copy.get(section).and_then(Value::as_object).into_iter().flatten() {
            let mine = if section == "envs" {
                tools.envs.get(name).and_then(|e| serde_json::to_value(e).ok())
            } else {
                tools.runners.get(name).and_then(|r| serde_json::to_value(r).ok())
            };
            let state = match mine {
                None => "missing",
                Some(m) if same(section, &m, entry) => "same",
                Some(_) => "different",
            };
            out.push(json!({"section": section, "name": name, "state": state, "command": command_line(section, entry), "entry": entry}));
        }
    }
    Ok(out)
}

/// Whether two entries are equal once read into their type (so defaults compare equal).
fn same(section: &str, a: &Value, b: &Value) -> bool {
    if section == "envs" {
        serde_json::from_value::<Env>(a.clone()).ok() == serde_json::from_value::<Env>(b.clone()).ok()
    } else {
        serde_json::from_value::<Runner>(a.clone()).ok() == serde_json::from_value::<Runner>(b.clone()).ok()
    }
}

fn user_tools(cmd: &str) -> Result<(String, Tools), EngineError> {
    let text = edit::read_user().map_err(|e| bad(cmd, e))?;
    let tools = config::parse(&text).map_err(|e| bad(cmd, e))?;
    Ok((text, tools))
}

fn list(s: &mut Session, _: &Value) -> deckcraft_engine::Result<Value> {
    let (_, tools) = user_tools(LIST)?;
    Ok(json!({"entries": entries(&s.doc()?.doc, &tools).map_err(|e| bad(LIST, e))?}))
}

/// The deck's entries the user lacks and has not agreed to use, for a hint when a run can't
/// find its runner.
pub(crate) fn missing_hint(uid: u64, doc: &Presentation) -> Option<String> {
    let names: Vec<String> = pending(uid, doc).into_iter().map(|(n, _)| n).collect();
    (!names.is_empty()).then(|| {
        format!(
            " (the presentation carries tools you don't have: {}; use them after reviewing their commands, in the Tools pane or with edu.trustDeckTools)",
            names.join(", ")
        )
    })
}

fn trust_cmd(s: &mut Session, p: &Value) -> deckcraft_engine::Result<Value> {
    if p.get("confirm").and_then(Value::as_bool) != Some(true) {
        return Err(bad(TRUST, "using the presentation's tools needs `confirm: true`, after showing the user their commands (edu.deckTools)"));
    }
    let d = s.doc()?;
    let (uid, names): (u64, Vec<String>) = (d.uid, pending(d.uid, &d.doc).into_iter().map(|(n, _)| n).collect());
    let warning = trust(uid, &s.doc()?.doc).err();
    if p.get("copy").and_then(Value::as_bool) != Some(true) {
        return Ok(json!({"trusted": names, "warning": warning}));
    }
    let imported = copy_missing(&s.doc()?.doc).map_err(|e| bad(TRUST, e))?;
    Ok(json!({"trusted": names, "imported": imported, "warning": warning}))
}

fn settings_cmd(_: &mut Session, p: &Value) -> deckcraft_engine::Result<Value> {
    if let Some(on) = p.get("remember").and_then(Value::as_bool) {
        crate::trust::set_remember(on).map_err(|e| bad(SETTINGS, e))?;
    }
    let forgotten = if p.get("forget").and_then(Value::as_bool) == Some(true) {
        trusted().clear();
        Some(crate::trust::forget().map_err(|e| bad(SETTINGS, e))?)
    } else {
        None
    };
    let (remember, remembered) = crate::trust::state();
    Ok(json!({"remember": remember, "remembered": remembered, "forgotten": forgotten}))
}

fn import(s: &mut Session, p: &Value) -> deckcraft_engine::Result<Value> {
    if p.get("confirm").and_then(Value::as_bool) != Some(true) {
        return Err(bad(IMPORT, "importing tools needs `confirm: true`, after showing the user their commands (edu.deckTools)"));
    }
    let replace = p.get("replace").and_then(Value::as_bool).unwrap_or(false);
    let wanted = p.get("entries").and_then(Value::as_array).ok_or_else(|| bad(IMPORT, "`entries` must be a list of {section, name}"))?;
    let wanted: Vec<(String, String)> =
        wanted.iter().map(|w| (w["section"].as_str().unwrap_or_default().to_string(), w["name"].as_str().unwrap_or_default().to_string())).collect();
    let (imported, path) = import_entries(&s.doc()?.doc, &wanted, replace).map_err(|e| bad(IMPORT, e))?;
    Ok(json!({"imported": imported, "path": path}))
}

/// Write the copy's entries `wanted` (section, name) into the user's `tools.toml`, keeping its
/// comments; a different entry of the same name is replaced only with `replace`. The names
/// written and the file's path. The caller has shown their commands and the user agreed (C5).
pub fn import_entries(doc: &Presentation, wanted: &[(String, String)], replace: bool) -> Result<(Vec<String>, String), String> {
    let text = edit::read_user().map_err(|e| e.to_string())?;
    let tools = config::parse(&text).map_err(|e| e.to_string())?;
    let listed = entries(doc, &tools)?;
    let mut file = ToolsFile::parse(&text).map_err(|e| e.to_string())?;
    let mut imported = Vec::new();
    for (section, name) in wanted {
        let e = listed
            .iter()
            .find(|e| e["section"] == section.as_str() && e["name"] == name.as_str())
            .ok_or_else(|| format!("the presentation carries no {section} entry `{name}`"))?;
        match e["state"].as_str() {
            Some("same") => continue,
            Some("different") if !replace => return Err(format!("you already have a different `{name}`: pass `replace: true` to overwrite it")),
            _ => {}
        }
        let wrong = |e: serde_json::Error| format!("`{name}` in the presentation is not valid: {e}");
        if section == "envs" {
            file.set(section, name, &serde_json::from_value::<Env>(e["entry"].clone()).map_err(wrong)?)
        } else {
            file.set(section, name, &serde_json::from_value::<Runner>(e["entry"].clone()).map_err(wrong)?)
        }
        .map_err(|e| e.to_string())?;
        imported.push(name.clone());
    }
    let path = if imported.is_empty() {
        config::user_path().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default()
    } else {
        crate::tools::save(IMPORT, &file.text()).map_err(|e| e.to_string())?
    };
    Ok((imported, path))
}

/// Write every entry of the copy the user lacks into the user's `tools.toml` (see [`import_entries`]).
pub fn copy_missing(doc: &Presentation) -> Result<Vec<String>, String> {
    let tools = config::parse(&edit::read_user().map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let missing: Vec<(String, String)> = entries(doc, &tools)?
        .iter()
        .filter(|e| e["state"] == "missing")
        .map(|e| (e["section"].as_str().unwrap_or_default().to_string(), e["name"].as_str().unwrap_or_default().to_string()))
        .collect();
    import_entries(doc, &missing, false).map(|(names, _)| names)
}
