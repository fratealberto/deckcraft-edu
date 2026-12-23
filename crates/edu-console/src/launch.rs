//! # launch — the `edu.launch` button: start a demo program (F5b, D-054)
//!
//! ## What it does
//! A launch button names a program file of the deck's folder (`demo/webcam.py`), or a code block of
//! the deck whose code it runs (`block`, UX10: the block's file when it shows all of it unchanged,
//! else a copy of the code, run in the deck's folder), its arguments
//! and, optionally, a runner and environment of the user's `tools.toml`. Clicking it in the slide
//! show (or `edu.launch` anywhere) starts the program with that runner, in the file's folder; with
//! `single_instance` a new launch stops the one still running first. A click while it runs stops
//! it. The program keeps running when the slide changes and stops when the show ends.
//!
//! - [`LaunchData`] is the payload (FORMATS.md §1), [`fallback`] draws it as a button.
//! - [`start`], [`stop`] and [`running`] work without a `Session`, so the show (which has no
//!   session) uses them too; the commands wrap them.
//! - `edu.insertLaunch`, `edu.updateLaunch`, `edu.launch`, `edu.stopLaunch`, `edu.launchInput`,
//!   `edu.launchStatus`,
//!   and `edu.runners` (the runners and environments of `tools.toml`, for pickers).
//!
//! A program only starts on a click or a command, from the user's tools (C5).
//!
//! ## Libraries used and why
//! `edu-tools` (plan, run), `edu-core` (envelope, glyph outlines), `kurbo` (the button's shapes).
//!
//! ## Rust concepts used here
//! - The button gets a shape action (`PlayMedia`, which DeckCraft's show does not follow): the show
//!   then treats a click on it as a click on an object, not on the slide, so it does not advance.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use deckcraft_engine::cmd::{CommandSpec, always, has_doc, has_slide};
use deckcraft_engine::model::style::PictureFill;
use deckcraft_engine::model::text::{Action, Hyperlink};
use deckcraft_engine::model::{Shape, ShapeId, ShapeKind, Xfrm};
use deckcraft_engine::{EngineError, Session};
use deckcraft_fonts::FontDb;
use edu_core::Error;
use edu_core::element::{self, Envelope};
use edu_core::fallback::{self, Fallback, Rgb};
use edu_core::registry::ExtensionKind;
use edu_core::settings::Context;
use edu_tools::config::{self, Tools};
use edu_tools::plan::{Plan, Vars, plan};
use edu_tools::platform;
use edu_tools::run::{self, Stream};
use kurbo::{BezPath, Shape as _};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use deckcraft_engine::model::Presentation;
use edu_code::kind::CodeData;

use crate::command::{bad, find, id_param, state_name, string};

pub const KIND: &str = "edu.launch";
pub const VERSION: u32 = 1;
pub const DEFAULT_SIZE_PT: f64 = 18.0;
const FONT: &str = "Calibri";
/// The button's colours (part of the element's look, the same on every slide).
pub const FACE: Rgb = [0x1f, 0x6f, 0xb2];
pub const LABEL: Rgb = [0xff, 0xff, 0xff];
/// The size of a new button, in points.
const NEW_SIZE: (f64, f64) = (200.0, 48.0);
/// Arguments kept, and the longest one.
const MAX_ARGS: usize = 64;
const MAX_ARG: usize = 1024;
/// How long a single-instance launch waits for the previous program to end.
const STOP_WAIT: Duration = Duration::from_secs(5);

