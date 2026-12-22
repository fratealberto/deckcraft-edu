//! # tools_pane — the Tools pane: environments, runners and renderers of `tools.toml` (F4, P4.2)
//!
//! ## What it does
//! Shows where the user's `tools.toml` is, lets the user pick an environment, a runner or a
//! diagram renderer (or a new one), edit its fields and **Save** it (`edu.setTool`, which keeps the rest of the file and
//! its comments), **Delete** it (`edu.removeTool`) or **Test** it (`edu.testTool`: the program
//! with `--version`, or for a renderer a small diagram; the result shows under the buttons).
//! The pane reads the file again when it changes on disk (an agent or an editor may change it).
//! - Under them, the presentation's own copy of its tools (`edu.deckTools`): **Embed Tools in
//!   Presentation**, and each entry you lack or that differs, with **Import…**, which first shows
//!   the command it would let Run start and asks to confirm (C5). [`frame`] says once per opened
//!   presentation when it carries such entries.
//!
//! ## Libraries used and why
//! `craft` widgets, as the other Edu panes.
//!
//! ## Rust concepts used here
//! - The draft holds the fields as text, the way the user types them; they become JSON only on
//!   Save, where the command checks them against the same types the file is read into.
//!
//! ## Upstream touch points
//! `SlideApp::run` (commands), `view.pane`.

use craft::i18n::Word;
use craft::ui::buttons::Button;
use craft::ui::choice::Checkbox;
use craft::ui::contract::{Bind, Entry, Props as _, Show as _, ShowContainer as _, Sizing};
use craft::ui::display::{Shade, Text};
use craft::ui::form::Field;
use craft::ui::layout_components::Row;
use craft::ui::text::TextField;
use deckcraft_ui_egui::{SlideApp, tl};
use egui::Ui;
use serde_json::{Map, Value, json};

use crate::launch::{join_args, split_args};

/// The pane's `view.pane` id.
pub(crate) const ID: &str = "edu.tools";

/// The form's values, kept between frames.
#[derive(Clone, Debug, Default)]
struct Draft {
    /// `edu.tools` as last read (`None`: read it again).
    tools: Option<Value>,
    section: String,
    /// The entry being edited (empty: a new one), and the one the fields were read from.
    entry: String,
    shown: Option<(String, String)>,
    name: String,
    label: String,
    platform: String,
    python: String,
    activate: String,
    cmd: String,
    args: String,
    extensions: String,
    cwd: String,
    timeout: String,
    stdin: bool,
    /// Pictures the program makes (matplotlib) go to the slide (F5g).
    figures: bool,
    /// An environment that runs Python when no runner lists `py`.
    python_default: bool,
    default_env: String,
    env_vars: String,
    /// A renderer's Kroki URLs (one per line) and diagram options (NAME=value per line).
    urls: String,
    options: String,
    /// The last test's report.
    report: String,
    /// `edu.deckTools` entries as last read (`None`: read again), and the one waiting for a confirmation.
    deck: Option<Vec<Value>>,
    confirming: Option<(String, String)>,
    /// Another `tools.toml` to embed in the presentation, and its entries once listed (UX8).
    from: String,
    from_entries: Option<Vec<Value>>,
    /// The presentation `deck` was read from, and its Edu settings then (an undo changes them).
    uid: Option<u64>,
    settings: Option<String>,
    /// When `tools.toml` was last changed, as read with `tools` (another program may change it).
    stamp: Option<std::time::SystemTime>,
}

fn text(v: &Value, key: &str) -> String {
    v.get(key).and_then(Value::as_str).unwrap_or_default().to_string()
}

fn list(v: &Value, key: &str) -> Vec<String> {
    v.get(key).and_then(Value::as_array).into_iter().flatten().filter_map(|x| x.as_str().map(str::to_string)).collect()
}

