//! # tools — read, change and test the user's `tools.toml` (F4, P4.2)
//!
//! ## What it does
//! The commands behind the **Tools** pane, so the automation interface can do the same:
//! - `edu.tools`: the file's path, its environments, runners and diagram renderers (as JSON);
//! - `edu.setTool` / `edu.removeTool`: add, replace or remove one `[envs.<name>]`,
//!   `[runners.<name>]` or `[renderers.<name>]` table; the rest of the file, comments included, stays as it is
//!   (`edu_tools::edit`), and the file is written only when the result parses;
//! - `edu.testTool`: run an environment's interpreter, or a runner's program, with `--version` and
//!   report what it printed, so a wrong path shows at once; a renderer draws a two-node Graphviz
//!   graph (or the `language`/`text` given), so a wrong URL or program shows the same way.
//!
//! They work on the file itself, not on a process override, so the pane shows what is saved.
//! While automation roots are in force, writing the file needs a write root around it: an agent
//! that could change the user's tools could make Run start any program (C5).
//!
//! ## Libraries used and why
//! `edu-tools` (`config`, `edit`, `plan`, `run`).
//!
//! ## Rust concepts used here
//! - `fn entries<T: Serialize>(…)` is generic: one function for both entry types.
//! - `serde_json::from_value::<Env>(entry)` checks a JSON entry against the same types the file is
//!   read into, so a wrong field type is refused before anything is written.

use std::time::Duration;

use deckcraft_engine::cmd::{CommandSpec, always};
use deckcraft_engine::{EngineError, Session};
use edu_tools::config::{self, Env, Renderer, Runner, Tools};
use edu_tools::edit::{self, ToolsFile};
use edu_tools::plan::{Vars, plan};
use edu_tools::{platform, run};
use serde_json::{Value, json};

use crate::command::{bad, state_name, string};

const LIST: &str = "edu.tools";
const SET: &str = "edu.setTool";
const REMOVE: &str = "edu.removeTool";
const TEST: &str = "edu.testTool";
/// How long a test may take.
const TEST_WAIT: Duration = Duration::from_secs(15);

pub(crate) fn specs() -> Vec<CommandSpec> {
    let spec =
        |id, label, params, run| CommandSpec { id, label, menu: &[], shortcut: None, params, enabled: always, run, journal: false, undoable: false };
    vec![
        spec(LIST, "Tools Settings", "{} → {path, exists, envs: {name: entry}, runners: {name: entry}, renderers: {name: entry}}", list),
        spec(
            SET,
            "Set Tool",
            "{section: envs|runners|renderers|docs.providers, name, entry: {…as in tools.toml}, rename_from?: name} → {path} (writes tools.toml, keeps its comments)",
            set,
        ),
        spec(REMOVE, "Remove Tool", "{section: envs|runners|renderers|docs.providers, name} → {removed: bool, path}", remove),
        spec(
            TEST,
            "Test Tool",
            "{section: envs|runners|renderers|docs.providers, name, language?, text?} → {ok, command, state, status, lines: [string]} (a program runs with --version, at most 15 s; a renderer draws a small Graphviz graph, or `text` in `language`)",
            test,
        ),
    ]
}

fn file(cmd: &str) -> Result<(String, Tools), EngineError> {
    let text = edit::read_user().map_err(|e| bad(cmd, e))?;
    let tools = config::parse(&text).map_err(|e| bad(cmd, e))?;
    Ok((text, tools))
}

fn path_text() -> String {
    config::user_path().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default()
}

fn list(_: &mut Session, _: &Value) -> deckcraft_engine::Result<Value> {
    let (_, tools) = file(LIST)?;
    let exists = config::user_path().is_some_and(|p| p.is_file());
    Ok(
        json!({"path": path_text(), "exists": exists, "envs": entries(&tools.envs), "runners": entries(&tools.runners), "renderers": entries(&tools.renderers), "docs.providers": entries(&tools.docs.providers)}),
    )
}

/// Each entry of a section as JSON, by name.
fn entries<T: serde::Serialize>(section: &std::collections::BTreeMap<String, T>) -> serde_json::Map<String, Value> {
    section.iter().map(|(n, e)| (n.clone(), serde_json::to_value(e).unwrap_or_default())).collect()
}

fn section(cmd: &str, p: &Value) -> Result<&'static str, EngineError> {
    let s = string(cmd, p, "section")?.unwrap_or_default();
    edit::SECTIONS.iter().copied().find(|x| *x == s).ok_or_else(|| bad(cmd, "`section` must be `envs`, `runners`, `renderers` or `docs.providers`"))
}

fn name(cmd: &str, p: &Value) -> Result<String, EngineError> {
    string(cmd, p, "name")?.filter(|n| !n.is_empty()).ok_or_else(|| bad(cmd, "`name` is required"))
}

/// Write `text` as the user's file, if automation may write there.
pub(crate) fn save(cmd: &str, text: &str) -> Result<String, EngineError> {
    let path = config::user_path().ok_or_else(|| bad(cmd, "no configuration folder (HOME is not set)"))?;
    deckcraft_engine::file_access::check_write_path(&path).map_err(|e| bad(cmd, e))?;
    edit::save(text).map(|p| p.to_string_lossy().into_owned()).map_err(|e| bad(cmd, e))
}

