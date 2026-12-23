//! # config — the user's `tools.toml` (FORMATS.md §3)
//!
//! ## What it does
//! [`load`] reads `$XDG_CONFIG_HOME/deckcraft-edu/tools.toml` (`%APPDATA%\deckcraft-edu` on
//! Windows, `~/Library/Application Support/deckcraft-edu` on macOS); a missing file is an empty
//! configuration. It holds environments (`envs`), runners, documentation providers and diagram
//! renderers; [`Tools::runner_for`] finds the runner of a file extension. `[aliases]` name logical
//! environments (`opencv = ["winmambadevel", "wsl_med"]`, D-095) that [`Tools::resolve_env`]
//! turns into the first environment this computer can start.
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

use serde::{Deserialize, Serialize};

use crate::Error;
use crate::platform::{Host, Platform};

/// The name of the built-in Python runner, used when `tools.toml` has none for `.py` files.
pub const DEFAULT_PYTHON: &str = "python (built in)";

/// The largest `tools.toml` read, in bytes.
#[cfg(not(target_arch = "wasm32"))]
const MAX_FILE: u64 = 1 << 20;

/// The parts of `tools.toml` this version uses.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Tools {
    #[serde(default)]
    pub envs: BTreeMap<String, Env>,
    #[serde(default)]
    pub runners: BTreeMap<String, Runner>,
    #[serde(default)]
    pub docs: Docs,
    #[serde(default)]
    pub renderers: BTreeMap<String, Renderer>,
    /// Logical environments: a name lessons use, and the environments it may be, best first.
    #[serde(default)]
    pub aliases: BTreeMap<String, Vec<String>>,
}

/// An interpreter environment (venv, conda, a system Python).
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
pub struct Env {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub label: String,
    #[serde(default)]
    pub platform: Platform,
    /// The interpreter, as this host starts it (`~` is expanded).
    #[serde(default)]
    pub python: String,
    /// A command put in front of the runner's (`["mamba", "run", "-n", "x"]`).
    #[serde(default, skip_serializing_if = "Vec::is_empty", deserialize_with = "activate")]
    pub activate: Vec<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub env_vars: BTreeMap<String, String>,
    /// Python files run here when no runner lists `py` (the built-in Python runner).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub default: bool,
}

/// A program that runs code: `cmd` and `args` with placeholders (FORMATS.md §3).
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
pub struct Runner {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub label: String,
    #[serde(default)]
    pub platform: Platform,
    pub cmd: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub args: Vec<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub env_vars: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cwd: Option<String>,
    /// File extensions it runs, without the dot.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub extensions: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timeout_s: Option<u64>,
    /// The console may type into the program.
    #[serde(default)]
    pub stdin: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_env: Option<String>,
    /// Arguments that start the program interactively (the show's console, F5f), in place of `args`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub repl: Vec<String>,
    /// Lines typed into the interactive program when it starts (`import numpy as np`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub repl_init: Vec<String>,
    /// Pictures the program makes go to the slide (F5g): the run gets a folder in `EDU_FIGURES`,
    /// and Python's matplotlib saves its figures there.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub figures: bool,
}

/// `[docs]`: documentation providers (F6).
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Docs {
    #[serde(default)]
    pub providers: BTreeMap<String, Runner>,
    /// The folder holding Dash/Zeal docsets (`*.docset`), e.g. Zeal's docset folder (D-061).
    pub docsets: Option<String>,
}

/// `activate`: a command prefix. The name `"conda"` (PATH set up for a conda env) is not
/// supported yet, so it is refused with a hint rather than ignored (rule 15).
fn activate<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Activate {
        Prefix(Vec<String>),
        Named(String),
    }
    match Activate::deserialize(d)? {
        Activate::Prefix(v) => Ok(v),
        Activate::Named(name) => Err(serde::de::Error::custom(format!(
            "activate = \"{name}\" is not supported yet: give a command prefix such as [\"conda\", \"run\", \"-n\", \"ENV\"]"
        ))),
    }
}

/// A diagram renderer: Kroki `urls` tried in order, or a local `cmd` with `args`.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
pub struct Renderer {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub label: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub urls: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cmd: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub args: Vec<String>,
    /// Seconds before a server or program is given up (default 20).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timeout_s: Option<u64>,
    /// Kroki diagram options, sent as `Kroki-Diagram-Options-<name>` headers.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub options: BTreeMap<String, String>,
}

static OVERRIDE: Mutex<Option<Tools>> = Mutex::new(None);

/// Use `tools` instead of the user's file in this process (`None` goes back to the file).
pub fn set_override(tools: Option<Tools>) {
    *OVERRIDE.lock().unwrap_or_else(PoisonError::into_inner) = tools;
}