impl Draft {
    /// The fields of entry `self.entry` of `self.section` (blank for a new one).
    fn load_fields(&mut self) {
        let empty = Value::Null;
        let tools = self.tools.clone().unwrap_or_default();
        let e = tools.get(&self.section).and_then(|s| s.get(&self.entry)).unwrap_or(&empty);
        let vars = pairs(e, "env_vars");
        *self = Draft {
            tools: self.tools.take(),
            section: self.section.clone(),
            entry: self.entry.clone(),
            shown: Some((self.section.clone(), self.entry.clone())),
            name: self.entry.clone(),
            label: text(e, "label"),
            platform: Some(text(e, "platform")).filter(|p| !p.is_empty()).unwrap_or_else(|| "linux".into()),
            python: text(e, "python"),
            activate: join_args(&list(e, "activate")),
            cmd: text(e, "cmd"),
            args: join_args(&list(e, "args")),
            extensions: list(e, "extensions").join(" "),
            cwd: text(e, "cwd"),
            timeout: e.get("timeout_s").and_then(Value::as_u64).map(|t| t.to_string()).unwrap_or_default(),
            stdin: e.get("stdin").and_then(Value::as_bool).unwrap_or(false),
            figures: e.get("figures").and_then(Value::as_bool).unwrap_or(false),
            python_default: e.get("default").and_then(Value::as_bool).unwrap_or(false),
            default_env: text(e, "default_env"),
            env_vars: vars,
            urls: list(e, "urls").join("\n"),
            options: pairs(e, "options"),
            report: String::new(),
            deck: self.deck.take(),
            confirming: None,
            from: std::mem::take(&mut self.from),
            from_entries: self.from_entries.take(),
            uid: self.uid,
            settings: self.settings.clone(),
            stamp: self.stamp,
        };
    }

    /// The entry as `tools.toml` stores it.
    fn entry_json(&self) -> Result<Value, String> {
        let timeout = || -> Result<Option<u64>, String> {
            let t = self.timeout.trim();
            if t.is_empty() { Ok(None) } else { t.parse().map(Some).map_err(|_| tl!("The timeout must be a whole number of seconds").to_string()) }
        };
        if self.section == "renderers" {
            let mut e = json!({
                "label": self.label,
                "urls": self.urls.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>(),
                "args": split_args(&self.args),
                "options": parse_pairs(&self.options)?,
            });
            if !self.cmd.trim().is_empty() {
                e["cmd"] = json!(self.cmd.trim());
            }
            if let Some(t) = timeout()? {
                e["timeout_s"] = json!(t);
            }
            return Ok(e);
        }
        let mut e = json!({"label": self.label, "platform": self.platform, "env_vars": parse_pairs(&self.env_vars)?});
        if self.section == "envs" {
            e["python"] = json!(self.python.trim());
            e["activate"] = json!(split_args(&self.activate));
            if self.python_default {
                e["default"] = json!(true);
            }
        } else {
            e["cmd"] = json!(self.cmd.trim());
            e["args"] = json!(split_args(&self.args));
            e["extensions"] =
                json!(self.extensions.split([' ', ',']).map(|x| x.trim().trim_start_matches('.')).filter(|x| !x.is_empty()).collect::<Vec<_>>());
            e["stdin"] = json!(self.stdin);
            if self.figures {
                e["figures"] = json!(true);
            }
            if !self.cwd.trim().is_empty() {
                e["cwd"] = json!(self.cwd.trim());
            }
            if !self.default_env.is_empty() {
                e["default_env"] = json!(self.default_env);
            }
            if let Some(t) = timeout()? {
                e["timeout_s"] = json!(t);
            }
        }
        Ok(e)
    }
}

/// A table of strings (`env_vars`, `options`) as NAME=value lines.
fn pairs(v: &Value, key: &str) -> String {
    v.get(key)
        .and_then(Value::as_object)
        .map(|m| m.iter().map(|(k, v)| format!("{k}={}", v.as_str().unwrap_or_default())).collect::<Vec<_>>().join("\n"))
        .unwrap_or_default()
}