const INSERT: &str = "edu.insertLaunch";
const UPDATE: &str = "edu.updateLaunch";
const LAUNCH: &str = "edu.launch";
const STOP: &str = "edu.stopLaunch";
const STATUS: &str = "edu.launchStatus";
const INPUT: &str = "edu.launchInput";
const RUNNERS: &str = "edu.runners";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LaunchData {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub label: String,
    /// The program file, relative to the deck's folder (empty when `block` is set).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub file: String,
    /// The id of a code block whose code the button runs instead of `file` (UX10).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub block: Option<u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub args: Vec<String>,
    /// The `tools.toml` runner (empty: the first that runs the file's extension).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub runner: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub env: Option<String>,
    #[serde(default = "yes")]
    pub single_instance: bool,
    /// How the show's console shows the program's output and takes its input (D-059).
    #[serde(default, skip_serializing_if = "ConsoleMode::is_default")]
    pub console: ConsoleMode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size_pt: Option<f64>,
    /// The button's size in points (the shape's), so the label is never stretched.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view: Option<[f64; 2]>,
    #[serde(flatten)]
    pub other: Map<String, Value>,
}

fn yes() -> bool {
    true
}

/// Where a launched program's output goes. With a console the program's standard input is the
/// console's input field, so `input()` works; without one it reads nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ConsoleMode {
    /// The show's console opens on the program.
    #[default]
    Open,
    /// The show's console follows the program, reduced to its title strip until opened.
    Minimized,
    /// No console: the output is kept for `edu.launchStatus` only.
    None,
}

impl ConsoleMode {
    fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

impl LaunchData {
    /// The caption: the label, else the file's name (or "Run code" for a code block).
    pub fn caption(&self) -> String {
        if self.label.is_empty() && self.block.is_some() {
            "Run code".into()
        } else if self.label.is_empty() {
            Path::new(&self.file).file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned())
        } else {
            self.label.clone()
        }
    }

    pub fn check(&self) -> Result<(), Error> {
        if self.file.trim().is_empty() && self.block.is_none() {
            return Err(Error::Invalid("a launch button needs a program file or a code block".into()));
        }
        if self.args.len() > MAX_ARGS || self.args.iter().any(|a| a.len() > MAX_ARG) {
            return Err(Error::Invalid(format!("at most {MAX_ARGS} arguments of {MAX_ARG} bytes")));
        }
        if let Some(s) = self.size_pt
            && !(4.0..=96.0).contains(&s)
        {
            return Err(Error::Invalid("the label's size must be 4–96 pt".into()));
        }
        Ok(())
    }
}

/// The button: a rounded face, a "play" triangle and the caption, at the shape's size.
pub fn fallback(data: &LaunchData) -> Result<Fallback, Error> {
    data.check()?;
    let [w, h] = data.view.unwrap_or([NEW_SIZE.0, NEW_SIZE.1]);
    let size = data.size_pt.unwrap_or(DEFAULT_SIZE_PT).min(h * 0.6);
    let pad = h * 0.25;
    let face = kurbo::RoundedRect::new(0.0, 0.0, w, h, h * 0.2);
    let t = (h * 0.4).min(w * 0.3);
    let mut play = BezPath::new();
    play.move_to((pad, (h - t) / 2.0));
    play.line_to((pad + t * 0.87, h / 2.0));
    play.line_to((pad, (h + t) / 2.0));
    play.close_path();
    let font = FontDb::global().document_face(FONT, "Regular");
    let (text, _) = fallback::glyphs(&font, size, &data.caption(), pad * 1.6 + t, h / 2.0 + size * 0.35);
    let mut svg = String::new();
    let _ = write!(
        svg,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}pt\" height=\"{h}pt\" viewBox=\"0 0 {w} {h}\"><path fill=\"{}\" d=\"{}\"/><path fill=\"{}\" d=\"{}\"/><path fill=\"{}\" d=\"{}\"/></svg>",
        fallback::hex(FACE),
        face.to_path(0.1).to_svg(),
        fallback::hex(LABEL),
        play.to_svg(),
        fallback::hex(LABEL),
        text.to_svg()
    );
    let png = fallback::png(svg.as_bytes(), w.max(h))?;
    Ok(Fallback { svg: svg.into_bytes(), png, width_pt: w, height_pt: h })
}

pub struct LaunchKind;

