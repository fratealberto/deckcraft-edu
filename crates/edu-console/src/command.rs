//! # command — run a code block into its console (F5, F5e, D-053)
//!
//! ## What it does
//! - `edu.run {id}` runs a code block (or the block of a console) with a runner of the user's
//!   `tools.toml`: the one named, the console's, or the first whose extensions match the block's
//!   language. Code typed on the slide runs from a temporary copy (working directory: the deck's
//!   folder); a block showing a whole file unchanged runs the file itself, in its folder. The
//!   block's console is created under it (or beside it) when it has none. With `wait`, the
//!   command waits for the end and stores the output; without, the window shows it live and
//!   stores it when the run ends (`edu.runOutput {store: true}`).
//! - `edu.runOutput`, `edu.stopRun`, `edu.sendInput`: the run behind a console.
//! - `edu.updateConsole`: style, runner, size (the window redraws at the shape's size).
//!
//! A run is only ever started by one of these commands, from the user's tools (C5).
//!
//! ## Libraries used and why
//! `edu-tools` (plan, run), `edu-code` (the block's data and language), `edu-core`.
//!
//! ## Rust concepts used here
//! - A `static Mutex<BTreeMap<…>>` maps a console to its run for this process: runs are not part
//!   of the document, so undo and saving never see them.

use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use deckcraft_engine::cmd::{CommandSpec, always, has_doc, has_slide};
use deckcraft_engine::model::style::PictureFill;
use deckcraft_engine::model::{Presentation, Shape, ShapeId, ShapeKind, Xfrm};
use deckcraft_engine::{EngineError, Session};
use edu_code::kind::CodeData;
use edu_core::element::{self, Envelope};
use edu_core::fallback::Fallback;
use edu_tools::plan::{Vars, plan};
use edu_tools::platform;
use edu_tools::run::{self, State, Stream};
use serde_json::{Value, json};

use crate::kind::{self, ConsoleData, Line};

const RUN: &str = "edu.run";
const OUTPUT: &str = "edu.runOutput";
const STOP: &str = "edu.stopRun";
const INPUT: &str = "edu.sendInput";
const UPDATE: &str = "edu.updateConsole";
const FIGURE: &str = "edu.insertFigure";
/// Longest `wait`, in seconds.
const MAX_WAIT_S: f64 = 600.0;
/// Gap between a code block and its new console, in points.
const GAP: f64 = 8.0;

/// A console's current run: (document uid, console id) → run.
#[derive(Clone)]
struct Live {
    run: u64,
    /// The block's first line is this line of the file run (for traceback lines), when known.
    first_line: Option<usize>,
    /// `edu_code::file::hash` of the code that ran.
    code_hash: String,
    /// The run's figures folder and its code block, when the runner captures figures (F5g).
    figures: Option<(std::path::PathBuf, u32)>,
    /// The code block that ran.
    block: u32,
}

/// A program a console of a document is running: (console, code block, run).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Running {
    pub console: u32,
    pub block: u32,
    pub run: u64,
}

/// The programs the consoles of document `uid` are running now.
pub fn running(uid: u64) -> Vec<Running> {
    live()
        .iter()
        .filter(|((u, _), l)| *u == uid && run::snapshot(l.run).is_some_and(|s| !s.state.finished()))
        .map(|((_, console), l)| Running { console: *console, block: l.block, run: l.run })
        .collect()
}

static LIVE: Mutex<BTreeMap<(u64, u32), Live>> = Mutex::new(BTreeMap::new());

fn live() -> std::sync::MutexGuard<'static, BTreeMap<(u64, u32), Live>> {
    LIVE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The run behind console `id` of document `uid`, if any.
pub fn run_of(uid: u64, id: u32) -> Option<u64> {
    live().get(&(uid, id)).map(|l| l.run)
}