/// NAME=value lines back into a table; a line without `=` is refused.
fn parse_pairs(text: &str) -> Result<Map<String, Value>, String> {
    let mut out = Map::new();
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let (k, v) = line.split_once('=').ok_or_else(|| format!("{} {line}", tl!("Write each variable as NAME=value:")))?;
        out.insert(k.trim().to_string(), json!(v.trim()));
    }
    Ok(out)
}

fn field(ui: &mut Ui, label: &'static str, value: &mut String, mono: bool) {
    Field::new(Word::plain(label)).show(ui, |ui, _| {
        let f = TextField::new(Word::plain(label), Bind::bound(value)).sizing(Sizing::FillWidth);
        if mono {
            f.mono().show(ui)
        } else {
            f.show(ui)
        };
    });
}

/// A path field with a **Browse…** button.
fn path_field(ui: &mut Ui, label: &'static str, value: &mut String, pick: crate::browse::Pick) {
    Field::new(Word::plain(label)).show(ui, |ui, _| {
        Row::new().show(ui, |ui, _| {
            TextField::new(Word::plain(label), Bind::bound(&mut *value)).mono().sizing(Sizing::FillWidth).show(ui);
            crate::browse::button(ui, label, pick, None, value);
        });
    });
}

fn lines_field(ui: &mut Ui, label: &'static str, value: &mut String) {
    Field::new(Word::plain(label)).show(ui, |ui, _| {
        TextField::new(Word::plain(label), Bind::bound(value)).mono().lines(3).sizing(Sizing::FillWidth).show(ui);
    });
}

pub(crate) fn body(app: &mut SlideApp, ui: &mut Ui) {
    let key = egui::Id::unique(ID);
    let mut draft = ui.data_mut(|d| d.get_temp_mut_or_default::<Draft>(key).clone());
    let uid = app.session.active().map(|d| d.uid);
    let settings = app.session.active().and_then(|d| d.doc.tags.iter().find(|(k, _)| k == edu_core::settings::TAG).map(|(_, v)| v.clone()));
    if draft.uid != uid || draft.settings != settings {
        draft.uid = uid;
        draft.settings = settings;
        draft.deck = None;
        draft.confirming = None;
    }
    let stamp = edu_tools::config::user_path().and_then(|p| std::fs::metadata(p).ok()).and_then(|m| m.modified().ok());
    if draft.stamp != stamp {
        draft.stamp = stamp;
        draft.tools = None;
    }
    if draft.section.is_empty() {
        draft.section = "runners".into();
    }
    if draft.tools.is_none() {
        match app.run("edu.tools", json!({})) {
            Ok(v) => {
                draft.tools = Some(v);
                draft.deck = None;
            }
            Err(e) => {
                Text::new(e.to_string()).shade(Shade::Muted).show(ui);
                draft.tools = Some(json!({}));
            }
        }
        draft.shown = None;
    }
    let tools = draft.tools.clone().unwrap_or_default();
    let path = text(&tools, "path");
    Text::new(format!("{} {path}", tl!("Settings file:"))).shade(Shade::Muted).show(ui);
    crate::fields::section(ui, tl!("Your Tools"), "edu.tools.user", true, |ui| user_tools(app, ui, &mut draft, &tools));
    crate::fields::section(ui, tl!("This presentation's tools"), "edu.tools.deck", true, |ui| deck_section(app, ui, &mut draft));
    crate::fields::section(ui, tl!("Trusted presentations"), "edu.tools.trust", false, |ui| trust_section(app, ui));
    ui.data_mut(|d| d.insert_temp(key, draft));
}

