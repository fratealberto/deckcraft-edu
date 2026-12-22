//! # run — start, watch and stop the programs of runs (F5, D-026, D-051)
//!
//! ## What it does
//! [`start`] starts a [`Plan`] and returns a run id; the program's stdout and stderr are read
//! line by line into the run's record (CRLF stripped, at most [`MAX_LINES`] kept), which
//! [`snapshot`] copies for the console. [`send`] types a line into the program, [`stop`] ends
//! it, a timeout ends it too. Ending a run ends its whole process tree:
//! - Linux and macOS: the program leads its own process group, and the group gets `SIGKILL`;
//! - a Windows program started from WSL: interop hides its Windows PID, so the run looks it up by
//!   the run's marker (a path unique to the run) in the Windows command lines, then runs
//!   `taskkill /T /F` before the WSL side is killed (D-026 point 3, D-051);
//! - Windows: `taskkill /T /F` on the child's PID.
//!
//! The web build has no programs: [`start`] says so.
//!
//! ## Libraries used and why
//! Only `std`: threads for the pipes and the watcher, `Mutex` for the shared record.
//!
//! ## Rust concepts used here
//! - `Arc<Mutex<Record>>`: the reader threads, the watcher and the UI share one record; `Arc`
//!   counts the owners, `Mutex` lets one of them change it at a time.
//! - `std::os::unix::process::CommandExt::process_group` (Unix only) starts the child as the
//!   leader of a new group, so one signal reaches every process it starts.

use std::collections::{BTreeMap, VecDeque};
#[cfg(not(target_arch = "wasm32"))]
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use crate::Error;
use crate::plan::Plan;

/// Lines kept per run; older ones are dropped (and counted).
pub const MAX_LINES: usize = 2000;
/// Longest line kept, in bytes.
#[cfg(not(target_arch = "wasm32"))]
const MAX_LINE: usize = 4096;
/// Runs kept after they end, oldest forgotten first.
#[cfg(not(target_arch = "wasm32"))]
const MAX_RUNS: usize = 32;

/// Which pipe a line came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stream {
    Out,
    Err,
    /// Typed into the program.
    In,
}

/// How a run is doing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State {
    Running,
    /// Ended by itself: its exit code, or the signal that ended it.
    Exited {
        code: Option<i32>,
        signal: Option<i32>,
    },
    Stopped,
    TimedOut,
    /// It could not start or be watched.
    Failed(String),
}

impl State {
    pub fn finished(&self) -> bool {
        *self != State::Running
    }

    /// Ended without an error.
    pub fn ok(&self) -> bool {
        matches!(self, State::Exited { code: Some(0), .. })
    }
}

/// A copy of a run's record.
#[derive(Clone, Debug)]
pub struct Snapshot {
    pub id: u64,
    pub command: String,
    pub lines: Vec<(Stream, String)>,
    /// Lines dropped from the start.
    pub dropped: usize,
    /// How many of the last `lines` are not finished yet (text without a line break, 0–2).
    pub partial: usize,
    pub state: State,
    pub elapsed: Duration,
    pub stdin: bool,
    /// The program reads input and has printed a prompt (text without a line break) since the
    /// last line sent: it is probably waiting for an answer.
    pub prompt: bool,
}

#[derive(Default)]
struct Record {
    command: String,
    lines: VecDeque<(Stream, String)>,
    dropped: usize,
    state: Option<State>,
    started: Option<std::time::Instant>,
    ended: Option<Duration>,
    stop: bool,
    /// Bytes after the last line break of stdout and stderr (a prompt waiting for input). Kept
    /// here, not in the readers, so `send` can put a prompt and its answer on one line.
    partial: [Vec<u8>; 2],
    #[cfg(not(target_arch = "wasm32"))]
    stdin: Option<std::process::ChildStdin>,
}

impl Record {
    #[cfg(not(target_arch = "wasm32"))]
    fn push(&mut self, stream: Stream, mut line: String) {
        if line.len() > MAX_LINE {
            let mut cut = MAX_LINE;
            while !line.is_char_boundary(cut) {
                cut -= 1;
            }
            line.truncate(cut);
            line.push('…');
        }
        self.lines.push_back((stream, line));
        while self.lines.len() > MAX_LINES {
            self.lines.pop_front();
            self.dropped += 1;
        }
    }
}

/// `bytes` as text, without the line-end characters.
fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).trim_end_matches(['\n', '\r']).to_string()
}

type Shared = Arc<Mutex<Record>>;

static RUNS: Mutex<BTreeMap<u64, Shared>> = Mutex::new(BTreeMap::new());
#[cfg(not(target_arch = "wasm32"))]
static NEXT: AtomicU64 = AtomicU64::new(1);

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