/// Consoles of document `uid` whose run ended but whose output is not stored yet.
pub fn finished(uid: u64) -> Vec<u32> {
    live().iter().filter(|((u, _), l)| *u == uid && run::snapshot(l.run).is_some_and(|s| s.state.finished())).map(|((_, id), _)| *id).collect()
}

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
            RUN,
            "Run Code",
            "{id: code block or console id, runner?: tools.toml runner, env?: tools.toml environment, wait?: seconds (0–600, default 0: return at once)} → {console, run, runner, command, state?, status?} (desktop; the console is created when the block has none)",
            has_slide,
            run_code,
            true,
            true,
        ),
        spec(
            OUTPUT,
            "Run Output",
            "{id: console id, store?: bool (put a finished run's output in the console, and the figures it made on the slide)} → {run?, state, status, lines: [{s, t}], dropped, figure?: first picture id, figures?: [picture ids, in the run's order]}",
            has_doc,
            output,
            true,
            false,
        ),
        spec(
            FIGURE,
            "Insert Figure",
            "{id: code block id (current slide)} → {id, label}: an empty picture the block's next run fills (its first figure, then the second…), placed after the block's other figures",
            has_slide,
            insert_figure,
            true,
            true,
        ),
        spec(STOP, "Stop Run", "{id: console id} → {stopped: bool}", always, stop, false, false),
        spec(INPUT, "Send Input", "{id: console id, text} → {}", always, input, false, false),
        spec(
            UPDATE,
            "Update Console",
            "{id: console id, source?: code block id it runs (same slide), runner?, env?, size?: pt, font?, rect?: [x,y,w,h] (default: the shape's size), back?: lines the window is scrolled up from the last ones (0: the last; a new run resets it)} → {id}",
            has_slide,
            update,
            true,
            true,
        ),
    ]
}

pub(crate) fn bad(cmd: &str, msg: impl std::fmt::Display) -> EngineError {
    EngineError::BadParams { cmd: cmd.into(), msg: msg.to_string() }
}

pub(crate) fn id_param(cmd: &str, p: &Value) -> Result<u32, EngineError> {
    p.get("id").and_then(Value::as_u64).and_then(|n| u32::try_from(n).ok()).ok_or_else(|| bad(cmd, "`id` (a shape id) is required"))
}

pub(crate) fn string(cmd: &str, p: &Value, key: &str) -> Result<Option<String>, EngineError> {
    p.get(key)
        .filter(|v| !v.is_null())
        .map(|v| v.as_str().map(str::to_string).ok_or_else(|| bad(cmd, format!("`{key}` must be a string"))))
        .transpose()
}

/// The shape `id` on the current slide and its envelope of `kind`.
pub(crate) fn find(s: &Session, cmd: &str, id: u32, kind: &str) -> Result<(Shape, Value), EngineError> {
    let missing = || bad(cmd, format!("shape {id} is not a {kind} on the current slide"));
    let shape = s.doc()?.current_slide().and_then(|slide| slide.shapes.iter().find(|x| x.id.0 == id)).cloned().ok_or_else(missing)?;
    let envelope = element::read(&shape).map_err(|e| bad(cmd, e))?.filter(|e| e.kind == kind).ok_or_else(missing)?;
    Ok((shape, envelope.data))
}

/// The console of block `block` on the current slide.
fn console_of(s: &Session, block: u32) -> Option<(Shape, ConsoleData)> {
    s.doc().ok()?.current_slide()?.shapes.iter().find_map(|x| {
        let e = element::read(x).ok()??;
        let data: ConsoleData = (e.kind == kind::KIND).then(|| serde_json::from_value(e.data).ok()).flatten()?;
        (data.source == block).then(|| (x.clone(), data))
    })
}

fn pictures(cmd: &str, data: &ConsoleData) -> Result<Fallback, EngineError> {
    kind::fallback(data).map_err(|e| bad(cmd, e))
}

fn dress(doc: &mut Presentation, cmd: &str, shape: &mut Shape, data: &ConsoleData) -> Result<(), EngineError> {
    edu_core::repair::set_pictures(doc, shape, pictures(cmd, data)?).map_err(|e| bad(cmd, e))?;
    shape.descr = format!("Console output: {}", data.status);
    let envelope = Envelope { kind: kind::KIND.into(), version: kind::VERSION, data: serde_json::to_value(data).map_err(|e| bad(cmd, e))? };
    element::write(shape, &envelope).map_err(|e| bad(cmd, e))
}