/// The entries of the user's `tools.toml`: pick, edit, save, delete, test.
fn user_tools(app: &mut SlideApp, ui: &mut Ui, draft: &mut Draft, tools: &Value) {
    crate::pane::select(
        ui,
        tl!("Show"),
        &mut draft.section,
        &[
            Entry::new("runners".to_string(), tl!("Runners")),
            Entry::new("envs".to_string(), tl!("Environments")),
            Entry::new("renderers".to_string(), tl!("Diagram renderers")),
            Entry::new("docs.providers".to_string(), tl!("Documentation providers")),
        ],
    );
    let names: Vec<String> = tools.get(&draft.section).and_then(Value::as_object).map(|m| m.keys().cloned().collect()).unwrap_or_default();
    if !draft.entry.is_empty() && !names.contains(&draft.entry) {
        draft.entry.clear();
    }
    let mut entries = vec![Entry::new(String::new(), tl!("New…"))];
    entries.extend(names.iter().map(|n| Entry::new(n.clone(), n.clone())));
    crate::pane::select(ui, tl!("Entry"), &mut draft.entry, &entries);
    if draft.shown.as_ref() != Some(&(draft.section.clone(), draft.entry.clone())) {
        draft.load_fields();
    }
    field(ui, tl!("Name"), &mut draft.name, false);
    field(ui, tl!("Label"), &mut draft.label, false);
    let renderer = draft.section == "renderers";
    if !renderer {
        crate::pane::select(
            ui,
            tl!("Platform"),
            &mut draft.platform,
            &[Entry::new("linux".to_string(), "Linux / macOS"), Entry::new("windows".to_string(), "Windows")],
        );
    }
    if renderer {
        lines_field(ui, tl!("Kroki URLs (one per line)"), &mut draft.urls);
        field(ui, tl!("Program"), &mut draft.cmd, true);
        field(ui, tl!("Arguments"), &mut draft.args, true);
        field(ui, tl!("Timeout (seconds)"), &mut draft.timeout, false);
        lines_field(ui, tl!("Options (NAME=value)"), &mut draft.options);
        Text::new(Word::plain(tl!(
            "Give Kroki URLs, tried in order, or a program that reads the diagram on stdin and prints SVG ({language} in its arguments)."
        )))
        .shade(Shade::Muted)
        .show(ui);
    } else if draft.section == "envs" {
        path_field(ui, tl!("Interpreter"), &mut draft.python, crate::browse::Pick::File);
        field(ui, tl!("Command prefix (activation)"), &mut draft.activate, true);
        if let Some(on) = Checkbox::new(Bind::given(draft.python_default))
            .label(Word::plain(tl!("Default Python: run Python code here unless one of my runners runs it")))
            .show(ui)
            .events
            .committed()
        {
            draft.python_default = *on;
        }
    } else if draft.section == "docs.providers" {
        field(ui, tl!("Program"), &mut draft.cmd, true);
        field(ui, tl!("Arguments"), &mut draft.args, true);
        Text::new(Word::plain(tl!("Its text output is the help page; placeholders: {symbol} {python}"))).shade(Shade::Muted).show(ui);
        field(ui, tl!("Timeout (seconds)"), &mut draft.timeout, false);
        let mut envs = vec![Entry::new(String::new(), tl!("None"))];
        envs.extend(tools.get("envs").and_then(Value::as_object).into_iter().flat_map(|m| m.keys()).map(|n| Entry::new(n.clone(), n.clone())));
        crate::pane::select(ui, tl!("Default environment"), &mut draft.default_env, &envs);
    } else {
        field(ui, tl!("Program"), &mut draft.cmd, true);
        field(ui, tl!("Arguments"), &mut draft.args, true);
        Text::new(Word::plain(tl!("Placeholders: {file} {dir} {stem} {deck_dir} {module} {outdir} {python}"))).shade(Shade::Muted).show(ui);
        field(ui, tl!("File extensions"), &mut draft.extensions, false);
        path_field(ui, tl!("Working folder"), &mut draft.cwd, crate::browse::Pick::Folder);
        field(ui, tl!("Timeout (seconds)"), &mut draft.timeout, false);
        let mut envs = vec![Entry::new(String::new(), tl!("None"))];
        envs.extend(tools.get("envs").and_then(Value::as_object).into_iter().flat_map(|m| m.keys()).map(|n| Entry::new(n.clone(), n.clone())));
        crate::pane::select(ui, tl!("Default environment"), &mut draft.default_env, &envs);
        if let Some(on) =
            Checkbox::new(Bind::given(draft.stdin)).label(Word::plain(tl!("The console can type into the program"))).show(ui).events.committed()
        {
            draft.stdin = *on;
        }
        if let Some(on) = Checkbox::new(Bind::given(draft.figures))
            .label(Word::plain(tl!("Pictures it makes (matplotlib) go on the slide")))
            .show(ui)
            .events
            .committed()
        {
            draft.figures = *on;
        }
    }
    if !renderer {
        lines_field(ui, tl!("Environment variables (NAME=value per line)"), &mut draft.env_vars);
    }
    let existing = !draft.entry.is_empty();
    let (mut save, mut delete, mut test, mut reload) = (false, false, false, false);
    Row::new().show(ui, |ui, _| {
        save = Button::new(tl!("Save")).enabled(!draft.name.trim().is_empty()).show(ui).clicked();
        delete = Button::new(tl!("Delete")).enabled(existing).show(ui).clicked();
        test = Button::new(tl!("Test")).enabled(existing).show(ui).clicked();
        reload = Button::new(tl!("Reload")).show(ui).clicked();
    });
    if save {
        match draft.entry_json() {
            Ok(entry) => {
                let name = draft.name.trim().to_string();
                let params = json!({"section": draft.section, "name": name, "entry": entry, "rename_from": draft.entry});
                match app.run("edu.setTool", params) {
                    Ok(r) => {
                        app.set_status(format!("{} {}", tl!("Saved"), text(&r, "path")));
                        draft.tools = None;
                        draft.entry = name;
                    }
                    Err(e) => app.set_status(e),
                }
            }
            Err(e) => app.set_status(e),
        }
    }
    if delete {
        match app.run("edu.removeTool", json!({"section": draft.section, "name": draft.entry})) {
            Ok(_) => {
                draft.tools = None;
                draft.entry.clear();
            }
            Err(e) => app.set_status(e),
        }
    }
    if test {
        draft.report = match app.run("edu.testTool", json!({"section": draft.section, "name": draft.entry})) {
            Ok(r) => std::iter::once(format!("$ {}", text(&r, "command")))
                .chain(list(&r, "lines"))
                .chain(std::iter::once(text(&r, "status")))
                .collect::<Vec<_>>()
                .join("\n"),
            Err(e) => e.to_string(),
        };
    }
    if reload {
        draft.tools = None;
    }
    if !draft.report.is_empty() {
        let mut report = draft.report.clone();
        Field::new(Word::plain(tl!("Test result"))).show(ui, |ui, _| {
            TextField::new(Word::plain(tl!("Test result")), Bind::bound(&mut report))
                .mono()
                .lines(6)
                .read_only(true)
                .sizing(Sizing::FillWidth)
                .show(ui);
        });
    }
}