fn get(id: u64) -> Option<Shared> {
    lock(&RUNS).get(&id).cloned()
}

/// A copy of run `id`'s record.
pub fn snapshot(id: u64) -> Option<Snapshot> {
    let run = get(id)?;
    let r = lock(&run);
    let elapsed = r.ended.or_else(|| r.started.map(|s| s.elapsed())).unwrap_or_default();
    #[cfg(not(target_arch = "wasm32"))]
    let stdin = r.stdin.is_some();
    #[cfg(target_arch = "wasm32")]
    let stdin = false;
    let prompt = stdin && r.partial.iter().any(|p| !p.is_empty());
    let mut lines: Vec<(Stream, String)> = r.lines.iter().cloned().collect();
    let complete = lines.len();
    for (stream, bytes) in [(Stream::Out, &r.partial[0]), (Stream::Err, &r.partial[1])] {
        if !bytes.is_empty() {
            lines.push((stream, text(bytes)));
        }
    }
    let partial = lines.len() - complete;
    Some(Snapshot {
        id,
        command: r.command.clone(),
        lines,
        dropped: r.dropped,
        partial,
        state: r.state.clone().unwrap_or(State::Running),
        elapsed,
        stdin,
        prompt,
    })
}

/// Ask run `id` to end; `false` when there is no such run or it already ended.
pub fn stop(id: u64) -> bool {
    let Some(run) = get(id) else { return false };
    let mut r = lock(&run);
    let running = r.state.is_none();
    r.stop = true;
    running
}

/// Ids of the runs still going.
pub fn running() -> Vec<u64> {
    lock(&RUNS).iter().filter(|(_, r)| lock(r).state.is_none()).map(|(id, _)| *id).collect()
}

/// Stop every run (app exit, end of the show).
pub fn stop_all() {
    for id in running() {
        stop(id);
    }
}

