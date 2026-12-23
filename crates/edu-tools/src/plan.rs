//! # plan — a runner's command, ready to start (F4, F4b, D-026)
//!
//! ## What it does
//! [`plan`] turns a runner, its environment and the run's paths into the program, arguments,
//! variables and working directory to start, on this host:
//! - placeholders `{file} {dir} {stem} {deck_dir} {module} {outdir} {python}` are replaced and a
//!   leading `~` is expanded; a placeholder without a value is an error, never left in;
//! - a Windows tool started from WSL gets its path placeholders as Windows paths, its variables
//!   listed in `WSLENV`, and `PYTHONUTF8=1` when it is Python (D-026);
//! - a Linux tool started from Windows goes through `wsl.exe -e`;
//! - an environment's `activate` array is put in front of the command (`["mamba", "run", "-n", "x"]`);
//! - otherwise an environment started on this computer gets its folders first on `PATH` (its
//!   `Library\bin` and `Scripts` on Windows), as an activated environment would.
//!
//! Nothing is started here: [`crate::run`] does that.
//!
//! ## Libraries used and why
//! None.
//!
//! ## Rust concepts used here
//! - `impl Fn(&str) -> Option<String>` takes any closure, so tests can give their own `HOME`.

use std::collections::BTreeMap;

use crate::Error;
use crate::config::{Env, Runner};
use crate::platform::{self, Host, Platform};

/// The run's values for the placeholders; `None` ones may not be used by the runner.
#[derive(Clone, Debug, Default)]
pub struct Vars {
    /// The source file to run (a temporary copy for code typed on a slide).
    pub file: Option<String>,
    pub deck_dir: Option<String>,
    pub module: Option<String>,
    pub outdir: Option<String>,
    /// Overrides the working directory (default: the runner's `cwd`, else the file's folder).
    pub cwd: Option<String>,
    /// The run's figures folder (this host's path), used when the runner has `figures` (F5g).
    pub figures: Option<String>,
}

/// The matplotlib backend module (`module://edu_figures`) put in the figures folder.
pub const FIGURES_MODULE: &str = "edu_figures";

/// What to start.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    /// The program as this host starts it.
    pub program: String,
    pub args: Vec<String>,
    /// Variables added to the app's environment.
    pub env: Vec<(String, String)>,
    pub cwd: Option<String>,
    pub timeout_s: Option<u64>,
    pub stdin: bool,
    /// The program is a Windows process (lines end with CRLF; Stop needs `taskkill`).
    pub windows: bool,
}