impl ExtensionKind for LaunchKind {
    fn kind(&self) -> &'static str {
        KIND
    }
    fn version(&self) -> u32 {
        VERSION
    }
    fn fit(&self, mut envelope: Envelope, w: f64, h: f64) -> Result<Envelope, Error> {
        let mut data: LaunchData = serde_json::from_value(envelope.data)?;
        data.view = Some([w, h]);
        envelope.data = serde_json::to_value(data)?;
        Ok(envelope)
    }
    fn fallback(&self, envelope: &Envelope, _cx: &Context) -> Result<Fallback, Error> {
        fallback(&serde_json::from_value(envelope.data.clone())?)
    }
}

// ---- Runs, without a session --------------------------------------------------------------

/// (document uid, button id) → its runs, newest last.
static RUNS: Mutex<BTreeMap<(u64, u32), Vec<u64>>> = Mutex::new(BTreeMap::new());

fn runs() -> std::sync::MutexGuard<'static, BTreeMap<(u64, u32), Vec<u64>>> {
    RUNS.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The newest run of button `id` of document `uid`.
pub fn last_run(uid: u64, id: u32) -> Option<u64> {
    runs().get(&(uid, id)).and_then(|v| v.last().copied())
}

/// Whether a program of button `id` is still running.
pub fn running(uid: u64, id: u32) -> bool {
    runs().get(&(uid, id)).is_some_and(|v| v.iter().any(|r| run::snapshot(*r).is_some_and(|s| !s.state.finished())))
}

/// The programs the launch buttons of document `uid` are running now: (button, run).
pub fn running_runs(uid: u64) -> Vec<(u32, u64)> {
    runs()
        .iter()
        .filter(|((u, _), _)| *u == uid)
        .flat_map(|((_, id), list)| list.iter().map(move |r| (*id, *r)))
        .filter(|(_, r)| run::snapshot(*r).is_some_and(|s| !s.state.finished()))
        .collect()
}

/// Stop every program of button `id`; whether one was running.
pub fn stop(uid: u64, id: u32) -> bool {
    let list = runs().get(&(uid, id)).cloned().unwrap_or_default();
    list.into_iter().fold(false, |any, r| run::stop(r) | any)
}

/// Type `line` into the running program of button `id` (its console's input field).
pub fn send(uid: u64, id: u32, line: &str) -> Result<(), String> {
    let run = last_run(uid, id).filter(|_| running(uid, id)).ok_or("the button's program is not running")?;
    run::send(run, line).map_err(|e| e.to_string())
}

/// Stop every program started by a launch button of document `uid` (the show ended).
pub fn stop_document(uid: u64) {
    let ids: Vec<u32> = runs().keys().filter(|(u, _)| *u == uid).map(|(_, id)| *id).collect();
    for id in ids {
        stop(uid, id);
    }
}

/// The code block button `data` runs (`None`: it runs its file). Shape ids are unique in a deck.
pub fn block_of(doc: &Presentation, data: &LaunchData) -> Result<Option<CodeData>, String> {
    let Some(id) = data.block else { return Ok(None) };
    let shape = doc.slides.iter().flat_map(|s| s.shapes.iter()).find(|x| x.id.0 == id).ok_or_else(|| format!("the code block {id} is gone"))?;
    match element::read(shape) {
        Ok(Some(e)) if e.kind == edu_code::kind::KIND => serde_json::from_value(e.data).map(Some).map_err(|e| e.to_string()),
        _ => Err(format!("object {id} is not a code block")),
    }
}

