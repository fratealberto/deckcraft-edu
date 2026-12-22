//! # trust — presentations whose tools the user enabled, remembered (F4c, D-070)
//!
//! ## What it does
//! Like Office's trusted documents for macros: once the user has seen a deck's tools and enabled
//! them, the choice is kept in `trust.json` beside `tools.toml`, as the hash of the deck's tools
//! copy. The same copy is trusted at the next open; a changed copy (other commands) asks again.
//! With `remember` off, enabling lasts only while the app runs, and **forget** empties the list.
//! Without a configuration folder (the web build) nothing is written.
//!
//! ## Libraries used and why
//! `serde_json` for the small file; `edu_code::file::hash` (SHA-256) for a hash that stays the
//! same across builds, unlike `std`'s `DefaultHasher`.
//!
//! ## Rust concepts used here
//! - A `static Mutex<Option<Store>>` filled on first use: the file is read once, and again when
//!   the configuration path changes (tests point it at a temporary folder).

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde_json::{Value, json};

#[derive(Debug)]
struct Store {
    /// The file it was read from (`None`: nowhere to keep it).
    path: Option<PathBuf>,
    remember: bool,
    decks: BTreeSet<String>,
}

static STORE: Mutex<Option<Store>> = Mutex::new(None);

fn path() -> Option<PathBuf> {
    Some(edu_tools::config::user_path()?.with_file_name("trust.json"))
}

fn read(path: Option<PathBuf>) -> Store {
    let v: Value = path.as_ref().and_then(|p| std::fs::read_to_string(p).ok()).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    let decks = v["decks"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect();
    Store { path, remember: v["remember"].as_bool().unwrap_or(true), decks }
}

/// The store for the current configuration path.
fn store() -> MutexGuard<'static, Option<Store>> {
    let mut s = STORE.lock().unwrap_or_else(PoisonError::into_inner);
    let now = path();
    if s.as_ref().is_none_or(|s| s.path != now) {
        *s = Some(read(now));
    }
    s
}

fn save(s: &Store) -> Result<(), String> {
    let Some(path) = &s.path else { return Ok(()) };
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let text = json!({"remember": s.remember, "decks": s.decks}).to_string();
    std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
}

/// Whether a tools copy of hash `hash` was enabled before and remembered.
pub fn knows(hash: &str) -> bool {
    store().as_ref().is_some_and(|s| s.remember && s.decks.contains(hash))
}

/// Remember `hash` as enabled, when remembering is on.
pub fn add(hash: &str) -> Result<(), String> {
    let mut g = store();
    let Some(s) = g.as_mut() else { return Ok(()) };
    if !s.remember || !s.decks.insert(hash.to_string()) {
        return Ok(());
    }
    save(s)
}

/// Whether enabled presentations are remembered, and how many are.
pub fn state() -> (bool, usize) {
    store().as_ref().map_or((true, 0), |s| (s.remember, s.decks.len()))
}

/// Turn remembering on or off; off also forgets the remembered ones.
pub fn set_remember(on: bool) -> Result<(), String> {
    let mut g = store();
    let Some(s) = g.as_mut() else { return Ok(()) };
    s.remember = on;
    if !on {
        s.decks.clear();
    }
    save(s)
}

/// Forget every remembered presentation; the number forgotten.
pub fn forget() -> Result<usize, String> {
    let mut g = store();
    let Some(s) = g.as_mut() else { return Ok(0) };
    let n = s.decks.len();
    s.decks.clear();
    save(s)?;
    Ok(n)
}