impl Plan {
    /// The command as one line, for the console and diagnostics.
    pub fn display(&self) -> String {
        std::iter::once(&self.program)
            .chain(&self.args)
            .map(|a| if a.contains(' ') { format!("\"{a}\"") } else { a.clone() })
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// The plan for `runner` with `env` on `host`; `home` gives `HOME` (for `~`).
pub fn plan(runner: &Runner, env: Option<&Env>, vars: &Vars, host: &Host, home: impl Fn() -> Option<String>) -> Result<Plan, Error> {
    // A runner that only starts the environment's interpreter runs where the environment is, so
    // one Python runner serves Windows and WSL environments alike (D-095).
    let generic = runner.cmd.as_deref().map(str::trim) == Some("{python}");
    let tool = match env {
        Some(e) if generic => e.platform,
        _ => runner.platform,
    };
    if !host.runs(tool) {
        return Err(Error::Plan(match host {
            Host::Web => "programs can't run in the web version".into(),
            _ => format!("a {} tool can't start on this system", if tool == Platform::Windows { "Windows" } else { "Linux" }),
        }));
    }
    if let Some(env) = env
        && env.platform != tool
    {
        return Err(Error::Plan(format!("the environment `{}` is for another platform than the runner", env.label)));
    }
    let tilde = |s: &str| match (s.strip_prefix("~/"), s == "~") {
        (Some(rest), _) => home().map(|h| format!("{h}/{rest}")).unwrap_or_else(|| s.to_string()),
        (None, true) => home().unwrap_or_else(|| s.to_string()),
        _ => s.to_string(),
    };
    // Paths as the tool sees them.
    let cross = matches!(host, Host::Wsl { .. }) && tool == Platform::Windows;
    let from_windows = *host == Host::Windows && tool == Platform::Linux;
    let distro = if let Host::Wsl { distro } = host { distro.clone() } else { String::new() };
    let for_tool = |p: &str| -> String {
        let p = tilde(p);
        if cross {
            platform::to_windows(&p, &distro)
        } else if from_windows {
            platform::to_wsl(&p).unwrap_or(p)
        } else {
            p
        }
    };
    let file = vars.file.as_deref().map(tilde);
    let (dir, stem) = match &file {
        Some(f) => {
            let path = std::path::Path::new(f);
            (path.parent().map(|d| d.to_string_lossy().into_owned()), path.file_stem().map(|s| s.to_string_lossy().into_owned()))
        }
        None => (None, None),
    };
    let python = env.map(|e| tilde(&e.python)).filter(|p| !p.is_empty());
    let mut values: BTreeMap<&str, Option<String>> = BTreeMap::new();
    values.insert("file", file.as_deref().map(&for_tool));
    values.insert("dir", dir.as_deref().map(&for_tool));
    values.insert("stem", stem);
    values.insert("deck_dir", vars.deck_dir.as_deref().map(&for_tool));
    values.insert("outdir", vars.outdir.as_deref().map(&for_tool));
    values.insert("module", vars.module.clone());
    // The interpreter is started by this host, so it keeps the host's form.
    values.insert("python", python.clone());
    let expand = |text: &str| expand(text, &values);
    let cmd = runner.cmd.as_deref().filter(|c| !c.is_empty()).ok_or_else(|| Error::Plan("the runner has no `cmd`".into()))?;
    let mut program = tilde(&expand(cmd)?);
    let mut args = runner.args.iter().map(|a| expand(a).map(|a| tilde(&a))).collect::<Result<Vec<_>, _>>()?;
    if let Some(prefix) = env.map(|e| &e.activate).filter(|a| !a.is_empty()) {
        let mut all: Vec<String> = prefix.iter().map(|a| expand(a)).collect::<Result<_, _>>()?;
        all.push(program);
        all.append(&mut args);
        program = all.remove(0);
        args = all;
    }
    if cross && platform::is_windows_path(&program) {
        // Started through interop: the Linux view of the program.
        program = platform::to_wsl(&program).unwrap_or(program);
    }
    let mut vars_env: BTreeMap<String, String> = BTreeMap::new();
    for (k, v) in env.map(|e| &e.env_vars).into_iter().flatten().chain(&runner.env_vars) {
        vars_env.insert(k.clone(), v.clone());
    }
    let is_python =
        python.as_deref().is_some_and(|p| program == *p || args.first().is_some_and(|a| a == p)) || program.to_ascii_lowercase().contains("python");
    if tool == Platform::Windows && is_python {
        vars_env.entry("PYTHONUTF8".into()).or_insert_with(|| "1".into());
    }
    if let Some(folder) = vars.figures.as_deref().filter(|_| runner.figures) {
        let folder = for_tool(folder);
        vars_env.insert("EDU_FIGURES".into(), folder.clone());
        if is_python {
            // The backend module sits in the folder; an existing PYTHONPATH is kept after it.
            vars_env.insert("MPLBACKEND".into(), format!("module://{FIGURES_MODULE}"));
            let sep = if tool == Platform::Windows { ";" } else { ":" };
            let path = match vars_env.get("PYTHONPATH").filter(|p| !p.is_empty()) {
                Some(old) => format!("{folder}{sep}{old}"),
                None => folder,
            };
            vars_env.insert("PYTHONPATH".into(), path);
        }
    }
    if !cross
        && !from_windows
        && let Some(dirs) = env.filter(|e| e.activate.is_empty()).and(python.as_deref()).and_then(|p| activated(p, tool))
    {
        // As an activated environment: its folders first on PATH, so the DLLs of its packages
        // and the programs it starts (`python`, `pip`) are its own.
        let sep = if tool == Platform::Windows { ";" } else { ":" };
        let old = vars_env.get("PATH").cloned().or_else(|| std::env::var("PATH").ok()).filter(|p| !p.is_empty());
        let path = dirs.into_iter().chain(old).collect::<Vec<_>>().join(sep);
        vars_env.insert("PATH".into(), path);
    }
    let mut env_out: Vec<(String, String)> = vars_env.into_iter().collect();
    if (cross || from_windows) && !env_out.is_empty() {
        // A variable reaches a Windows process only when WSLENV lists it.
        let mut wslenv: Vec<String> =
            std::env::var("WSLENV").ok().filter(|v| !v.is_empty()).map(|v| v.split(':').map(str::to_string).collect()).unwrap_or_default();
        for (k, _) in &env_out {
            if !wslenv.iter().any(|w| w.split('/').next() == Some(k.as_str())) {
                wslenv.push(k.clone());
            }
        }
        env_out.push(("WSLENV".into(), wslenv.join(":")));
    }
    let cwd = match (&vars.cwd, &runner.cwd) {
        (Some(c), _) => Some(tilde(c)),
        (None, Some(c)) => Some(tilde(&expand(c)?)),
        // The process starts in the file's folder, seen from this host.
        (None, None) => dir.clone(),
    };
    if from_windows {
        args.splice(0..0, ["-e".to_string(), program]);
        program = "wsl.exe".into();
    }
    Ok(Plan { program, args, env: env_out, cwd, timeout_s: runner.timeout_s, stdin: runner.stdin, windows: tool == Platform::Windows })
}

/// The folders an activated environment puts first on `PATH`, from its interpreter's path: a
/// Windows environment's folder, its conda `Library` folders and `Scripts`; a Linux one's `bin`.
/// `None` for a bare program name (found on `PATH` already).
fn activated(python: &str, tool: Platform) -> Option<Vec<String>> {
    let windows = tool == Platform::Windows;
    let cut = python.rfind(if windows { ['\\', '/'].as_slice() } else { ['/'].as_slice() })?;
    let dir = &python[..cut];
    if dir.is_empty() {
        return None;
    }
    if !windows {
        return Some(vec![dir.to_string()]);
    }
    let sub = |s: &str| format!("{dir}\\{s}");
    Some(vec![dir.to_string(), sub("Library\\mingw-w64\\bin"), sub("Library\\usr\\bin"), sub("Library\\bin"), sub("Scripts"), sub("bin")])
}

/// `text` with every `{name}` replaced; `{{` and `}}` are literal braces.
fn expand(text: &str, values: &BTreeMap<&str, Option<String>>) -> Result<String, Error> {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find(['{', '}']) {
        out.push_str(&rest[..open]);
        let after = &rest[open..];
        if after.starts_with("{{") || after.starts_with("}}") {
            out.push_str(&after[..1]);
            rest = &after[2..];
            continue;
        }
        if after.starts_with('}') {
            return Err(Error::Plan(format!("unmatched `}}` in `{text}`")));
        }
        let Some(close) = after.find('}') else { return Err(Error::Plan(format!("unclosed `{{` in `{text}`"))) };
        let name = &after[1..close];
        match values.get(name) {
            Some(Some(v)) => out.push_str(v),
            Some(None) => return Err(Error::Plan(format!("`{{{name}}}` has no value for this run"))),
            None => return Err(Error::Plan(format!("unknown placeholder `{{{name}}}`"))),
        }
        rest = &after[close + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn runner(toml: &str) -> Runner {
        toml::from_str(toml).unwrap()
    }

    fn home() -> Option<String> {
        Some("/home/me".into())
    }

    #[test]
    fn a_linux_runner_expands_its_placeholders_and_starts_in_the_files_folder() {
        let r = runner("cmd = \"{python}\"\nargs = [\"-u\", \"{file}\", \"{{x}}\"]\ntimeout_s = 5");
        let env: Env = toml::from_str("python = \"~/envs/a/bin/python\"").unwrap();
        let vars = Vars { file: Some("/l/src/a.py".into()), ..Vars::default() };
        let p = plan(&r, Some(&env), &vars, &Host::Linux, home).unwrap();
        assert_eq!(p.program, "/home/me/envs/a/bin/python");
        assert_eq!(p.args, ["-u", "/l/src/a.py", "{x}"]);
        assert_eq!(p.cwd.as_deref(), Some("/l/src"));
        assert!(!p.windows);
        let names: Vec<&str> = p.env.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(names, ["PATH"], "only the activated PATH is added");
        assert!(p.env[0].1.starts_with("/home/me/envs/a/bin"), "{}", p.env[0].1);
    }

    #[test]
    fn an_environment_on_this_computer_runs_as_if_activated_but_a_bare_name_does_not() {
        let r = runner("platform = \"windows\"\ncmd = \"{python}\"\nargs = [\"{file}\"]\nenv_vars = { PATH = \"C:\\\\old\" }");
        let env: Env = toml::from_str("platform = \"windows\"\npython = 'C:\\m\\envs\\dev\\python.exe'").unwrap();
        let vars = Vars { file: Some("C:\\l\\a.py".into()), ..Vars::default() };
        let p = plan(&r, Some(&env), &vars, &Host::Windows, home).unwrap();
        let path = p.env.iter().find(|(k, _)| k == "PATH").map(|(_, v)| v.clone()).unwrap_or_default();
        let parts: Vec<&str> = path.split(';').collect();
        assert_eq!(parts.first(), Some(&"C:\\m\\envs\\dev"), "{path}");
        assert!(parts.contains(&"C:\\m\\envs\\dev\\Library\\bin") && parts.contains(&"C:\\m\\envs\\dev\\Scripts"), "{path}");
        assert_eq!(parts.last(), Some(&"C:\\old"), "the PATH there was stays after them");
        let bare: Env = toml::from_str("platform = \"windows\"\npython = \"python\"").unwrap();
        let p = plan(&r, Some(&bare), &vars, &Host::Windows, home).unwrap();
        assert!(p.env.iter().any(|(k, v)| k == "PATH" && v == "C:\\old"), "a bare name changes nothing");
    }

    #[test]
    fn a_figures_runner_gets_its_folder_and_the_matplotlib_backend_as_the_tool_sees_them() {
        let r = runner("platform = \"windows\"\ncmd = \"{python}\"\nargs = [\"{file}\"]\nfigures = true\nenv_vars = { PYTHONPATH = \"C:\\\\lib\" }");
        let env: Env = toml::from_str("platform = \"windows\"\npython = \"C:\\\\py\\\\python.exe\"").unwrap();
        let vars = Vars { file: Some("/mnt/c/t/a.py".into()), figures: Some("/mnt/c/t/figs".into()), ..Vars::default() };
        let p = plan(&r, Some(&env), &vars, &Host::Wsl { distro: "U".into() }, home).unwrap();
        let get = |k: &str| p.env.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone()).unwrap_or_default();
        assert!(get("EDU_FIGURES").starts_with("C:\\"), "{}", get("EDU_FIGURES"));
        assert_eq!(get("MPLBACKEND"), "module://edu_figures");
        assert!(get("PYTHONPATH").starts_with(&get("EDU_FIGURES")) && get("PYTHONPATH").ends_with(";C:\\lib"), "{}", get("PYTHONPATH"));
        assert!(get("WSLENV").split(':').any(|k| k == "EDU_FIGURES"));
        // Without `figures` the folder is not given.
        let plain = runner("cmd = \"python3\"\nargs = [\"{file}\"]");
        let p = plan(&plain, None, &vars, &Host::Linux, home).unwrap();
        assert!(p.env.iter().all(|(k, _)| k != "EDU_FIGURES" && k != "MPLBACKEND"));
    }

    #[test]
    fn a_windows_tool_from_wsl_gets_windows_paths_and_its_variables_through_wslenv() {
        let r = runner("platform = \"windows\"\ncmd = \"{python}\"\nargs = [\"-u\", \"{file}\"]\nenv_vars = { A = \"1\" }");
        let env: Env = toml::from_str("platform = \"windows\"\npython = \"C:\\\\py\\\\python.exe\"").unwrap();
        let vars = Vars { file: Some("/home/me/l/a.py".into()), ..Vars::default() };
        let p = plan(&r, Some(&env), &vars, &Host::Wsl { distro: "Ub".into() }, home).unwrap();
        assert_eq!(p.program, "/mnt/c/py/python.exe", "interop starts the Linux view of the program");
        assert_eq!(p.args[1], "\\\\wsl.localhost\\Ub\\home\\me\\l\\a.py");
        let wslenv = p.env.iter().find(|(k, _)| k == "WSLENV").map(|(_, v)| v.clone()).unwrap();
        assert!(wslenv.split(':').any(|k| k == "A") && wslenv.split(':').any(|k| k == "PYTHONUTF8"), "{wslenv}");
        assert!(p.windows);
    }

    #[test]
    fn missing_values_unknown_placeholders_and_wrong_platforms_are_errors() {
        let r = runner("cmd = \"node\"\nargs = [\"{file}\"]");
        assert!(plan(&r, None, &Vars::default(), &Host::Linux, home).is_err());
        let r = runner("cmd = \"node\"\nargs = [\"{nope}\"]");
        assert!(plan(&r, None, &Vars { file: Some("/a.js".into()), ..Vars::default() }, &Host::Linux, home).is_err());
        let r = runner("platform = \"windows\"\ncmd = \"x.exe\"");
        assert!(plan(&r, None, &Vars::default(), &Host::Linux, home).is_err());
        assert!(plan(&runner("cmd = \"x\""), None, &Vars::default(), &Host::Web, home).is_err());
    }

    #[test]
    fn an_interpreter_runner_runs_where_its_environment_is() {
        let r = runner("cmd = \"{python}\"\nargs = [\"-u\", \"{file}\"]");
        let win: Env = toml::from_str("platform = \"windows\"\npython = 'C:\\m\\python.exe'").unwrap();
        let wsl: Env = toml::from_str("platform = \"linux\"\npython = \"/m/bin/python\"").unwrap();
        let vars = Vars { file: Some("/home/me/a.py".into()), ..Vars::default() };
        let p = plan(&r, Some(&win), &vars, &Host::Wsl { distro: "U".into() }, home).unwrap();
        assert!(p.windows && p.args.iter().any(|a| a.starts_with("\\\\wsl")), "{p:?}");
        let vars = Vars { file: Some("C:\\l\\a.py".into()), ..Vars::default() };
        let p = plan(&r, Some(&wsl), &vars, &Host::Windows, home).unwrap();
        assert_eq!(p.program, "wsl.exe", "from Windows a WSL environment starts through wsl.exe");
        assert!(p.args.iter().any(|a| a == "/m/bin/python"), "{p:?}");
    }

    #[test]
    fn an_activation_prefix_goes_before_the_command() {
        let r = runner("cmd = \"{python}\"\nargs = [\"{file}\"]");
        let env: Env = toml::from_str("python = \"python\"\nactivate = [\"mamba\", \"run\", \"-n\", \"x\"]").unwrap();
        let p = plan(&r, Some(&env), &Vars { file: Some("/a.py".into()), ..Vars::default() }, &Host::Linux, home).unwrap();
        assert_eq!((p.program.as_str(), p.args.as_slice()), ("mamba", &["run", "-n", "x", "python", "/a.py"].map(String::from)[..]));
    }
}