/// The plan for `data`: the runner and environment named, else (for a code block `code`) the
/// block's, else the runner of the file's extension or the block's language; the file's folder
/// (the deck's for a block's copy) as the working directory; no timeout (a demo runs until it
/// ends or is stopped). Also the run's marker: the file as the program's command line shows it.
pub fn plan_for(tools: &Tools, deck_dir: Option<&Path>, data: &LaunchData, code: Option<&CodeData>) -> Result<(Plan, String), String> {
    data.check().map_err(|e| e.to_string())?;
    let named = |own: &str, block: Option<&str>| Some(own).filter(|r| !r.is_empty()).or(block.filter(|r| !r.is_empty())).map(str::to_string);
    let wanted = named(&data.runner, code.map(|c| c.runner.as_str()));
    let (file, exts) = match code {
        None => {
            let file = resolve(deck_dir, &data.file)?;
            let ext = file.extension().map(|e| e.to_string_lossy().into_owned()).unwrap_or_default();
            (Some(file), vec![ext])
        }
        Some(c) => {
            let own = c.source.as_ref().map(|src| edu_code::file::full(deck_dir, &src.path));
            let whole = c.source.as_ref().is_some_and(|src| src.select == edu_code::source::Select::default());
            let mut exts: Vec<String> = own.as_ref().and_then(|f| f.extension()).map(|e| e.to_string_lossy().into_owned()).into_iter().collect();
            exts.extend(edu_code::highlight::aliases(&c.language).iter().map(|a| a.to_string()));
            (own.filter(|f| whole && std::fs::read_to_string(f).is_ok_and(|t| t == c.text)), exts)
        }
    };
    let ext_refs: Vec<&str> = exts.iter().map(String::as_str).collect();
    let hint = data.env.clone().or_else(|| code.map(|c| c.env.clone()).filter(|e| !e.is_empty()));
    let runner = match &wanted {
        Some(name) => tools.named_runner(name, hint.as_deref(), &platform::host()).map(|(_, r)| r).map_err(|e| e.to_string())?,
        None => tools.runner_or_python(&ext_refs, hint.as_deref(), &platform::host()).map(|(_, r)| r).ok_or_else(|| {
            let ext = ext_refs.first().copied().unwrap_or("?");
            format!("no runner in tools.toml runs `.{ext}` files: add one whose `extensions` list `{ext}`, or pick a runner (Python files only need a Python environment)")
        })?,
    };
    // A block shown in part, or edited, runs from a copy of its code, in the deck's folder.
    let (file, cwd) = match (file, code) {
        (Some(f), _) => (f.clone(), f.parent().map(Path::to_path_buf)),
        (None, Some(c)) => {
            let ext = runner.extensions.first().cloned().or_else(|| exts.first().cloned()).unwrap_or_else(|| "txt".into());
            let (path, _) = crate::command::temp_copy(&c.text, "snippet", &ext)?;
            (PathBuf::from(path), deck_dir.map(Path::to_path_buf))
        }
        (None, None) => return Err("a launch button needs a program file or a code block".into()),
    };
    // The button's or block's environment (a lesson's logical name may be unknown here: then
    // the runner's own, D-095).
    let own = data.env.clone().or_else(|| code.map(|c| c.env.clone()).filter(|e| !e.is_empty()));
    let env = tools.run_env(own.as_deref(), runner.default_env.as_deref()).map_err(|e| e.to_string())?.cloned();
    let text = |p: &Path| p.to_string_lossy().into_owned();
    let vars = Vars { file: Some(text(&file)), deck_dir: deck_dir.map(text), cwd: cwd.as_deref().map(text), ..Vars::default() };
    let mut planned = plan(&runner, env.as_ref(), &vars, &platform::host(), || std::env::var("HOME").ok()).map_err(|e| e.to_string())?;
    planned.args.extend(data.args.iter().cloned());
    planned.timeout_s = None;
    planned.stdin = data.console != ConsoleMode::None;
    Ok((planned.clone(), marker(&planned, &file)))
}

/// The argument of `plan` that names `file` (in the form the program sees, a Windows path for a
/// Windows tool), else the file's name: Stop finds a Windows program by it.
pub(crate) fn marker(plan: &Plan, file: &Path) -> String {
    let name = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    plan.args.iter().find(|a| !name.is_empty() && a.ends_with(&name)).cloned().unwrap_or(name)
}