/// Replace console `id`'s data (and pictures) in one edit.
fn store(s: &mut Session, cmd: &str, id: u32, data: &ConsoleData, xfrm: Option<Xfrm>) -> Result<(), EngineError> {
    s.edit(|doc, sel| {
        let list = deckcraft_engine::shapes_mut(doc, sel).ok_or_else(|| bad(cmd, "no slide"))?;
        let mut target = list.iter().find(|x| x.id.0 == id).cloned().ok_or_else(|| bad(cmd, format!("console {id} is gone")))?;
        if let Some(x) = xfrm {
            target.xfrm = Some(x);
        }
        dress(doc, cmd, &mut target, data)?;
        let list = deckcraft_engine::shapes_mut(doc, sel).ok_or_else(|| bad(cmd, "no slide"))?;
        if let Some(slot) = list.iter_mut().find(|x| x.id.0 == id) {
            *slot = target;
        }
        Ok(())
    })
}

/// Where a new console of `block` goes: under it, else beside it, else at the slide's bottom.
fn place(block: Xfrm, slide_w: f64, slide_h: f64) -> Xfrm {
    let below = slide_h - (block.y + block.h + GAP);
    if below >= 70.0 {
        return Xfrm::new(block.x, block.y + block.h + GAP, block.w, below.min(160.0) - GAP);
    }
    let right = slide_w - (block.x + block.w + GAP);
    if right >= 160.0 {
        return Xfrm::new(block.x + block.w + GAP, block.y, right - GAP, block.h.max(80.0));
    }
    Xfrm::new(block.x, (slide_h - 130.0).max(0.0), block.w.max(160.0), 120.0)
}

fn run_code(s: &mut Session, p: &Value) -> deckcraft_engine::Result<Value> {
    run_code_here(s, p).map_err(|e| with_hint(s, e))
}

/// `e`, with a hint to import the deck's tools when it is about a runner or environment.
pub(crate) fn with_hint(s: &Session, e: EngineError) -> EngineError {
    match e {
        EngineError::BadParams { cmd, msg } if msg.contains("runner") || msg.contains("environment") => {
            let hint = s.doc().ok().and_then(|d| crate::deck_tools::missing_hint(d.uid, &d.doc)).unwrap_or_default();
            EngineError::BadParams { cmd, msg: format!("{msg}{hint}") }
        }
        e => e,
    }
}

