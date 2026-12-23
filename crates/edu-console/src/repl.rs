//! # repl — an interactive console for the slide show (F5f, D-057)
//!
//! ## What it does
//! One interactive program per app (a Python prompt, typically) that the presenter opens during
//! the show to try things live. It is a runner of the user's `tools.toml` started with its `repl`
//! arguments (a Python runner without them gets `-i -q -u`), in the deck's folder, and its
//! `repl_init` lines are typed in first (`import numpy as np`). The show draws it (`edu-ui`); it
//! stops when the show ends.
//!
//! - [`start`], [`send`], [`stop`], [`current`] work without a session (the show has none).
//! - `edu.replStart`, `edu.replSend`, `edu.replOutput`, `edu.replStop`: the same for automation.
//!
//! The runner is: the one named, else the one that runs the language of a code block on the
//! current slide, else the first with `repl` arguments, else the first Python one.
//!
//! ## Libraries used and why
//! `edu-tools` (plan, run).
//!
//! ## Rust concepts used here
//! - `static REPL: Mutex<Option<u64>>`: at most one interactive run, shared by the show pass and
//!   the commands.

use std::path::Path;
use std::sync::{Mutex, PoisonError};

use deckcraft_engine::cmd::{CommandSpec, always, has_doc};
use deckcraft_engine::model::Presentation;
use deckcraft_engine::{EngineError, Session};
use edu_core::element;
use edu_tools::config::{Runner, Tools};
use edu_tools::plan::{Vars, plan};
use edu_tools::{platform, run};
use serde_json::{Value, json};

use crate::command::{bad, state_name, string};

const START: &str = "edu.replStart";
const SEND: &str = "edu.replSend";
const OUTPUT: &str = "edu.replOutput";
const STOP: &str = "edu.replStop";

static REPL: Mutex<Option<u64>> = Mutex::new(None);

fn slot() -> std::sync::MutexGuard<'static, Option<u64>> {
    REPL.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The interactive run, while it runs.
pub fn current() -> Option<u64> {
    let id = (*slot())?;
    run::snapshot(id).filter(|s| !s.state.finished()).map(|_| id)
}

/// Stop the interactive run; whether one was running.
pub fn stop() -> bool {
    slot().take().is_some_and(run::stop)
}

/// Type `line` into the interactive run.
pub fn send(line: &str) -> Result<(), String> {
    let id = current().ok_or("the interactive console is not running")?;
    run::send(id, line).map_err(|e| e.to_string())
}

fn is_python(r: &Runner) -> bool {
    r.cmd.as_deref().is_some_and(|c| c.contains("{python}") || c.to_ascii_lowercase().contains("python"))
}

/// The languages of the code blocks on slide `index`.
fn languages(doc: &Presentation, index: usize) -> Vec<String> {
    let Some(slide) = doc.slides.get(index) else { return vec![] };
    slide
        .shapes
        .iter()
        .filter_map(|s| element::read(s).ok().flatten())
        .filter(|e| e.kind == edu_code::kind::KIND)
        .filter_map(|e| e.data.get("language").and_then(Value::as_str).map(str::to_string))
        .collect()
}

/// The runner to use (see the module notes) and its name.
fn choose(tools: &Tools, wanted: Option<&str>, languages: &[String]) -> Result<(String, Runner), String> {
    if let Some(name) = wanted.filter(|n| !n.is_empty()) {
        return tools.named_runner(name, None, &edu_tools::platform::host()).map_err(|e| e.to_string());
    }
    let mut exts: Vec<&str> = Vec::new();
    for l in languages {
        exts.extend(edu_code::highlight::aliases(l).iter().copied());
        exts.push(l);
    }
    let by_language = tools.runner_for(&exts).filter(|(_, r)| !r.repl.is_empty() || is_python(r));
    let found = by_language
        .or_else(|| tools.runners.iter().find(|(_, r)| !r.repl.is_empty()).map(|(n, r)| (n.as_str(), r)))
        .or_else(|| tools.runners.iter().find(|(_, r)| is_python(r)).map(|(n, r)| (n.as_str(), r)));
    // No runner at all: Python on a Python environment.
    found
        .map(|(n, r)| (n.to_string(), r.clone()))
        .or_else(|| tools.runner_or_python(&["py"], None, &edu_tools::platform::host()))
        .ok_or_else(|| "no runner in tools.toml can be interactive: give one `repl` arguments (Python: [\"-i\", \"-q\", \"-u\"])".into())
}