/// `path` of the deck's folder, which must exist as a file.
fn resolve(deck_dir: Option<&Path>, path: &str) -> Result<PathBuf, String> {
    if deck_dir.is_none() && Path::new(path).is_relative() {
        return Err(format!("save the presentation first: `{path}` is relative to its folder"));
    }
    let full = edu_code::file::full(deck_dir, path);
    if !full.is_file() {
        return Err(format!("the program file `{}` does not exist", full.display()));
    }
    Ok(full)
}

/// The presentation a button opens instead of running a program: its `file` when that is a
/// `.deckcraft` (D-091), as a path from `deck_dir` (the deck's folder).
pub fn presentation(deck_dir: Option<&Path>, data: &LaunchData) -> Option<String> {
    let file = data.file.trim();
    if data.block.is_some() || !file.to_ascii_lowercase().ends_with(".deckcraft") {
        return None;
    }
    let path = Path::new(file);
    let full = match deck_dir {
        Some(dir) if path.is_relative() => dir.join(path),
        _ => path.to_path_buf(),
    };
    Some(full.to_string_lossy().into_owned())
}

/// Start button `id`'s program; with `single_instance`, stop its running one first.
pub fn start(tools: &Tools, uid: u64, id: u32, deck_dir: Option<&Path>, data: &LaunchData, code: Option<&CodeData>) -> Result<(u64, String), String> {
    let (planned, marker) = plan_for(tools, deck_dir, data, code)?;
    if data.single_instance {
        let old = runs().get(&(uid, id)).cloned().unwrap_or_default();
        for r in old.into_iter().filter(|r| run::stop(*r)) {
            run::wait(r, STOP_WAIT);
        }
    }
    let started = run::start(&planned, Some(&marker)).map_err(|e| e.to_string())?;
    let mut all = runs();
    let list = all.entry((uid, id)).or_default();
    list.retain(|r| run::snapshot(*r).is_some_and(|s| !s.state.finished()));
    list.push(started);
    Ok((started, planned.display()))
}

// ---- Commands -----------------------------------------------------------------------------

pub(crate) fn specs() -> Vec<CommandSpec> {
    let spec = |id, label, params, enabled, run, journal, undoable| CommandSpec {
        id,
        label,
        menu: &[],
        shortcut: None,
        params,
        enabled,
        run,
        journal,
        undoable,
    };
    vec![
        spec(
            INSERT,
            "Insert Launch Button",
            "{file: program, relative to the deck's folder (or block: a code block's id, whose code it runs with the block's runner/env unless the button names its own), label?, args?: [string], runner?, env?, single_instance?: bool (default true), console?: \"open\"|\"minimized\"|\"none\" (default open; the show's console shows the output and sends its input line to the program), size?: pt, rect?: [x,y,w,h]} → {id}",
            has_slide,
            insert,
            true,
            true,
        ),
        spec(
            UPDATE,
            "Update Launch Button",
            "{id, file?, block? (null: back to the file), label?, args?, runner?, env?, single_instance?, console?, size?, rect?} → {id}",
            has_slide,
            update,
            true,
            true,
        ),
        spec(
            LAUNCH,
            "Launch Program",
            "{id: launch button id} → {run, command} (desktop; with single_instance, stops the running one first) | {opened, document} (a button whose file is a .deckcraft opens that presentation; nothing runs)",
            has_doc,
            launch,
            true,
            false,
        ),
        spec(STOP, "Stop Launched Program", "{id} → {stopped: bool}", always, stop_cmd, false, false),
        spec(
            INPUT,
            "Type into Launched Program",
            "{id, text} → {} (a line to the program's standard input; refused when its button has `console: \"none\"`)",
            has_doc,
            input_cmd,
            false,
            false,
        ),
        spec(STATUS, "Launch Status", "{id} → {running: bool, run?, state?, status?, lines?: [{s, t}] (the last 50)}", has_doc, status, false, false),
        spec(
            RUNNERS,
            "Tools Runners",
            "{} → {runners: [{name, label, platform, extensions, default_env?, from}], envs: [{name, label, platform, from}]} (from: user | deck, a trusted copy in the open deck)",
            always,
            runners,
            false,
            false,
        ),
    ]
}