/// Wait until run `id` ends or `limit` passes; its snapshot then.
pub fn wait(id: u64, limit: Duration) -> Option<Snapshot> {
    let until = std::time::Instant::now() + limit;
    loop {
        let s = snapshot(id)?;
        if s.state.finished() || std::time::Instant::now() >= until {
            return Some(s);
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn register(command: String) -> (u64, Shared) {
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let run: Shared = Arc::new(Mutex::new(Record { command, started: Some(std::time::Instant::now()), ..Record::default() }));
    let mut runs = lock(&RUNS);
    runs.insert(id, run.clone());
    // Forget the oldest finished runs.
    while runs.len() > MAX_RUNS {
        let Some(old) = runs.iter().find(|(_, r)| lock(r).state.is_some()).map(|(id, _)| *id) else { break };
        runs.remove(&old);
    }
    (id, run)
}

#[cfg(target_arch = "wasm32")]
pub fn start(_: &Plan, _: Option<&str>) -> Result<u64, Error> {
    Err(Error::Plan("programs can't run in the web version".into()))
}

#[cfg(target_arch = "wasm32")]
pub fn send(_: u64, _: &str) -> Result<(), Error> {
    Err(Error::Plan("programs can't run in the web version".into()))
}

#[cfg(not(target_arch = "wasm32"))]
pub use desktop::{send, start};

#[cfg(not(target_arch = "wasm32"))]
mod desktop {
    use std::io::{Read, Write as _};
    use std::process::{Child, Command, Stdio};
    use std::time::{Duration, Instant};

    use super::{Error, MAX_LINE, Plan, Shared, State, Stream, get, lock, register};

    /// How often the watcher looks at the child.
    const TICK: Duration = Duration::from_millis(25);

    /// Start `plan`; `marker` is a string unique to this run in the program's command line
    /// (a temporary file's path), used to find a Windows program's PID from WSL.
    pub fn start(plan: &Plan, marker: Option<&str>) -> Result<u64, Error> {
        let mut cmd = Command::new(&plan.program);
        cmd.args(&plan.args).envs(plan.env.iter().map(|(k, v)| (k, v))).stdout(Stdio::piped()).stderr(Stdio::piped());
        cmd.stdin(if plan.stdin { Stdio::piped() } else { Stdio::null() });
        if let Some(dir) = &plan.cwd {
            cmd.current_dir(dir);
        }
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut cmd, 0);
        let mut child = cmd.spawn().map_err(|e| Error::Plan(format!("can't start {}: {e}", plan.program)))?;
        let (id, run) = register(plan.display());
        let out = child.stdout.take();
        let err = child.stderr.take();
        lock(&run).stdin = child.stdin.take();
        let readers: Vec<_> =
            [(out.map(|o| Box::new(o) as Box<dyn Read + Send>), Stream::Out), (err.map(|e| Box::new(e) as Box<dyn Read + Send>), Stream::Err)]
                .into_iter()
                .filter_map(|(pipe, stream)| pipe.map(|p| (p, stream)))
                .map(|(pipe, stream)| {
                    let run = run.clone();
                    std::thread::spawn(move || read(pipe, stream, &run))
                })
                .collect();
        let windows = plan.windows.then(|| marker.map(str::to_string)).flatten();
        let timeout = plan.timeout_s.map(Duration::from_secs);
        std::thread::spawn(move || {
            let state = watch(&mut child, &run, timeout, windows.as_deref());
            // The pipes close when the process tree ends: read what is left first.
            for r in readers {
                let _ = r.join();
            }
            let mut r = lock(&run);
            r.stdin = None;
            r.ended = r.started.map(|s| s.elapsed());
            r.state = Some(state);
        });
        Ok(id)
    }

    /// Type `text` and a line break into run `id`.
    pub fn send(id: u64, text: &str) -> Result<(), Error> {
        let run = get(id).ok_or_else(|| Error::Plan(format!("no run {id}")))?;
        let mut r = lock(&run);
        let Some(stdin) = r.stdin.as_mut() else { return Err(Error::Plan("this program does not read input".into())) };
        let sent = stdin.write_all(text.as_bytes()).and_then(|()| stdin.write_all(b"\n")).and_then(|()| stdin.flush());
        if let Err(e) = sent {
            r.stdin = None;
            return Err(Error::Plan(format!("the program no longer reads input: {e}")));
        }
        // The prompt waiting on the line (`name? `, Python's `>>> `) goes with its answer, as a
        // terminal shows it.
        let prompt: Vec<u8> = r.partial.iter_mut().flat_map(std::mem::take).collect();
        r.push(Stream::In, format!("{}{text}", super::text(&prompt)));
        Ok(())
    }

    /// Read `pipe` into the record: whole lines, and the text after the last break as `partial`
    /// (so a prompt shows before its input is typed).
    fn read(mut pipe: Box<dyn Read + Send>, stream: Stream, run: &Shared) {
        let slot = usize::from(stream == Stream::Err);
        let mut chunk = [0u8; 8192];
        loop {
            let n = pipe.read(&mut chunk).unwrap_or(0);
            let mut r = lock(run);
            if n == 0 {
                let rest = std::mem::take(&mut r.partial[slot]);
                if !rest.is_empty() {
                    r.push(stream, super::text(&rest));
                }
                return;
            }
            r.partial[slot].extend_from_slice(chunk.get(..n).unwrap_or_default());
            while let Some(at) = r.partial[slot].iter().position(|b| *b == b'\n') {
                let line: Vec<u8> = r.partial[slot].drain(..=at).collect();
                r.push(stream, super::text(&line));
            }
            // A partial line too long to wait for becomes a line of its own.
            if r.partial[slot].len() > MAX_LINE {
                let rest = std::mem::take(&mut r.partial[slot]);
                r.push(stream, super::text(&rest));
            }
        }
    }

    fn watch(child: &mut Child, run: &Shared, timeout: Option<Duration>, windows_marker: Option<&str>) -> State {
        let started = Instant::now();
        loop {
            match child.try_wait() {
                Ok(Some(status)) => {
                    #[cfg(unix)]
                    let signal = std::os::unix::process::ExitStatusExt::signal(&status);
                    #[cfg(not(unix))]
                    let signal = None;
                    return State::Exited { code: status.code(), signal };
                }
                Ok(None) => {}
                Err(e) => return State::Failed(e.to_string()),
            }
            let stop = lock(run).stop;
            let late = timeout.is_some_and(|t| started.elapsed() >= t);
            if stop || late {
                end_tree(child, windows_marker);
                return if stop { State::Stopped } else { State::TimedOut };
            }
            std::thread::sleep(TICK);
        }
    }

    /// End the child and every process it started.
    fn end_tree(child: &mut Child, windows_marker: Option<&str>) {
        if let Some(marker) = windows_marker {
            for pid in windows_pids(marker) {
                taskkill(pid);
            }
        }
        #[cfg(windows)]
        taskkill(child.id());
        #[cfg(unix)]
        {
            // The child leads its own group (process_group(0)): `kill -KILL -<pgid>` ends all of it.
            let _ = Command::new("kill").args(["-KILL", "--", &format!("-{}", child.id())]).stdout(Stdio::null()).stderr(Stdio::null()).status();
        }
        let _ = child.kill();
        let _ = child.wait();
    }

    /// Windows PIDs of the processes whose command line contains `marker` (from WSL).
    fn windows_pids(marker: &str) -> Vec<u32> {
        // Single quotes are doubled inside a PowerShell single-quoted string; wildcards escaped.
        let pattern = marker.replace('\'', "''").replace('[', "`[").replace(']', "`]").replace('*', "`*").replace('?', "`?");
        let script = format!(
            "Get-CimInstance Win32_Process | Where-Object {{ $_.CommandLine -like '*{pattern}*' -and $_.Name -ne 'powershell.exe' }} | ForEach-Object {{ $_.ProcessId }}"
        );
        let Ok(out) = Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", &script])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
        else {
            return Vec::new();
        };
        String::from_utf8_lossy(&out.stdout).lines().filter_map(|l| l.trim().parse().ok()).collect()
    }

    /// `taskkill /T /F`: its messages are in the OEM code page, so only its exit matters (D-026).
    fn taskkill(pid: u32) {
        let _ = Command::new("taskkill.exe").args(["/T", "/F", "/PID", &pid.to_string()]).stdout(Stdio::null()).stderr(Stdio::null()).status();
    }

    #[cfg(all(test, unix))]
    mod tests {
        use super::super::*;
        use std::time::Duration;

        fn plan(program: &str, args: &[&str]) -> Plan {
            Plan {
                program: program.into(),
                args: args.iter().map(|a| a.to_string()).collect(),
                env: vec![("EDU_X".into(), "42".into())],
                cwd: None,
                timeout_s: None,
                stdin: false,
                windows: false,
            }
        }

        #[test]
        fn output_is_read_line_by_line_with_its_stream_and_exit_code() {
            let id = start(&plan("sh", &["-c", "echo one; echo two >&2; printf 'three\\r\\n'; echo $EDU_X; exit 3"]), None).unwrap();
            let s = wait(id, Duration::from_secs(10)).unwrap();
            assert_eq!(s.state, State::Exited { code: Some(3), signal: None });
            let out: Vec<&str> = s.lines.iter().filter(|(k, _)| *k == Stream::Out).map(|(_, l)| l.as_str()).collect();
            assert_eq!(out, ["one", "three", "42"]);
            assert!(s.lines.contains(&(Stream::Err, "two".into())));
        }

        #[test]
        fn stop_and_timeout_end_the_whole_process_tree() {
            // The child starts a grandchild that would outlive a plain kill.
            let id = start(&plan("sh", &["-c", "sleep 30 & echo started; wait"]), None).unwrap();
            while snapshot(id).unwrap().lines.is_empty() {
                std::thread::sleep(Duration::from_millis(10));
            }
            assert!(stop(id));
            let s = wait(id, Duration::from_secs(5)).unwrap();
            assert_eq!(s.state, State::Stopped, "the pipes closed, so no process kept them open");
            let mut p = plan("sleep", &["30"]);
            p.timeout_s = Some(1);
            let s = wait(start(&p, None).unwrap(), Duration::from_secs(5)).unwrap();
            assert_eq!(s.state, State::TimedOut);
        }

        #[test]
        fn input_reaches_the_program_and_a_missing_program_is_an_error() {
            let mut p = plan("sh", &["-c", "read a; echo got $a"]);
            p.stdin = true;
            let id = start(&p, None).unwrap();
            send(id, "hello").unwrap();
            let s = wait(id, Duration::from_secs(5)).unwrap();
            assert!(s.lines.contains(&(Stream::Out, "got hello".into())), "{:?}", s.lines);
            assert!(s.lines.contains(&(Stream::In, "hello".into())));
            // A prompt without a line break shows while the program waits.
            let mut p = plan("sh", &["-c", "printf 'name? '; read a; echo ok"]);
            p.stdin = true;
            let id = start(&p, None).unwrap();
            let until = std::time::Instant::now() + Duration::from_secs(5);
            while !snapshot(id).unwrap().lines.contains(&(Stream::Out, "name? ".into())) {
                assert!(std::time::Instant::now() < until, "{:?}", snapshot(id).unwrap().lines);
                std::thread::sleep(Duration::from_millis(10));
            }
            assert!(snapshot(id).unwrap().prompt, "a prompt is waiting for its answer");
            send(id, "x").unwrap();
            assert!(!snapshot(id).unwrap().prompt, "answered");
            let s = wait(id, Duration::from_secs(5)).unwrap();
            assert!(s.state.ok());
            // The prompt and its answer share a line, as in a terminal; the prompt is not shown again.
            let texts: Vec<&str> = s.lines.iter().map(|(_, t)| t.as_str()).collect();
            assert_eq!(texts, ["name? x", "ok"], "{:?}", s.lines);
            assert!(start(&plan("/no/such/program", &[]), None).is_err());
        }
    }
}