/// Start the interactive console (stopping one that runs); its runner's name and command.
pub fn start(tools: &Tools, deck_dir: Option<&Path>, wanted: Option<&str>, languages: &[String]) -> Result<(u64, String, String), String> {
    stop();
    let (name, mut runner) = choose(tools, wanted, languages)?;
    runner.args = match (runner.repl.is_empty(), is_python(&runner)) {
        (false, _) => runner.repl.clone(),
        (true, true) => vec!["-i".into(), "-q".into(), "-u".into()],
        (true, false) => return Err(format!("runner `{name}` has no `repl` arguments to start it interactively")),
    };
    let env_name = runner.default_env.clone();
    let env = env_name.as_deref().map(|n| tools.env(n).cloned()).transpose().map_err(|e| e.to_string())?;
    let text = |p: &Path| p.to_string_lossy().into_owned();
    let vars = Vars { deck_dir: deck_dir.map(text), cwd: deck_dir.map(text), ..Vars::default() };
    let mut planned = plan(&runner, env.as_ref(), &vars, &platform::host(), || std::env::var("HOME").ok()).map_err(|e| e.to_string())?;
    planned.stdin = true;
    planned.timeout_s = None;
    let id = run::start(&planned, None).map_err(|e| e.to_string())?;
    *slot() = Some(id);
    for line in &runner.repl_init {
        run::send(id, line).map_err(|e| e.to_string())?;
    }
    Ok((id, name, planned.display()))
}

pub(crate) fn specs() -> Vec<CommandSpec> {
    let spec =
        |id, label, params, enabled, run| CommandSpec { id, label, menu: &[], shortcut: None, params, enabled, run, journal: false, undoable: false };
    vec![
        spec(START, "Start Interactive Console", "{runner?} → {run, runner, command} (desktop; stops a running one)", has_doc, start_cmd),
        spec(SEND, "Type into Interactive Console", "{text} → {}", always, send_cmd),
        spec(OUTPUT, "Interactive Console Output", "{} → {running, state?, lines?: [{s, t}] (the last 200)}", always, output_cmd),
        spec(STOP, "Stop Interactive Console", "{} → {stopped: bool}", always, |_, _| Ok(json!({"stopped": stop()}))),
    ]
}

fn start_cmd(s: &mut Session, p: &Value) -> deckcraft_engine::Result<Value> {
    let d = s.doc()?;
    let deck_dir = edu_code::file::deck_dir(d.path.as_deref());
    let langs = languages(&d.doc, d.selection.slide);
    let tools = crate::deck_tools::tools_for(d.uid, &d.doc).map_err(|e| bad(START, e))?;
    let (id, runner, command) = start(&tools, deck_dir.as_deref(), string(START, p, "runner")?.as_deref(), &langs).map_err(|e| bad(START, e))?;
    Ok(json!({"run": id, "runner": runner, "command": command}))
}

fn send_cmd(_: &mut Session, p: &Value) -> deckcraft_engine::Result<Value> {
    let text = string(SEND, p, "text")?.ok_or_else(|| bad(SEND, "`text` is required"))?;
    send(&text).map_err(|e: String| -> EngineError { bad(SEND, e) })?;
    Ok(json!({}))
}

fn output_cmd(_: &mut Session, _: &Value) -> deckcraft_engine::Result<Value> {
    let Some(snap) = (*slot()).and_then(run::snapshot) else { return Ok(json!({"running": false})) };
    let lines: Vec<Value> = snap.lines.iter().rev().take(200).rev().map(|(k, t)| json!({"s": crate::launch::stream_name(*k), "t": t})).collect();
    Ok(json!({"running": !snap.state.finished(), "state": state_name(&snap.state), "lines": lines}))
}

/// The languages of the code blocks on the shown slide, for [`start`] from the show.
pub fn slide_languages(doc: &Presentation, index: usize) -> Vec<String> {
    languages(doc, index)
}