/// Read the fields `p` sets into `data`.
fn apply(cmd: &str, p: &Value, data: &mut LaunchData) -> Result<(), EngineError> {
    if let Some(f) = string(cmd, p, "file")? {
        data.file = f;
    }
    if let Some(b) = p.get("block") {
        // `null` or 0 goes back to the file.
        data.block = b.as_u64().filter(|b| *b > 0).map(|b| u32::try_from(b).map_err(|_| bad(cmd, "`block` must be a shape id"))).transpose()?;
    }
    if let Some(l) = string(cmd, p, "label")? {
        data.label = l;
    }
    if let Some(r) = string(cmd, p, "runner")? {
        data.runner = r;
    }
    if let Some(e) = string(cmd, p, "env")? {
        data.env = Some(e).filter(|e| !e.is_empty());
    }
    if let Some(a) = p.get("args").filter(|v| !v.is_null()) {
        let wrong = || bad(cmd, "`args` must be a list of strings");
        data.args = a.as_array().ok_or_else(wrong)?.iter().map(|x| x.as_str().map(str::to_string).ok_or_else(wrong)).collect::<Result<_, _>>()?;
    }
    if let Some(b) = p.get("single_instance").filter(|v| !v.is_null()) {
        data.single_instance = b.as_bool().ok_or_else(|| bad(cmd, "`single_instance` must be true or false"))?;
    }
    if let Some(c) = p.get("console").filter(|v| !v.is_null()) {
        data.console = serde_json::from_value(c.clone()).map_err(|_| bad(cmd, "`console` must be \"open\", \"minimized\" or \"none\""))?;
    }
    if let Some(s) = p.get("size").filter(|v| !v.is_null()) {
        data.size_pt = Some(s.as_f64().ok_or_else(|| bad(cmd, "`size` must be a number"))?);
    }
    Ok(())
}

fn rect(cmd: &str, p: &Value) -> Result<Option<Xfrm>, EngineError> {
    let Some(r) = p.get("rect").filter(|v| !v.is_null()) else { return Ok(None) };
    let n: Vec<f64> = r.as_array().map(|a| a.iter().filter_map(Value::as_f64).filter(|x| x.is_finite()).collect()).unwrap_or_default();
    match n[..] {
        [x, y, w, h] if (1.0..=10_000.0).contains(&w) && (1.0..=10_000.0).contains(&h) => Ok(Some(Xfrm::new(x, y, w, h))),
        _ => Err(bad(cmd, "`rect` must be [x, y, w, h] in points, with w and h from 1 to 10000")),
    }
}

/// Pictures, description, action and envelope of a button.
fn dress(doc: &mut deckcraft_engine::model::Presentation, cmd: &str, shape: &mut Shape, data: &LaunchData) -> Result<(), EngineError> {
    data.check().map_err(|e| bad(cmd, e))?;
    edu_core::repair::set_pictures(doc, shape, fallback(data).map_err(|e| bad(cmd, e))?).map_err(|e| bad(cmd, e))?;
    let what = data.block.map_or_else(|| data.file.clone(), |b| format!("code block {b}"));
    shape.descr = format!("Launch button: {} ({what})", data.caption());
    shape.click = Some(Hyperlink {
        action: Action::PlayMedia,
        tooltip: String::new(),
        highlight_click: false,
        sound: None,
        stop_sound: false,
        zoom_return: None,
    });
    let envelope = Envelope { kind: KIND.into(), version: VERSION, data: serde_json::to_value(data).map_err(|e| bad(cmd, e))? };
    element::write(shape, &envelope).map_err(|e| bad(cmd, e))
}