fn run_code_here(s: &mut Session, p: &Value) -> deckcraft_engine::Result<Value> {
    let id = id_param(RUN, p)?;
    let uid = s.doc()?.uid;
    // A console runs its block.
    let (block_id, console) = match find(s, RUN, id, kind::KIND) {
        Ok((shape, data)) => {
            let data: ConsoleData = serde_json::from_value(data).map_err(|e| bad(RUN, e))?;
            (data.source, Some((shape, data)))
        }
        Err(_) => (id, console_of(s, id)),
    };
    let (block, code) = find(s, RUN, block_id, edu_code::kind::KIND)?;
    let code: CodeData = serde_json::from_value(code).map_err(|e| bad(RUN, e))?;
    if let Some(old) = run_of(uid, console.as_ref().map_or(0, |(c, _)| c.id.0))
        && run::snapshot(old).is_some_and(|s| !s.state.finished())
    {
        return Err(bad(RUN, "the code is already running: stop it first"));
    }
    let tools = {
        let d = s.doc()?;
        crate::deck_tools::tools_for(d.uid, &d.doc).map_err(|e| bad(RUN, e))?
    };
    // The command's choice, then the block's, then its console's, then the language (UX2).
    let block_runner = Some(code.runner.clone()).filter(|r| !r.is_empty());
    let wanted = string(RUN, p, "runner")?.or(block_runner).or_else(|| console.as_ref().map(|(_, d)| d.runner.clone()).filter(|r| !r.is_empty()));
    let deck_dir = edu_code::file::deck_dir(s.doc()?.path.as_deref());
    let file_path = code.source.as_ref().map(|src| edu_code::file::full(deck_dir.as_deref(), &src.path));
    let mut exts: Vec<String> = file_path.as_ref().and_then(|f| f.extension()).map(|e| e.to_string_lossy().into_owned()).into_iter().collect();
    exts.extend(edu_code::highlight::aliases(&code.language).iter().map(|a| a.to_string()));
    if exts.is_empty() && !code.language.is_empty() {
        exts.push(code.language.clone());
    }
    let ext_refs: Vec<&str> = exts.iter().map(String::as_str).collect();
    let block_env = Some(code.env.clone()).filter(|e| !e.is_empty());
    let hint = string(RUN, p, "env")?.or_else(|| block_env.clone()).or_else(|| console.as_ref().and_then(|(_, d)| d.env.clone()));
    let (runner_name, runner) = match &wanted {
        Some(name) => tools.named_runner(name, hint.as_deref(), &edu_tools::platform::host()).map_err(|e| bad(RUN, e))?,
        None => tools.runner_or_python(&ext_refs, hint.as_deref(), &edu_tools::platform::host()).ok_or_else(|| {
            bad(
                RUN,
                format!(
                    "no runner in tools.toml runs `{}` code: add one whose `extensions` list `{}` (Python code only needs a Python environment)",
                    if code.language.is_empty() { "plain" } else { &code.language },
                    ext_refs.first().copied().unwrap_or("?")
                ),
            )
        })?,
    };
    // An `env` given to this command must exist; the block's or console's own (a lesson's
    // logical name) may be unknown here: then the runner's (D-095).
    let env_name = match string(RUN, p, "env")? {
        Some(n) => Some(n),
        None => hint.clone().filter(|n| tools.env(n).is_ok()).or_else(|| runner.default_env.clone()).or(hint),
    };
    let env = env_name.as_deref().map(|n| tools.env(n).cloned()).transpose().map_err(|e| bad(RUN, e))?;
    // The file to run: the block's own file when it shows all of it unchanged, else a copy.
    let whole = code.source.as_ref().is_some_and(|src| src.select == edu_code::source::Select::default());
    let on_disk = file_path.as_ref().filter(|f| whole && std::fs::read_to_string(f).is_ok_and(|t| t == code.text));
    let (file, cwd, marker, first_line) = match on_disk {
        Some(f) => (f.to_string_lossy().into_owned(), None, String::new(), Some(1)),
        None => {
            let ext = runner.extensions.first().cloned().or_else(|| exts.first().cloned()).unwrap_or_else(|| "txt".into());
            let stem = file_path.as_ref().and_then(|f| f.file_stem()).map_or_else(|| "snippet".to_string(), |s| s.to_string_lossy().into_owned());
            let (path, marker) = temp_copy(&code.text, &stem, &ext).map_err(|e| bad(RUN, e))?;
            (path, deck_dir.as_ref().map(|d| d.to_string_lossy().into_owned()), marker, Some(1))
        }
    };
    let figures = if runner.figures { Some(crate::figure::folder().map_err(|e| bad(RUN, e))?) } else { None };
    let vars = Vars {
        file: Some(file),
        deck_dir: deck_dir.map(|d| d.to_string_lossy().into_owned()),
        cwd,
        figures: figures.as_ref().map(|f| f.to_string_lossy().into_owned()),
        ..Vars::default()
    };
    let mut planned = plan(&runner, env.as_ref(), &vars, &platform::host(), || std::env::var("HOME").ok()).map_err(|e| bad(RUN, e))?;
    // The block's own limit replaces the runner's (D-073); 0 is "until the slide is left", not a limit.
    if let Some(limit) = code.timeout_s.filter(|n| *n > 0) {
        planned.timeout_s = Some(limit);
    }
    // A file run in place: Stop finds a Windows program by the file as its command line shows it.
    let marker = if marker.is_empty() { on_disk.map(|f| crate::launch::marker(&planned, f)).unwrap_or_default() } else { marker };
    // The console: the block's, else a new one in the same step as the run.
    let console_id = match console {
        Some((shape, mut data)) => {
            data.runner = runner_name.clone();
            data.env = env_name.clone();
            data.output = vec![Line { stream: "info".into(), text: format!("$ {}", planned.display()) }];
            data.status = "running…".into();
            (data.error_line, data.code_hash) = (None, None);
            store(s, RUN, shape.id.0, &data, None)?;
            shape.id.0
        }
        None => {
            let slide = s.doc()?.doc.slide_size;
            let xfrm = place(block.xfrm.unwrap_or_default(), slide.width, slide.height);
            let data = ConsoleData {
                source: block_id,
                runner: runner_name.clone(),
                env: env_name.clone(),
                output: vec![Line { stream: "info".into(), text: format!("$ {}", planned.display()) }],
                status: "running…".into(),
                view: Some([xfrm.w, xfrm.h]),
                ..ConsoleData::default()
            };
            s.edit(|doc, sel| {
                let id = ShapeId(doc.alloc_id().ok_or_else(|| bad(RUN, "the presentation has no room for more objects"))?);
                let mut shape =
                    Shape { id, name: edu_core::label::next(doc, kind::KIND).unwrap_or_default(), xfrm: Some(xfrm), ..Default::default() };
                shape.kind = ShapeKind::Picture { fill: PictureFill::default() };
                dress(doc, RUN, &mut shape, &data)?;
                deckcraft_engine::shapes_mut(doc, sel).ok_or_else(|| bad(RUN, "no slide"))?.push(shape);
                Ok(id.0)
            })?
        }
    };
    let started = run::start(&planned, Some(&marker)).map_err(|e| bad(RUN, e))?;
    live().insert(
        (uid, console_id),
        Live { run: started, first_line, code_hash: edu_code::file::hash(&code.text), figures: figures.map(|f| (f, block_id)), block: block_id },
    );
    let mut answer = json!({"console": console_id, "run": started, "runner": runner_name, "command": planned.display()});
    let wait = p.get("wait").and_then(Value::as_f64).unwrap_or(0.0);
    if !(0.0..=MAX_WAIT_S).contains(&wait) {
        return Err(bad(RUN, "`wait` must be 0 to 600 seconds"));
    }
    if wait > 0.0 {
        let snap = run::wait(started, Duration::from_secs_f64(wait)).ok_or_else(|| bad(RUN, "the run is gone"))?;
        answer["state"] = json!(state_name(&snap.state));
        if snap.state.finished() {
            let out = output(s, &json!({"id": console_id, "store": true}))?;
            answer["status"] = out["status"].clone();
            answer["lines"] = out["lines"].clone();
            answer["figure"] = out.get("figure").cloned().unwrap_or(Value::Null);
            answer["figures"] = out.get("figures").cloned().unwrap_or(json!([]));
        }
    }
    Ok(answer)
}