/// The presentation's copy of its tools: embed it, see what you lack, import after confirming.
fn deck_section(app: &mut SlideApp, ui: &mut Ui, draft: &mut Draft) {
    if app.session.active().is_none() {
        return;
    }
    if draft.deck.is_none() {
        draft.deck = Some(app.run("edu.deckTools", json!({})).map(|v| v["entries"].as_array().cloned().unwrap_or_default()).unwrap_or_default());
    }
    if Button::new(tl!("Embed Tools in Presentation")).show(ui).clicked() {
        match app.run("edu.embedTools", json!({})) {
            Ok(r) => {
                let names: Vec<String> = list(&r, "runners").into_iter().chain(list(&r, "envs")).collect();
                let unknown = list(&r, "unknown");
                let mut note = format!("{} {}", tl!("Embedded:"), if names.is_empty() { "-".to_string() } else { names.join(", ") });
                let kept = list(&r, "kept");
                if !kept.is_empty() {
                    note.push_str(&format!(" · {} {}", tl!("kept from the presentation:"), kept.join(", ")));
                }
                if !unknown.is_empty() {
                    note.push_str(&format!(" · {} {}", tl!("not in your tools.toml:"), unknown.join(", ")));
                }
                app.set_status(note);
            }
            Err(e) => app.set_status(e),
        }
        draft.deck = None;
    }
    from_file(app, ui, draft);
    // The deck's entries you lack can run without importing them, once you agree (D-059).
    let pending = app.session.active().map(|d| edu_console::deck_tools::pending(d.uid, &d.doc)).unwrap_or_default();
    if !pending.is_empty() {
        Text::new(tl!("Using the presentation's tools lets Run and its buttons start these programs on this computer:")).show(ui);
        for (name, command) in &pending {
            Text::new(format!("{name}: {command}")).shade(Shade::Muted).show(ui);
        }
        let (mut use_them, mut copy) = (false, false);
        Row::new().show(ui, |ui, _| {
            use_them = Button::new(tl!("Use the Deck's Tools"))
                .tooltip(tl!("For this presentation while the app runs; nothing is written"))
                .show(ui)
                .clicked();
            copy = Button::new(tl!("Also Copy to My Tools")).tooltip(tl!("Use them and add them to your tools.toml")).show(ui).clicked();
        });
        if use_them || copy {
            match app.run("edu.trustDeckTools", json!({"confirm": true, "copy": copy})) {
                Ok(_) => app.set_status(tl!("The presentation's tools are in use for this presentation.")),
                Err(e) => app.set_status(e),
            }
            draft.tools = None;
            draft.deck = None;
        }
    }
    let entries = draft.deck.clone().unwrap_or_default();
    if entries.is_empty() {
        Text::new(tl!("The presentation carries no tools. Embed them so it runs on another computer.")).shade(Shade::Muted).show(ui);
    }
    for e in &entries {
        let (section, name, state) = (text(e, "section"), text(e, "name"), text(e, "state"));
        let state_text = match state.as_str() {
            "missing" => tl!("you don't have it"),
            "different" => tl!("differs from yours"),
            _ => tl!("same as yours"),
        };
        let kind = if section == "envs" { tl!("Environment") } else { tl!("Runner") };
        Text::new(format!("{kind} {name}: {state_text}")).show(ui);
        if state == "same" {
            continue;
        }
        let here = Some((section.clone(), name.clone()));
        if draft.confirming == here {
            Text::new(format!("{} {}", tl!("Importing lets Run start this on your computer:"), text(e, "command"))).shade(Shade::Muted).show(ui);
            let (mut yes, mut no) = (false, false);
            Row::new().show(ui, |ui, _| {
                yes = Button::new(tl!("Confirm Import")).show(ui).clicked();
                no = Button::new(tl!("Cancel")).show(ui).clicked();
            });
            if yes {
                let params = json!({"entries": [{"section": section, "name": name}], "confirm": true, "replace": state == "different"});
                match app.run("edu.importTools", params) {
                    Ok(r) => app.set_status(format!("{} {}", tl!("Imported into"), text(&r, "path"))),
                    Err(e) => app.set_status(e),
                }
                draft.tools = None;
                draft.deck = None;
            }
            if yes || no {
                draft.confirming = None;
            }
        } else if Button::new(if state == "different" { tl!("Replace Mine…") } else { tl!("Import…") }).show(ui).clicked() {
            draft.confirming = here;
        }
    }
}