fn insert(s: &mut Session, p: &Value) -> deckcraft_engine::Result<Value> {
    let mut data = LaunchData {
        label: String::new(),
        file: String::new(),
        block: None,
        args: vec![],
        runner: String::new(),
        env: None,
        single_instance: true,
        console: ConsoleMode::Open,
        size_pt: None,
        view: None,
        other: Map::new(),
    };
    apply(INSERT, p, &mut data)?;
    let slide = s.doc()?.doc.slide_size;
    let xfrm =
        rect(INSERT, p)?.unwrap_or_else(|| Xfrm::new((slide.width - NEW_SIZE.0) / 2.0, slide.height - NEW_SIZE.1 - 24.0, NEW_SIZE.0, NEW_SIZE.1));
    data.view = Some([xfrm.w, xfrm.h]);
    let id = s.edit(|doc, sel| {
        let id = ShapeId(doc.alloc_id().ok_or_else(|| bad(INSERT, "the presentation has no room for more objects"))?);
        let mut shape = Shape { id, name: edu_core::label::next(doc, KIND).unwrap_or_default(), xfrm: Some(xfrm), ..Default::default() };
        shape.kind = ShapeKind::Picture { fill: PictureFill::default() };
        dress(doc, INSERT, &mut shape, &data)?;
        deckcraft_engine::shapes_mut(doc, sel).ok_or_else(|| bad(INSERT, "no slide"))?.push(shape);
        Ok(id.0)
    })?;
    Ok(json!({"id": id}))
}

fn read(s: &Session, cmd: &str, id: u32) -> Result<(Shape, LaunchData), EngineError> {
    let (shape, data) = find(s, cmd, id, KIND)?;
    Ok((shape, serde_json::from_value(data).map_err(|e| bad(cmd, e))?))
}

fn update(s: &mut Session, p: &Value) -> deckcraft_engine::Result<Value> {
    let id = id_param(UPDATE, p)?;
    let (shape, mut data) = read(s, UPDATE, id)?;
    apply(UPDATE, p, &mut data)?;
    let xfrm = rect(UPDATE, p)?.or(shape.xfrm).unwrap_or_default();
    data.view = Some([xfrm.w, xfrm.h]);
    s.edit(|doc, sel| {
        let list = deckcraft_engine::shapes_mut(doc, sel).ok_or_else(|| bad(UPDATE, "no slide"))?;
        let mut target = list.iter().find(|x| x.id.0 == id).cloned().ok_or_else(|| bad(UPDATE, format!("button {id} is gone")))?;
        target.xfrm = Some(xfrm);
        dress(doc, UPDATE, &mut target, &data)?;
        if let Some(slot) = deckcraft_engine::shapes_mut(doc, sel).and_then(|l| l.iter_mut().find(|x| x.id.0 == id)) {
            *slot = target;
        }
        Ok(())
    })?;
    Ok(json!({"id": id}))
}

fn launch(s: &mut Session, p: &Value) -> deckcraft_engine::Result<Value> {
    let id = id_param(LAUNCH, p)?;
    let (_, data) = read(s, LAUNCH, id)?;
    let doc = s.doc()?;
    let deck_dir = edu_code::file::deck_dir(doc.path.as_deref());
    if let Some(deck) = presentation(deck_dir.as_deref(), &data) {
        // A button to another presentation opens it; nothing runs.
        let opened = s.execute("file.open", &json!({"path": deck}))?;
        return Ok(json!({"opened": deck, "document": opened["document"]}));
    }
    let tools = crate::deck_tools::tools_for(doc.uid, &doc.doc).map_err(|e| bad(LAUNCH, e))?;
    let code = block_of(&doc.doc, &data).map_err(|e| bad(LAUNCH, e))?;
    let (run, command) =
        start(&tools, doc.uid, id, deck_dir.as_deref(), &data, code.as_ref()).map_err(|e| crate::command::with_hint(s, bad(LAUNCH, e)))?;
    Ok(json!({"run": run, "command": command}))
}

fn stop_cmd(s: &mut Session, p: &Value) -> deckcraft_engine::Result<Value> {
    let id = id_param(STOP, p)?;
    Ok(json!({"stopped": stop(s.doc()?.uid, id)}))
}