/// `text` written to a fresh folder of its own (its name is the run's marker).
pub(crate) fn temp_copy(text: &str, stem: &str, ext: &str) -> Result<(String, String), String> {
    static COUNT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let marker = format!("deckcraft-edu-run-{}-{n}", std::process::id());
    let dir = std::env::temp_dir().join(&marker);
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let safe: String = stem.chars().map(|c| if c.is_alphanumeric() || c == '_' || c == '-' { c } else { '_' }).collect();
    let path = dir.join(format!("{safe}.{ext}"));
    std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok((path.to_string_lossy().into_owned(), marker))
}

pub(crate) fn state_name(state: &State) -> &'static str {
    match state {
        State::Running => "running",
        State::Exited { .. } => "exited",
        State::Stopped => "stopped",
        State::TimedOut => "timedOut",
        State::Failed(_) => "failed",
    }
}

/// The status line of a run that ended, with where a traceback points in the block (F5e). Plain
/// words only: the console's monospace fonts lack symbols such as ✔.
pub fn status(snap: &run::Snapshot, first_line: Option<usize>) -> String {
    let t = format!("{:.1} s", snap.elapsed.as_secs_f64());
    let mut line = match &snap.state {
        State::Running => "running…".to_string(),
        State::Exited { code: Some(0), .. } => format!("exit 0 · {t}"),
        State::Exited { code: Some(c), .. } => format!("exit {c} · {t}"),
        State::Exited { signal: Some(sig), .. } => format!("ended by signal {sig} · {t}"),
        State::Exited { .. } => format!("ended · {t}"),
        State::Stopped => format!("stopped after {t}"),
        State::TimedOut => format!("timed out after {t}"),
        State::Failed(e) => format!("failed: {e}"),
    };
    if let Some(n) = error_line(snap, first_line) {
        line.push_str(&format!(" · error at line {n} of the code"));
    }
    line
}