/// Embed another `tools.toml`'s entries in the presentation (not in yours), after listing what
/// they run (`edu.embedToolsFrom`, C5).
fn from_file(app: &mut SlideApp, ui: &mut Ui, draft: &mut Draft) {
    path_field(ui, tl!("Tools file"), &mut draft.from, crate::browse::Pick::File);
    if draft.from_entries.is_none() {
        let button = Button::new(tl!("Import Tools from File…"))
            .tooltip(tl!("Add another tools.toml's entries to this presentation; your tools.toml is not changed"))
            .enabled(!draft.from.trim().is_empty());
        if button.show(ui).clicked() {
            match app.run("edu.embedToolsFrom", json!({"path": draft.from.trim()})) {
                Ok(r) => draft.from_entries = r["entries"].as_array().cloned(),
                Err(e) => app.set_status(e),
            }
        }
        return;
    }
    Text::new(tl!("These entries go into the presentation, and Run and its buttons may start them on this computer:")).show(ui);
    for e in draft.from_entries.iter().flatten() {
        Text::new(format!("{}: {}", text(e, "name"), text(e, "command"))).shade(Shade::Muted).show(ui);
    }
    let (mut yes, mut no) = (false, false);
    Row::new().show(ui, |ui, _| {
        yes = Button::new(tl!("Embed These Tools")).show(ui).clicked();
        no = Button::new(tl!("Cancel")).show(ui).clicked();
    });
    if yes {
        match app.run("edu.embedToolsFrom", json!({"path": draft.from.trim(), "confirm": true})) {
            Ok(r) => app.set_status(format!(
                "{} {}",
                tl!("Embedded:"),
                r["entries"].as_array().into_iter().flatten().map(|e| text(e, "name")).collect::<Vec<_>>().join(", ")
            )),
            Err(e) => app.set_status(e),
        }
        draft.deck = None;
    }
    if yes || no {
        draft.from_entries = None;
    }
}