static PATH_OVERRIDE: Mutex<Option<PathBuf>> = Mutex::new(None);

/// Read and write `path` as the user's `tools.toml` in this process (tests; `None`: the usual place).
pub fn set_user_path(path: Option<PathBuf>) {
    *PATH_OVERRIDE.lock().unwrap_or_else(PoisonError::into_inner) = path;
}

/// Where the user's `tools.toml` is, by the platform's convention.
pub fn user_path() -> Option<PathBuf> {
    if let Some(p) = PATH_OVERRIDE.lock().unwrap_or_else(PoisonError::into_inner).clone() {
        return Some(p);
    }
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
    /// The runner `name`, or an error listing the ones there are.
    pub fn runner(&self, name: &str) -> Result<&Runner, Error> {
        self.runners.get(name).ok_or_else(|| Error::Unknown("runner", name.to_string(), list(self.runners.keys())))
    }

    /// The runner a block or console names, as [`Tools::runner`]; the built-in Python runner's
    /// name ([`DEFAULT_PYTHON`], which a console keeps after a run) is not in the file, so it
    /// stands for that runner on `env` (see [`Tools::runner_or_python`]).
    pub fn named_runner(&self, name: &str, env: Option<&str>, host: &Host) -> Result<(String, Runner), Error> {
        match self.runners.get(name) {
            Some(r) => Ok((name.to_string(), r.clone())),
            None if name == DEFAULT_PYTHON => {
                self.runner_or_python(&["py"], env, host).ok_or_else(|| Error::Unknown("runner", name.to_string(), list(self.runners.keys())))
            }
            None => self.runner(name).map(|r| (name.to_string(), r.clone())),
        }
    }

    /// The environment `name` on this computer (see [`Tools::resolve_env`]).
    pub fn env(&self, name: &str) -> Result<&Env, Error> {
        self.resolve_env(name, &crate::platform::host()).map(|(_, e)| e)
    }

    /// The environment a run uses: the element's own (`element`, a code block's or launch
    /// button's, maybe a lesson's logical name) when this computer resolves it, else the
    /// runner's `default_env`; with neither, the element's name's error, or none.
    pub fn run_env(&self, element: Option<&str>, runner: Option<&str>) -> Result<Option<&Env>, Error> {
        if let Some(e) = element.and_then(|n| self.env(n).ok()) {
            return Ok(Some(e));
        }
        match runner.or(element) {
            Some(n) => self.env(n).map(Some),
            None => Ok(None),
        }
    }

    /// The environment `name` stands for on `host`, with its own name: an environment of that
    /// name; else, for an alias, the first of its environments `host` can start, in the alias's
    /// order (a Windows one from WSL through interop, a Linux one through `wsl.exe` from
    /// Windows); else, for a name
    /// neither knows (a lesson's logical environment this computer has not set up), the
    /// environment marked Default Python (D-095). An error lists the names there are.
    pub fn resolve_env(&self, name: &str, host: &Host) -> Result<(&str, &Env), Error> {
        if let Some((n, e)) = self.envs.get_key_value(name) {
            return Ok((n.as_str(), e));
        }
        let starts = |e: &Env| host.runs(e.platform);
        let found = self.aliases.get(name).and_then(|list| list.iter().filter_map(|n| self.envs.get_key_value(n.as_str())).find(|(_, e)| starts(e)));
        found
            .or_else(|| self.envs.iter().find(|(_, e)| e.default && starts(e)))
            .map(|(n, e)| (n.as_str(), e))
            .ok_or_else(|| Error::Unknown("environment", name.to_string(), list(self.envs.keys().chain(self.aliases.keys()))))
    }

    /// The Python environments that may read documentation on `host`, best first: the one
    /// marked Default Python, then those of this computer's own platform, then the others it can
    /// start (D-101). Documentation is looked up in the first that has the module.
    pub fn docs_envs(&self, host: &Host) -> Vec<String> {
        let own = if *host == Host::Windows { Platform::Windows } else { Platform::Linux };
        let mut envs: Vec<(&String, &Env)> = self.envs.iter().filter(|(_, e)| !e.python.trim().is_empty() && host.runs(e.platform)).collect();
        envs.sort_by_key(|(_, e)| (!e.default, e.platform != own));
        envs.into_iter().map(|(n, _)| n.clone()).collect()
    }

    /// Add a presentation's tools to the user's (`self`): only the entries the user lacks, and no
    /// Python runner when the user marked a Python environment `default` and has no Python runner
    /// of their own, since that mark says where the user wants Python to run (author 2026-12-23).
    pub fn add_deck(&mut self, deck: Tools) {
        let own_python = self.envs.values().any(|e| e.default && !e.python.trim().is_empty()) && self.runner_for(&["py"]).is_none();
        for (name, env) in deck.envs {
            self.envs.entry(name).or_insert(env);
        }
        for (name, list) in deck.aliases {
            self.aliases.entry(name).or_insert(list);
        }
        for (name, runner) in deck.runners {
            if own_python && runner.extensions.iter().any(|e| e.trim_start_matches('.').eq_ignore_ascii_case("py")) {
                continue;
            }
            self.runners.entry(name).or_insert(runner);
        }
    }

    /// The first runner (by name) that runs files with one of `extensions`.
    pub fn runner_for<'a>(&'a self, extensions: &[&str]) -> Option<(&'a str, &'a Runner)> {
        self.runners
            .iter()
            .find(|(_, r)| r.extensions.iter().any(|e| extensions.iter().any(|x| x.eq_ignore_ascii_case(e.trim_start_matches('.')))))
            .map(|(name, r)| (name.as_str(), r))
    }

    /// The runner for one of `extensions`. When no runner lists them and they are Python's, the
    /// built-in Python runner ([`DEFAULT_PYTHON`]) on environment `env` when it names one, else
    /// on the environment marked `default`, else the first Python environment of this computer's
    /// own platform, else the first one `host` can start (author 2026-12-22: an environment is
    /// enough to run Python).
    pub fn runner_or_python(&self, extensions: &[&str], env: Option<&str>, host: &Host) -> Option<(String, Runner)> {
        if let Some((name, r)) = self.runner_for(extensions) {
            return Some((name.to_string(), r.clone()));
        }
        if !extensions.iter().any(|e| e.eq_ignore_ascii_case("py") || e.eq_ignore_ascii_case("python")) {
            return None;
        }
        let own = if *host == Host::Windows { Platform::Windows } else { Platform::Linux };
        let pythons = || self.envs.iter().filter(|(_, e)| !e.python.trim().is_empty() && host.runs(e.platform));
        let (name, e) = env
            .and_then(|n| self.envs.get_key_value(n))
            .or_else(|| pythons().find(|(_, e)| e.default))
            .or_else(|| pythons().find(|(_, e)| e.platform == own))
            .or_else(|| pythons().next())?;
        let words = |w: &[&str]| w.iter().map(|a| a.to_string()).collect::<Vec<_>>();
        let runner = Runner {
            label: "Python".into(),
            platform: e.platform,
            cmd: Some("{python}".into()),
            args: words(&["-u", "{file}"]),
            extensions: words(&["py"]),
            stdin: true,
            default_env: Some(name.clone()),
            repl: words(&["-i", "-q", "-u"]),
            figures: true,
            ..Runner::default()
        };
        Some((DEFAULT_PYTHON.to_string(), runner))
    }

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