/// The line of the code a failed run's traceback points at.
fn error_line(snap: &run::Snapshot, first_line: Option<usize>) -> Option<usize> {
    if snap.state.ok() {
        return None;
    }
    let n = traceback_line(snap)?;
    Some(first_line.map_or(n, |f| n + 1 - f.min(n)))
}

/// The last `line N` a traceback or compiler message gives for the run's file.
fn traceback_line(snap: &run::Snapshot) -> Option<usize> {
    snap.lines.iter().rev().filter(|(k, _)| *k == Stream::Err).find_map(|(_, l)| {
        // Python: `  File "…/x.py", line 3, in f`; gcc/rustc-like: `x.c:3:5: error`.
        if let Some(at) = l.find("\", line ") {
            return l[at + 8..].split(|c: char| !c.is_ascii_digit()).next()?.parse().ok();
        }
        let mut parts = l.split(':');
        let (file, n) = (parts.next()?, parts.next()?);
        (file.contains("deckcraft-edu-run-") || file.ends_with(".c") || file.ends_with(".cpp")).then(|| n.trim().parse().ok()).flatten()
    })
}

fn output(s: &mut Session, p: &Value) -> deckcraft_engine::Result<Value> {
    let id = id_param(OUTPUT, p)?;
    let uid = s.doc()?.uid;
    let Some(l) = live().get(&(uid, id)).cloned() else {
        let (_, data) = find(s, OUTPUT, id, kind::KIND)?;
        let data: ConsoleData = serde_json::from_value(data).map_err(|e| bad(OUTPUT, e))?;
        return Ok(json!({"state": "none", "status": data.status, "lines": data.output, "dropped": 0}));
    };
    let snap = run::snapshot(l.run).ok_or_else(|| bad(OUTPUT, "the run is gone"))?;
    let lines: Vec<Line> = std::iter::once(Line { stream: "info".into(), text: format!("$ {}", snap.command) })
        .chain(snap.lines.iter().map(|(k, t)| {
            Line {
                stream: match k {
                    Stream::Out => "out",
                    Stream::Err => "err",
                    Stream::In => "in",
                }
                .into(),
                text: t.clone(),
            }
        }))
        .collect();
    let status = status(&snap, l.first_line);
    if p.get("store").and_then(Value::as_bool).unwrap_or(false) && snap.state.finished() {
        let (_, data) = find(s, OUTPUT, id, kind::KIND)?;
        let mut data: ConsoleData = serde_json::from_value(data).map_err(|e| bad(OUTPUT, e))?;
        data.output = lines.clone();
        data.trim();
        data.back = 0;
        data.status = status.clone();
        data.error_line = error_line(&snap, l.first_line);
        data.code_hash = data.error_line.map(|_| l.code_hash.clone());
        store(s, OUTPUT, id, &data, None)?;
        live().remove(&(uid, id));
        if let Some((dir, block)) = &l.figures {
            let figures = crate::figure::place(s, OUTPUT, *block, dir)?;
            return Ok(
                json!({"run": l.run, "state": state_name(&snap.state), "status": status, "lines": lines, "dropped": snap.dropped, "stdin": snap.stdin, "figure": figures.first(), "figures": figures}),
            );
        }
    }
    Ok(json!({"run": l.run, "state": state_name(&snap.state), "status": status, "lines": lines, "dropped": snap.dropped, "stdin": snap.stdin}))
}