fn input_cmd(s: &mut Session, p: &Value) -> deckcraft_engine::Result<Value> {
    let id = id_param(INPUT, p)?;
    let text = string(INPUT, p, "text")?.ok_or_else(|| bad(INPUT, "`text` is required"))?;
    send(s.doc()?.uid, id, &text).map_err(|e| bad(INPUT, e))?;
    Ok(json!({}))
}

fn status(s: &mut Session, p: &Value) -> deckcraft_engine::Result<Value> {
    let id = id_param(STATUS, p)?;
    let uid = s.doc()?.uid;
    let Some(snap) = last_run(uid, id).and_then(run::snapshot) else { return Ok(json!({"running": false})) };
    let lines: Vec<Value> = snap.lines.iter().rev().take(50).rev().map(|(k, t)| json!({"s": stream_name(*k), "t": t})).collect();
    Ok(
        json!({"running": running(uid, id), "run": snap.id, "state": state_name(&snap.state), "status": crate::command::status(&snap, None), "lines": lines}),
    )
}

/// The stored name of an output stream.
pub(crate) fn stream_name(k: Stream) -> &'static str {
    match k {
        Stream::Out => "out",
        Stream::Err => "err",
        Stream::In => "in",
    }
}

/// The user's tools plus, once trusted, the open deck's copy (what runs use); entries only the
/// deck has say `"from": "deck"`.
fn runners(s: &mut Session, _: &Value) -> deckcraft_engine::Result<Value> {
    let user = config::load().map_err(|e| bad(RUNNERS, e))?;
    let tools = match s.doc() {
        Ok(d) => crate::deck_tools::tools_for(d.uid, &d.doc).map_err(|e| bad(RUNNERS, e))?,
        Err(_) => user.clone(),
    };
    let from = |mine: bool| if mine { "user" } else { "deck" };
    let runners: Vec<Value> = tools
        .runners
        .iter()
        .map(|(name, r)| {
            json!({"name": name, "label": r.label, "platform": r.platform, "extensions": r.extensions, "default_env": r.default_env,
                "from": from(user.runners.contains_key(name))})
        })
        .collect();
    let envs: Vec<Value> = tools
        .envs
        .iter()
        .map(|(name, e)| json!({"name": name, "label": e.label, "platform": e.platform, "from": from(user.envs.contains_key(name))}))
        .collect();
    Ok(json!({"runners": runners, "envs": envs}))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data(label: &str) -> LaunchData {
        serde_json::from_value(json!({"label": label, "file": "demo/x.py", "view": [200.0, 48.0]})).unwrap()
    }

    #[test]
    fn a_longer_caption_draws_more_and_the_file_names_an_empty_label() {
        let short = fallback(&data("Go")).unwrap();
        let long = fallback(&data("Start the webcam demo")).unwrap();
        assert!(long.svg.len() > short.svg.len());
        assert_eq!((short.width_pt, short.height_pt), (200.0, 48.0));
        assert_eq!(data("").caption(), "x.py");
        assert!(data("").single_instance);
    }

    #[test]
    fn a_relative_file_needs_a_saved_deck_and_an_existing_file() {
        let d = data("x");
        assert!(plan_for(&Tools::default(), None, &d, None).unwrap_err().contains("save the presentation"));
        assert!(plan_for(&Tools::default(), Some(Path::new("/nonexistent-edu")), &d, None).unwrap_err().contains("does not exist"));
    }

    #[test]
    fn the_marker_is_the_file_as_the_program_sees_it() {
        let p = Plan { program: "python.exe".into(), args: vec!["-u".into(), r"C:\deck\demo\x.py".into(), "--cam".into()], ..Plan::default() };
        assert_eq!(marker(&p, Path::new("/mnt/c/deck/demo/x.py")), r"C:\deck\demo\x.py");
        let none = Plan { program: "x".into(), ..Plan::default() };
        assert_eq!(marker(&none, Path::new("/a/x.py")), "x.py");
    }
}