fn set(_: &mut Session, p: &Value) -> deckcraft_engine::Result<Value> {
    let section = section(SET, p)?;
    let name = name(SET, p)?;
    let entry = p.get("entry").cloned().ok_or_else(|| bad(SET, "`entry` is required"))?;
    let (text, _) = file(SET)?;
    let mut doc = ToolsFile::parse(&text).map_err(|e| bad(SET, e))?;
    if let Some(old) = string(SET, p, "rename_from")?.filter(|o| !o.is_empty() && *o != name) {
        doc.remove(section, &old).map_err(|e| bad(SET, e))?;
    }
    let wrong = |e: serde_json::Error| bad(SET, format!("the entry is not valid: {e}"));
    match section {
        "envs" => doc.set(section, &name, &serde_json::from_value::<Env>(entry).map_err(wrong)?),
        "renderers" => doc.set(section, &name, &serde_json::from_value::<Renderer>(entry).map_err(wrong)?),
        _ => doc.set(section, &name, &serde_json::from_value::<Runner>(entry).map_err(wrong)?),
    }
    .map_err(|e| bad(SET, e))?;
    Ok(json!({"path": save(SET, &doc.text())?}))
}

fn remove(_: &mut Session, p: &Value) -> deckcraft_engine::Result<Value> {
    let section = section(REMOVE, p)?;
    let name = name(REMOVE, p)?;
    let (text, _) = file(REMOVE)?;
    let mut doc = ToolsFile::parse(&text).map_err(|e| bad(REMOVE, e))?;
    let removed = doc.remove(section, &name).map_err(|e| bad(REMOVE, e))?;
    let path = if removed { save(REMOVE, &doc.text())? } else { path_text() };
    Ok(json!({"removed": removed, "path": path}))
}

fn test(_: &mut Session, p: &Value) -> deckcraft_engine::Result<Value> {
    let section = section(TEST, p)?;
    let name = name(TEST, p)?;
    let (_, tools) = file(TEST)?;
    if section == "renderers" {
        return test_renderer(&tools, &name, p);
    }
    let (runner, env) = if section == "envs" {
        let env = tools.env(&name).map_err(|e| bad(TEST, e))?.clone();
        let runner = Runner { platform: env.platform, cmd: Some("{python}".into()), args: vec!["--version".into()], ..Runner::default() };
        (runner, Some(env))
    } else {
        let mut runner = match section {
            "docs.providers" => {
                tools.docs.providers.get(&name).cloned().ok_or_else(|| bad(TEST, format!("no documentation provider `{name}` in tools.toml")))?
            }
            _ => tools.runner(&name).map_err(|e| bad(TEST, e))?.clone(),
        };
        runner.args = vec!["--version".into()];
        let env = runner.default_env.as_deref().map(|n| tools.env(n).cloned()).transpose().map_err(|e| bad(TEST, e))?;
        (runner, env)
    };
    let mut planned = plan(&runner, env.as_ref(), &Vars::default(), &platform::host(), || std::env::var("HOME").ok()).map_err(|e| bad(TEST, e))?;
    planned.stdin = false;
    planned.timeout_s = Some(TEST_WAIT.as_secs());
    let command = planned.display();
    let id = run::start(&planned, None).map_err(|e| bad(TEST, e))?;
    let snap = run::wait(id, TEST_WAIT + Duration::from_secs(2)).ok_or_else(|| bad(TEST, "the test run is gone"))?;
    let lines: Vec<&str> = snap.lines.iter().map(|(_, l)| l.as_str()).take(20).collect();
    Ok(
        json!({"ok": snap.state.ok(), "command": command, "state": state_name(&snap.state), "status": crate::command::status(&snap, None), "lines": lines}),
    )
}

/// Draw a small diagram with renderer `name`: `ok` with the server or program that drew it.
fn test_renderer(tools: &Tools, name: &str, p: &Value) -> deckcraft_engine::Result<Value> {
    let renderer = tools.renderers.get(name).ok_or_else(|| bad(TEST, format!("no renderer `{name}` in tools.toml")))?;
    let language = string(TEST, p, "language")?.unwrap_or_else(|| "graphviz".into());
    let text = string(TEST, p, "text")?.unwrap_or_else(|| "digraph { a -> b }".into());
    let command = match &renderer.cmd {
        Some(cmd) => std::iter::once(cmd.clone()).chain(renderer.args.iter().cloned()).collect::<Vec<_>>().join(" "),
        None => renderer.urls.join(" "),
    };
    Ok(match edu_tools::render::render(renderer, &language, &text) {
        Ok(r) => {
            json!({"ok": true, "command": command, "state": "done", "status": format!("drew {language} ({} bytes of SVG) with {}", r.svg.len(), r.by), "lines": []})
        }
        Err(e) => json!({"ok": false, "command": command, "state": "failed", "status": e.to_string(), "lines": []}),
    })
}