/// " (names: a, b)", or a hint when there are none.
fn list<'a>(names: impl Iterator<Item = &'a String>) -> String {
    let names: Vec<&str> = names.map(String::as_str).collect();
    if names.is_empty() {
        " (tools.toml lists none: see edu/templates/tools.example.toml)".into()
    } else {
        format!(" (there are: {})", names.join(", "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_logical_environment_is_the_first_of_its_envs_this_computer_can_start() {
        let tools = parse(
            r#"
            [envs.winmamba]
            platform = "windows"
            python = 'C:\m\python.exe'
            [envs.wsl_med]
            platform = "linux"
            python = "/m/python"
            default = true
            [aliases]
            opencv = ["winmamba", "wsl_med"]
            keras = ["wsl_med"]
            "#,
        )
        .unwrap();
        let name = |n: &str, host: Host| tools.resolve_env(n, &host).map(|(n, _)| n.to_string()).unwrap();
        assert_eq!(name("opencv", Host::Windows), "winmamba");
        assert_eq!(name("opencv", Host::Linux), "wsl_med", "a Windows environment can't start on Linux");
        assert_eq!(name("opencv", Host::Wsl { distro: "U".into() }), "winmamba", "the alias's order wins where both start");
        assert_eq!(name("keras", Host::Windows), "wsl_med", "a Linux env runs through wsl.exe from Windows");
        assert_eq!(name("torch", Host::Linux), "wsl_med", "an unknown name runs on the Default Python");
        assert_eq!(name("winmamba", Host::Linux), "winmamba", "an environment's own name is kept");
        let none = parse("[envs.a]\npython = \"p\"\n[aliases]\nx = [\"a\"]").unwrap();
        // Without a Default Python, a lesson's unknown name runs on the runner's own environment.
        assert_eq!(none.run_env(Some("torch"), Some("a")).unwrap().map(|e| e.python.as_str()), Some("p"));
        assert!(none.run_env(Some("torch"), None).is_err() && none.run_env(None, None).unwrap().is_none());
        let e = none.resolve_env("torch", &Host::Linux).unwrap_err().to_string();
        assert!(e.contains('a') && e.contains('x'), "{e}");
    }

    #[test]
    fn documentation_tries_the_default_python_then_this_computers_own_envs() {
        let tools = parse(
            "[envs.a_win]\nplatform = \"windows\"\npython = 'C:\\p.exe'\n[envs.b_lin]\nplatform = \"linux\"\npython = \"/p\"\n[envs.c_lin]\nplatform = \"linux\"\npython = \"/q\"\ndefault = true\n[envs.d]\nplatform = \"linux\"",
        )
        .unwrap();
        assert_eq!(tools.docs_envs(&Host::Wsl { distro: "U".into() }), ["c_lin", "b_lin", "a_win"]);
        assert_eq!(tools.docs_envs(&Host::Linux), ["c_lin", "b_lin"], "no Windows env on Linux, none without an interpreter");
    }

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
    fn with_environments_but_no_python_runner_python_runs_on_this_computers_environment() {
        let tools = parse(
            r#"
            [envs.wsl]
            platform = "linux"
            python = "/opt/py/bin/python"
            [envs.win]
            platform = "windows"
            python = 'C:\py\python.exe'
            [envs.win2]
            platform = "windows"
            python = 'C:\py2\python.exe'
            "#,
        )
        .unwrap();
        let env_of = |host: &Host, env: Option<&str>| tools.runner_or_python(&["py"], env, host).and_then(|(_, r)| r.default_env);
        assert_eq!(env_of(&Host::Windows, None).as_deref(), Some("win"));
        assert_eq!(env_of(&Host::Linux, None).as_deref(), Some("wsl"));
        assert_eq!(env_of(&Host::Windows, Some("wsl")).as_deref(), Some("wsl"), "the chosen environment wins");
        assert!(tools.runner_or_python(&["c"], None, &Host::Linux).is_none(), "only Python has a built-in runner");
        let again = tools.named_runner(DEFAULT_PYTHON, Some("win"), &Host::Windows).map(|(_, r)| r.default_env);
        assert_eq!(again.ok().flatten().as_deref(), Some("win"), "a console's built-in runner name runs again");
        assert!(tools.named_runner("missing", None, &Host::Linux).is_err());
        let mut marked = tools.clone();
        if let Some(e) = marked.envs.get_mut("win2") {
            e.default = true;
        }
        let env = marked.runner_or_python(&["py"], None, &Host::Windows).and_then(|(_, r)| r.default_env);
        assert_eq!(env.as_deref(), Some("win2"), "the environment marked default wins");
        assert!(Tools::default().runner_or_python(&["py"], None, &Host::Linux).is_none(), "an environment is needed");
    }

    #[test]
    fn a_decks_python_runner_gives_way_to_the_users_default_environment() {
        let deck = parse("[envs.far]\nplatform = \"linux\"\npython = \"/far/python\"\n[runners.python]\ncmd = \"{python}\"\nextensions = [\"py\"]\ndefault_env = \"far\"\n[runners.sh]\ncmd = \"bash\"\nextensions = [\"sh\"]").unwrap();
        let user = parse("[envs.mine]\nplatform = \"windows\"\npython = 'C:\\py\\python.exe'").unwrap();
        let env_with = |mut user: Tools| {
            user.add_deck(deck.clone());
            (user.runner_or_python(&["py"], None, &Host::Windows).and_then(|(_, r)| r.default_env), user.runner_for(&["sh"]).is_some())
        };
        assert_eq!(env_with(user.clone()), (Some("far".into()), true), "without a mark the deck's runner is used");
        let mut marked = user;
        if let Some(e) = marked.envs.get_mut("mine") {
            e.default = true;
        }
        assert_eq!(env_with(marked), (Some("mine".into()), true), "the marked environment wins; other runners still come");
    }

    #[test]
    fn the_template_reads_and_runners_are_found_by_extension() {
        let tools = parse(include_str!("../../../edu/templates/tools.example.toml")).unwrap();
        assert!(tools.envs.len() >= 2 && tools.runners.len() >= 3 && !tools.docs.providers.is_empty());
        assert_eq!(tools.runner_for(&["PY"]).map(|(n, _)| n), Some("python"));
        assert_eq!(tools.runner_for(&["cc", "cpp"]).map(|(n, _)| n), Some("cpp"));
        assert!(tools.runner_for(&["rs"]).is_none());
        assert!(tools.env("nope").unwrap_err().to_string().contains("tf215"));
        assert!(parse("[envs.x]\nactivate = \"conda\"").unwrap_err().to_string().contains("prefix"));
    }

    #[test]
    fn a_broken_file_is_an_error_not_an_empty_list() {
        assert!(matches!(parse("[renderers.x\nurls = 3"), Err(Error::Config(_))));
        assert!(matches!(parse("[renderers.x]\nurls = 3"), Err(Error::Config(_))));
    }
}