/// Whether enabled presentation tools are remembered, and forgetting them (D-070).
fn trust_section(app: &mut SlideApp, ui: &mut Ui) {
    let Ok(state) = app.run("edu.trustSettings", json!({})) else { return };
    let remember = state["remember"].as_bool().unwrap_or(true);
    if let Some(on) =
        Checkbox::new(Bind::given(remember)).label(Word::plain(tl!("Remember presentations whose tools I enable"))).show(ui).events.committed()
        && let Err(e) = app.run("edu.trustSettings", json!({"remember": *on}))
    {
        app.set_status(e);
    }
    Text::new(tl!("Off: every presentation asks again at each opening.")).shade(Shade::Muted).show(ui);
    let n = state["remembered"].as_u64().unwrap_or(0);
    Text::new(format!("{} {n}", tl!("Presentations remembered:"))).show(ui);
    if Button::new(tl!("Forget Trusted Presentations")).enabled(n > 0).show(ui).clicked() {
        match app.run("edu.trustSettings", json!({"forget": true})) {
            Ok(_) => app.set_status(tl!("Every presentation will ask again before using its tools.")),
            Err(e) => app.set_status(e),
        }
    }
}

/// Once per opened presentation: say so when it carries tools the user lacks.
pub(crate) fn frame(app: &mut SlideApp) {
    static SEEN: std::sync::Mutex<Vec<u64>> = std::sync::Mutex::new(Vec::new());
    let Some(uid) = app.session.active().map(|d| d.uid) else { return };
    {
        let mut seen = SEEN.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if seen.contains(&uid) {
            return;
        }
        seen.push(uid);
    }
    // Tools still to enable have their own bar over the slide (`trust_bar`).
    let pending = app.session.active().is_some_and(|d| !edu_console::deck_tools::pending(d.uid, &d.doc).is_empty());
    let Ok(r) = app.run("edu.deckTools", json!({})) else { return };
    if pending {
        return;
    }
    let missing: Vec<String> = r["entries"].as_array().into_iter().flatten().filter(|e| e["state"] != "same").map(|e| text(e, "name")).collect();
    if !missing.is_empty() {
        app.set_status(format!(
            "{} {} ({})",
            tl!("This presentation carries tools you don't have or that differ:"),
            missing.join(", "),
            tl!("Edu ▸ Panes ▸ Tools Pane")
        ));
    }
}
