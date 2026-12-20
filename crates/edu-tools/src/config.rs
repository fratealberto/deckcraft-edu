//! # config — the user's `tools.toml` (FORMATS.md §3)
//!
//! ## What it does
//! [`load`] reads `$XDG_CONFIG_HOME/deckcraft-edu/tools.toml` (`%APPDATA%\deckcraft-edu` on
//! Windows, `~/Library/Application Support/deckcraft-edu` on macOS); a missing file is an empty
//! configuration. Only `renderers` is interpreted so far; the other sections are kept as they are.
//! [`set_override`] replaces the file for this process (tests, embedders).
//!
//! ## Libraries used and why
//! `toml` with `serde`.
//!
//! ## Rust concepts used here
//! - `BTreeMap` keeps renderers sorted by name, so lists are stable.
//! - `static OVERRIDE: Mutex<Option<Tools>>`: `Mutex::new` is `const`, so no lazy start-up.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

use serde::Deserialize;

use crate::Error;

/// The largest `tools.toml` read, in bytes.
const MAX_FILE: u64 = 1 << 20;

/// The parts of `tools.toml` this version uses.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Tools {
    #[serde(default)]
    pub renderers: BTreeMap<String, Renderer>,
}

/// A diagram renderer: Kroki `urls` tried in order, or a local `cmd` with `args`.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Renderer {
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub urls: Vec<String>,
    pub cmd: Option<String>,
    #[serde(default)]
    pub args: Vec<String>,
    /// Seconds before a server or program is given up (default 20).
    pub timeout_s: Option<u64>,
    /// Kroki diagram options, sent as `Kroki-Diagram-Options-<name>` headers.
    #[serde(default)]
    pub options: BTreeMap<String, String>,
}

static OVERRIDE: Mutex<Option<Tools>> = Mutex::new(None);

/// Use `tools` instead of the user's file in this process (`None` goes back to the file).
pub fn set_override(tools: Option<Tools>) {
    *OVERRIDE.lock().unwrap_or_else(PoisonError::into_inner) = tools;
}

/// Where the user's `tools.toml` is, by the platform's convention.
pub fn user_path() -> Option<PathBuf> {
    let env = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty());
    let dir = if cfg!(target_os = "macos") {
        env("HOME").map(|h| PathBuf::from(h).join("Library/Application Support"))
    } else if cfg!(windows) {
        env("APPDATA").map(PathBuf::from)
    } else {
        // A relative XDG_CONFIG_HOME is ignored, as the XDG Base Directory spec says.
        env("XDG_CONFIG_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).or_else(|| env("HOME").map(|h| PathBuf::from(h).join(".config")))
    };
    dir.map(|d| d.join("deckcraft-edu").join("tools.toml"))
}

/// Parse a `tools.toml` text.
pub fn parse(text: &str) -> Result<Tools, Error> {
    toml::from_str(text).map_err(|e| Error::Config(e.to_string()))
}

/// The override, else the user's file; a missing file is an empty configuration.
pub fn load() -> Result<Tools, Error> {
    if let Some(tools) = OVERRIDE.lock().unwrap_or_else(PoisonError::into_inner).clone() {
        return Ok(tools);
    }
    #[cfg(target_arch = "wasm32")]
    return Ok(Tools::default());
    #[cfg(not(target_arch = "wasm32"))]
    {
        let Some(path) = user_path() else { return Ok(Tools::default()) };
        match std::fs::metadata(&path) {
            Err(_) => return Ok(Tools::default()),
            Ok(m) if m.len() > MAX_FILE => return Err(Error::Config(format!("{} is larger than 1 MiB", path.display()))),
            Ok(_) => {}
        }
        let text = std::fs::read_to_string(&path).map_err(|e| Error::Config(format!("{}: {e}", path.display())))?;
        parse(&text)
    }
}

impl Tools {
    /// The renderer `name`, or an error listing the ones there are.
    pub fn renderer(&self, name: &str) -> Result<&Renderer, Error> {
        self.renderers.get(name).ok_or_else(|| {
            let names: Vec<&str> = self.renderers.keys().map(String::as_str).collect();
            let hint = if names.is_empty() {
                " (it lists none: see edu/templates/tools.example.toml)".to_string()
            } else {
                format!(" (renderers: {})", names.join(", "))
            };
            Error::UnknownRenderer(name.to_string(), hint)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renderers_are_read_and_other_sections_ignored() {
        let tools = parse(
            r#"
            version = 1
            [envs.py]
            python = "/usr/bin/python3"
            [renderers.kroki]
            label = "Kroki"
            urls = ["http://localhost:8000", "https://kroki.io"]
            options = { "html-labels" = "false" }
            [renderers.graphviz]
            cmd = "dot"
            args = ["-Tsvg"]
            "#,
        )
        .unwrap();
        assert_eq!(tools.renderers.len(), 2);
        assert_eq!(tools.renderer("kroki").unwrap().urls.len(), 2);
        assert_eq!(tools.renderer("graphviz").unwrap().cmd.as_deref(), Some("dot"));
        let e = tools.renderer("nope").unwrap_err().to_string();
        assert!(e.contains("graphviz") && e.contains("kroki"), "{e}");
    }

    #[test]
    fn a_broken_file_is_an_error_not_an_empty_list() {
        assert!(matches!(parse("[renderers.x\nurls = 3"), Err(Error::Config(_))));
        assert!(matches!(parse("[renderers.x]\nurls = 3"), Err(Error::Config(_))));
    }
}
