//! # python — a docstring read by the user's Python environment (as `pyhelp`/`cvhelp`)
//!
//! ## What it does
//! [`start`] writes the small dumper script (`dump.py`, kept beside this file and built into the
//! app) to a temporary folder and runs it with an environment of `tools.toml`: it imports the
//! symbol's module and writes the signature, the docstring, the version and, for a class, its
//! public methods as JSON lines. [`finish`] reads them back once the run has ended. [`lookup`]
//! does both and waits, for the CLI and agents; the window polls instead, so it never freezes
//! while a heavy library (TensorFlow, PyTorch) is imported.
//!
//! ## Libraries used and why
//! `edu-tools` plans and runs the interpreter as it runs code blocks (WSL ↔ Windows paths,
//! `activate` prefixes, `PYTHONUTF8`, Stop).
//!
//! ## Rust concepts used here
//! - `include_str!` puts the script's text into the binary at build time, so there is no file to
//!   install next to the app.

use std::path::PathBuf;
use std::time::Duration;

use edu_tools::config::{Runner, Tools};
use edu_tools::plan::{Vars, plan};
use edu_tools::platform;
use edu_tools::run::{self, Stream};

use crate::normalize::Raw;

/// The dumper script.
const DUMPER: &str = include_str!("dump.py");
/// The longest wait of [`lookup`]: importing a large library can take a while.
pub const WAIT: Duration = Duration::from_secs(120);

/// A dumper run in progress.
#[derive(Clone, Debug)]
pub struct Started {
    pub run: u64,
    /// The command line, for messages.
    pub command: String,
    dir: PathBuf,
}

/// Is `symbol` a dotted Python name (`cv2.GaussianBlur`, `numpy.fft.fft`)?
pub fn valid_symbol(symbol: &str) -> bool {
    !symbol.is_empty()
        && symbol.len() <= 200
        && symbol
            .split('.')
            .all(|p| p.chars().next().is_some_and(|c| c.is_alphabetic() || c == '_') && p.chars().all(|c| c.is_alphanumeric() || c == '_'))
}

/// Start the dumper with `env` (a name of `[envs]`) for `symbols`.
pub fn start(tools: &Tools, env: &str, symbols: &[String]) -> Result<Started, String> {
    if let Some(bad) = symbols.iter().find(|s| !valid_symbol(s)) {
        return Err(format!("`{bad}` is not a Python name such as `cv2.GaussianBlur`"));
    }
    let env = tools.env(env).map_err(|e| e.to_string())?;
    static COUNT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("deckcraft-edu-docs-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let script = dir.join("dump.py");
    std::fs::write(&script, DUMPER).map_err(|e| format!("{}: {e}", script.display()))?;
    let mut args: Vec<String> = ["-I", "{file}", "--out", "{outdir}"].map(String::from).to_vec();
    args.extend(symbols.iter().cloned());
    let runner = Runner { platform: env.platform, cmd: Some("{python}".into()), args, timeout_s: Some(WAIT.as_secs()), ..Runner::default() };
    let text = |p: &PathBuf| p.to_string_lossy().into_owned();
    let vars = Vars { file: Some(text(&script)), outdir: Some(text(&dir)), cwd: Some(text(&dir)), ..Vars::default() };
    let planned = plan(&runner, Some(env), &vars, &platform::host(), || std::env::var("HOME").ok()).map_err(|e| e.to_string())?;
    let run = run::start(&planned, None).map_err(|e| e.to_string())?;
    Ok(Started { run, command: planned.display(), dir })
}

/// The entries once the run has ended; `None` while it still runs.
pub fn finish(started: &Started) -> Option<Result<Vec<Raw>, String>> {
    let snap = run::snapshot(started.run)?;
    if !snap.state.finished() {
        return None;
    }
    let out = std::fs::read_to_string(started.dir.join("docs.jsonl"));
    let _ = std::fs::remove_dir_all(&started.dir);
    let errors: Vec<&str> = snap.lines.iter().filter(|(s, _)| *s == Stream::Err).map(|(_, l)| l.as_str()).collect();
    let tail = errors[errors.len().saturating_sub(4)..].join("\n");
    let Ok(out) = out else {
        return Some(Err(format!(
            "{} produced no documentation ({:?}){}",
            started.command,
            snap.state,
            if tail.is_empty() { String::new() } else { format!(":\n{tail}") }
        )));
    };
    Some(Ok(out.lines().filter_map(|l| serde_json::from_str::<Raw>(l).ok()).collect()))
}

/// Read `symbol` with `env` and wait for it (at most [`WAIT`]).
pub fn lookup(tools: &Tools, env: &str, symbol: &str) -> Result<Raw, String> {
    let started = start(tools, env, &[symbol.to_string()])?;
    run::wait(started.run, WAIT + Duration::from_secs(5));
    let mut found = match finish(&started) {
        Some(r) => r?,
        None => {
            run::stop(started.run);
            return Err(format!("{} did not finish in {} s", started.command, WAIT.as_secs()));
        }
    };
    let raw = found.pop().ok_or_else(|| format!("{} gave no entry for `{symbol}`", started.command))?;
    match raw.error.clone() {
        Some(e) => Err(format!("`{symbol}`: {e}")),
        None => Ok(raw),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_dotted_python_names_are_looked_up() {
        assert!(valid_symbol("cv2.GaussianBlur") && valid_symbol("numpy.fft.fft") && valid_symbol("_x.y1"));
        for bad in ["", "cv2.", ".x", "a b", "x;import os", "1abc", "os.system('x')"] {
            assert!(!valid_symbol(bad), "{bad}");
        }
    }
}