fn insert_figure(s: &mut Session, p: &Value) -> deckcraft_engine::Result<Value> {
    let block = id_param(FIGURE, p)?;
    let (id, label) = crate::figure::insert(s, FIGURE, block)?;
    Ok(json!({"id": id, "label": label}))
}

fn stop(s: &mut Session, p: &Value) -> deckcraft_engine::Result<Value> {
    let id = id_param(STOP, p)?;
    let uid = s.doc()?.uid;
    let run = run_of(uid, id).ok_or_else(|| bad(STOP, format!("console {id} has no run")))?;
    Ok(json!({"stopped": run::stop(run)}))
}

fn input(s: &mut Session, p: &Value) -> deckcraft_engine::Result<Value> {
    let id = id_param(INPUT, p)?;
    let text = string(INPUT, p, "text")?.ok_or_else(|| bad(INPUT, "`text` is required"))?;
    let uid = s.doc()?.uid;
    let run = run_of(uid, id).ok_or_else(|| bad(INPUT, format!("console {id} has no run")))?;
    run::send(run, &text).map_err(|e| bad(INPUT, e))?;
    Ok(json!({}))
}

fn update(s: &mut Session, p: &Value) -> deckcraft_engine::Result<Value> {
    let id = id_param(UPDATE, p)?;
    let (shape, data) = find(s, UPDATE, id, kind::KIND)?;
    let mut data: ConsoleData = serde_json::from_value(data).map_err(|e| bad(UPDATE, e))?;
    if let Some(block) = p.get("source").filter(|v| !v.is_null()) {
        let block = block.as_u64().and_then(|b| u32::try_from(b).ok()).ok_or_else(|| bad(UPDATE, "`source` must be a code block id"))?;
        find(s, UPDATE, block, edu_code::kind::KIND)?;
        data.source = block;
    }
    if let Some(r) = string(UPDATE, p, "runner")? {
        data.runner = r;
    }
    if let Some(e) = string(UPDATE, p, "env")? {
        data.env = Some(e).filter(|e| !e.is_empty());
    }
    if let Some(f) = string(UPDATE, p, "font")? {
        data.font = Some(f).filter(|f| !f.is_empty());
    }
    if let Some(size) = p.get("size").filter(|v| !v.is_null()) {
        data.size_pt = Some(size.as_f64().ok_or_else(|| bad(UPDATE, "`size` must be a number"))?);
    }
    if let Some(back) = p.get("back").filter(|v| !v.is_null()) {
        let back = back.as_u64().and_then(|b| usize::try_from(b).ok()).ok_or_else(|| bad(UPDATE, "`back` must be a number of lines"))?;
        data.back = back.min(data.output.len() + 1);
    }
    let mut xfrm = shape.xfrm.unwrap_or_default();
    if let Some(r) = p.get("rect").filter(|v| !v.is_null()) {
        let n: Vec<f64> = r.as_array().map(|a| a.iter().filter_map(Value::as_f64).filter(|x| x.is_finite()).collect()).unwrap_or_default();
        let [x, y, w, h] = n[..] else { return Err(bad(UPDATE, "`rect` must be [x, y, w, h]")) };
        if !(1.0..=10_000.0).contains(&w) || !(1.0..=10_000.0).contains(&h) {
            return Err(bad(UPDATE, "`rect` sizes must be 1 to 10000 pt"));
        }
        xfrm = Xfrm::new(x, y, w, h);
    }
    data.view = Some([xfrm.w, xfrm.h]);
    data.check().map_err(|e| bad(UPDATE, e))?;
    store(s, UPDATE, id, &data, Some(xfrm))?;
    Ok(json!({"id": id}))
}
