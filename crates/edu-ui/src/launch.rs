//! # launch — launch buttons in the window and in the show (F5b, D-054)
//!
//! ## What it does
//! - The **Launch Button** pane ([`body`]): the program file (relative to the deck's folder), its
//!   arguments, label, runner and environment of the selected button, or of a new one; **Launch**
//!   and **Stop** run `edu.launch` / `edu.stopLaunch`.
//! - In the slide show ([`show_overlay`]), a click on a button starts its program, a click while
//!   it runs stops it; a running button shows a stop mark. Each button is also a keyboard stop:
//!   Tab reaches it (a focus ring shows), Enter starts or stops it, and assistive technology reads
//!   it as a button named by its label. A failure (no runner, missing file) is
//!   written under the button for a few seconds, so the presenter sees why nothing happened.
//! - [`frame`] remembers each open deck's folder (the show has no path) and stops the programs
//!   launched from a deck when its show ends.
//!
//! ## Libraries used and why
//! `craft` widgets as the other Edu panes; `egui` painting for the running mark.
//!
//! ## Rust concepts used here
//! - `static DECKS: Mutex<BTreeMap<…>>`: state shared by the editor pass (which knows the path)
//!   and the show pass (which only gets the document), both on the UI thread.
//!
//! ## Upstream touch points
//! `ShowFrame` (seam S5), `SlideApp::show` (whether a show runs), `view.pane`.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

use craft::behavior::CanvasView;
use craft::behavior::kurbo::Point;
use craft::i18n::Word;
use craft::ui::buttons::Button;
use craft::ui::canvas::CanvasSpace;
use craft::ui::choice::Checkbox;
use craft::ui::contract::{Bind, Entry, Props as _, Show as _, ShowContainer as _, Sizing};
use craft::ui::display::{Shade, Text};
use craft::ui::form::{Field, FieldGroup};
use craft::ui::layout_components::Row;
use craft::ui::menu::MenuItem;
use craft::ui::runtime::commands::CommandRef;
use craft::ui::text::TextField;
use deckcraft_engine::model::Shape;
use deckcraft_ui_egui::extensions::ShowFrame;
use deckcraft_ui_egui::{SlideApp, tl};
use edu_console::launch::{self, LaunchData};
use edu_core::element;
use egui::{Color32, Rect, Ui};
use serde_json::{Value, json};

/// The pane's `view.pane` id.
pub(crate) const ID: &str = "edu.launch";
/// How long a failed launch's message stays under its button in the show, in seconds.
const NOTICE_S: f64 = 6.0;
/// How often a running button is redrawn (to notice that its program ended).
const REPAINT: std::time::Duration = std::time::Duration::from_millis(250);

/// Each open document's folder (uid → folder), and whether a show ran last frame (its uid).
static DECKS: Mutex<BTreeMap<u64, Option<PathBuf>>> = Mutex::new(BTreeMap::new());
static SHOWING: Mutex<Option<u64>> = Mutex::new(None);

fn data_of(shape: &Shape) -> Option<LaunchData> {
    let e = element::read(shape).ok()??;
    (e.kind == launch::KIND).then(|| serde_json::from_value(e.data).ok()).flatten()
}

/// The selected launch button, alone.
pub(crate) fn selected(app: &SlideApp) -> Option<(u32, LaunchData)> {
    let d = app.session.active()?;
    let [shape] = d.selected_shapes()[..] else { return None };
    data_of(shape).map(|data| (shape.id.0, data))
}

/// Whether the selected button's program runs.
pub(crate) fn selected_running(app: &SlideApp) -> Option<bool> {
    let uid = app.session.active()?.uid;
    selected(app).map(|(id, _)| launch::running(uid, id))
}

pub(crate) fn launch_selected(app: &mut SlideApp) {
    if let Some((id, _)) = selected(app)
        && let Err(e) = app.run("edu.launch", json!({"id": id}))
    {
        app.set_status(e);
    }
}

pub(crate) fn stop_selected(app: &mut SlideApp) {
    if let Some((id, _)) = selected(app)
        && let Err(e) = app.run("edu.stopLaunch", json!({"id": id}))
    {
        app.set_status(e);
    }
}

pub(crate) fn menu(app: &mut SlideApp, ui: &mut Ui) {
    let Some(running) = selected_running(app) else { return };
    if !running && MenuItem::new(Word::plain(tl!("Launch Program"))).show(ui).response.clicked() {
        launch_selected(app);
        ui.close();
    }
    if running && MenuItem::new(Word::plain(tl!("Stop Program"))).show(ui).response.clicked() {
        stop_selected(app);
        ui.close();
    }
    MenuItem::command(CommandRef::with_params("view.pane", json!({"pane": ID}))).label(tl!("Launch Button…")).show(ui);
}

/// Remember the deck's folder; stop a deck's launched programs when its show ends.
pub(crate) fn frame(app: &mut SlideApp) {
    let Some(d) = app.session.active() else { return };
    let uid = d.uid;
    DECKS.lock().unwrap_or_else(PoisonError::into_inner).insert(uid, edu_code::file::deck_dir(d.path.as_deref()));
    let mut showing = SHOWING.lock().unwrap_or_else(PoisonError::into_inner);
    match (*showing, app.show.is_some()) {
        (None, true) => *showing = Some(uid),
        (Some(was), false) => {
            launch::stop_document(was);
            edu_console::repl::stop();
            crate::repl::reset();
            *showing = None;
        }
        _ => {}
    }
}

pub(crate) fn deck_dir(uid: u64) -> Option<PathBuf> {
    DECKS.lock().unwrap_or_else(PoisonError::into_inner).get(&uid).cloned().flatten()
}

fn rgb([r, g, b]: [u8; 3]) -> Color32 {
    Color32::from_rgb(r, g, b)
}

/// The running mark: a stop square over the play triangle and a border.
fn paint_running(ui: &Ui, rect: Rect) {
    let painter = ui.painter_at(rect.expand(3.0));
    let h = rect.height();
    let side = h * 0.36;
    let mark = Rect::from_center_size(egui::pos2(rect.min.x + h * 0.25 + side / 2.0, rect.center().y), egui::vec2(side, side));
    painter.rect_filled(mark.expand(side * 0.3), 0.0, rgb(launch::FACE));
    painter.rect_filled(mark, 1.0, rgb(launch::LABEL));
    painter.rect_stroke(rect, h * 0.2, egui::Stroke::new(3.0, rgb(edu_console::kind::BACKGROUND)), egui::StrokeKind::Outside);
    ui.ctx().request_repaint_after(REPAINT);
}

/// The screen rect of `shape` (an unrotated button's box).
fn screen_rect(view: &CanvasView, x: deckcraft_engine::model::Xfrm) -> Rect {
    let a = x.affine();
    let corners = [(0.0, 0.0), (x.w, 0.0), (0.0, x.h), (x.w, x.h)].map(|(px, py)| view.to_screen(a * Point::new(px, py)));
    Rect::from_points(&corners)
}

/// The running mark on buttons in the editor.
pub(crate) fn canvas(app: &SlideApp, ui: &Ui, space: &CanvasSpace) {
    let Some(d) = app.session.active() else { return };
    let Some(slide) = d.current_slide() else { return };
    for shape in slide.shapes.iter().filter(|s| launch::running(d.uid, s.id.0) && data_of(s).is_some()) {
        paint_running(ui, screen_rect(&space.view, deckcraft_engine::cmd::xfrm_of(&d.doc, &d.selection, shape)));
    }
}

/// Clicks on launch buttons in the show, and their running mark.
pub(crate) fn show_overlay(ui: &mut Ui, view: &CanvasView, f: &ShowFrame<'_>) {
    let Some(slide) = f.doc.slides.get(f.state.slide) else { return };
    let click = ui.input(|i| if i.pointer.primary_clicked() { i.pointer.interact_pos() } else { None });
    let now = ui.input(|i| i.time);
    let notice_key = egui::Id::unique("edu.launch.notice");
    let buttons: Vec<(&Shape, LaunchData)> = slide.shapes.iter().filter_map(|s| data_of(s).map(|d| (s, d))).collect();
    if buttons.is_empty() {
        return;
    }
    // A button whose launch waited for the user to accept the deck's tools, now accepted.
    let retry = crate::repl::take_launch_retry(f.doc_uid);
    // A button an animation has not shown yet (or has hidden) can't be pressed: the same timeline
    // the show draws with says whether it is visible at this step.
    let timeline = deckcraft_anim::ShowState::timeline(f.doc, f.state.slide);
    let (plays, stamps) = (f.state.trigger_plays(), f.state.trigger_stamps());
    for (shape, data) in buttons {
        let a = timeline.state_ordered(shape.id, None, f.state.step, 0.0, &plays, &stamps);
        let Some(x) = shape.xfrm.filter(|_| a.visible && a.opacity > 0.0) else { continue };
        let rect = screen_rect(view, x);
        let id = shape.id.0;
        // A focusable, named stop over the picture, so Tab reaches the button and a screen
        // reader finds it; clicks stay with the pointer check below (the show already routes them).
        let response = ui.interact(rect, egui::Id::unique("edu.launch.show").with((f.doc_uid, id)), egui::Sense::focusable_noninteractive());
        let running = launch::running(f.doc_uid, id);
        let name = if data.label.is_empty() { data.file.clone() } else { data.label.clone() };
        // The state goes in the name too: the access tree does not carry a button's `selected`.
        let name = if running { format!("{name}, {}", tl!("running")) } else { name };
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, running, &name));
        // Enter on the focused button (taken, so nothing else reads it). The runtime does not offer it
        // as a window intent while this plain egui stop holds the focus.
        let pressed = response.has_focus() && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
        if response.has_focus() {
            // Two rings, dark then the theme's selection colour, so one contrasts with any slide.
            let radius = rect.height() * 0.2;
            let painter = ui.painter();
            painter.rect_stroke(rect.expand(2.0), radius, egui::Stroke::new(3.0, rgb(edu_console::kind::BACKGROUND)), egui::StrokeKind::Outside);
            painter.rect_stroke(rect.expand(5.0), radius, egui::Stroke::new(3.0, ui.visuals().selection.bg_fill), egui::StrokeKind::Outside);
        }
        if pressed || retry == Some(id) || click.is_some_and(|p| rect.contains(p)) {
            if launch::running(f.doc_uid, id) {
                launch::stop(f.doc_uid, id);
            } else if let Some(deck) = launch::presentation(deck_dir(f.doc_uid).as_deref(), &data) {
                // A button to another presentation: the show goes on there.
                crate::show_lessons::request_file(deck);
            } else {
                let started = edu_console::deck_tools::tools_for(f.doc_uid, f.doc)
                    .and_then(|tools| Ok((tools, launch::block_of(f.doc, &data)?)))
                    .and_then(|(tools, code)| launch::start(&tools, f.doc_uid, id, deck_dir(f.doc_uid).as_deref(), &data, code.as_ref()));
                match started {
                    Ok((run, _)) => crate::repl::follow_launch(run, data.caption(), data.console),
                    Err(e) => {
                        // The deck carries the tools it needs: ask before using them (C5).
                        let pending = edu_console::deck_tools::pending(f.doc_uid, f.doc);
                        if pending.is_empty() {
                            ui.data_mut(|d| d.insert_temp(notice_key, (id, e, now)));
                        } else {
                            crate::repl::ask_trust(pending, crate::repl::Retry::Launch(f.doc_uid, id));
                        }
                    }
                }
            }
        }
        if launch::running(f.doc_uid, id) {
            paint_running(ui, rect);
        }
        if let Some((nid, text, at)) = ui.data(|d| d.get_temp::<(u32, String, f64)>(notice_key))
            && nid == id
            && now - at < NOTICE_S
        {
            let font = egui::FontId::proportional((rect.height() * 0.3).clamp(10.0, 22.0));
            let painter = ui.painter();
            let galley = painter.layout(text, font, rgb(launch::LABEL), (rect.width() * 2.0).max(300.0));
            let at = egui::pos2(rect.min.x, rect.max.y + 6.0);
            painter.rect_filled(Rect::from_min_size(at, galley.size()).expand(6.0), 4.0, rgb(edu_console::kind::BACKGROUND));
            painter.galley(at, galley, rgb(launch::LABEL));
            ui.ctx().request_repaint_after(REPAINT);
        }
    }
}

/// `text` split into arguments at spaces; `"…"` keeps spaces inside one, and inside it `\"` is a
/// quote character (other backslashes stay, so Windows paths need no doubling).
pub(crate) fn split_args(text: &str) -> Vec<String> {
    let (mut out, mut cur, mut quoted, mut any) = (Vec::new(), String::new(), false, false);
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' if quoted && chars.peek() == Some(&'"') => {
                cur.push('"');
                chars.next();
            }
            '"' => {
                quoted = !quoted;
                any = true;
            }
            c if c.is_whitespace() && !quoted => {
                if any {
                    out.push(std::mem::take(&mut cur));
                    any = false;
                }
            }
            c => {
                cur.push(c);
                any = true;
            }
        }
    }
    if any {
        out.push(cur);
    }
    out
}

/// `args` as one line that [`split_args`] reads back.
pub(crate) fn join_args(args: &[String]) -> String {
    args.iter()
        .map(
            |a| {
                if a.is_empty() || a.contains(char::is_whitespace) || a.contains('"') { format!("\"{}\"", a.replace('"', "\\\"")) } else { a.clone() }
            },
        )
        .collect::<Vec<_>>()
        .join(" ")
}

/// The names of the runners and environments the user's and the deck's tools offer.
pub(crate) fn tool_names(app: &mut SlideApp) -> (Vec<String>, Vec<String>) {
    let names = |v: &Value, key: &str| -> Vec<String> {
        v[key].as_array().into_iter().flatten().filter_map(|r| r["name"].as_str().map(str::to_string)).collect()
    };
    match app.run("edu.runners", json!({})) {
        Ok(v) => (names(&v, "runners"), names(&v, "envs")),
        Err(e) => {
            app.set_status(e);
            (vec![], vec![])
        }
    }
}

/// The Runner and Environment choices of a pane: empty values pick by the language or file
/// extension (`by`) and the runner's default environment.
pub(crate) fn tool_selects(ui: &mut Ui, by: &'static str, runners: &[String], envs: &[String], runner: &mut String, env: &mut String) {
    let mut entries: Vec<Entry<String>> = vec![Entry::new(String::new(), by)];
    entries.extend(runners.iter().map(|r| Entry::new(r.clone(), r.clone())));
    crate::pane::select(ui, tl!("Runner"), runner, &entries);
    let mut entries: Vec<Entry<String>> = vec![Entry::new(String::new(), tl!("The runner's default"))];
    entries.extend(envs.iter().map(|e| Entry::new(e.clone(), e.clone())));
    crate::pane::select(ui, tl!("Environment"), env, &entries);
}

/// The form's values, kept between frames.
#[derive(Clone, Debug, Default)]
struct Draft {
    loaded: Option<Option<u32>>,
    /// The code block it runs, as an id (empty: the program file), and the slide's blocks.
    block: String,
    blocks: Vec<(u32, String)>,
    file: String,
    label: String,
    args: String,
    runner: String,
    env: String,
    single_instance: bool,
    /// `open`, `minimized` or `none` (the payload's `console`).
    console: String,
    runners: Vec<String>,
    envs: Vec<String>,
    seen: Option<LaunchData>,
}

impl Draft {
    fn from(app: &mut SlideApp, id: Option<u32>, data: Option<&LaunchData>) -> Self {
        let (runners, envs) = tool_names(app);
        let mut d = Draft { loaded: Some(id), runners, envs, single_instance: true, console: "open".into(), ..Draft::default() };
        d.blocks = slide_blocks(app);
        if let Some(data) = data {
            d.block = data.block.map(|b| b.to_string()).unwrap_or_default();
            d.file = data.file.clone();
            d.label = data.label.clone();
            d.args = join_args(&data.args);
            d.runner = data.runner.clone();
            d.env = data.env.clone().unwrap_or_default();
            d.single_instance = data.single_instance;
            d.console = serde_json::to_value(data.console).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default();
            d.seen = Some(data.clone());
        }
        d
    }
}

/// The code blocks of the current slide: id and first line, for the Program choice (UX10).
fn slide_blocks(app: &SlideApp) -> Vec<(u32, String)> {
    crate::labels::blocks(app)
}

pub(crate) fn body(app: &mut SlideApp, ui: &mut Ui) {
    let current = selected(app);
    let key = egui::Id::unique(ID);
    let mut draft = ui.data_mut(|d| d.get_temp_mut_or_default::<Draft>(key).clone());
    let target = current.as_ref().map(|(id, _)| *id);
    if draft.loaded != Some(target) || current.as_ref().is_some_and(|(_, data)| draft.seen.as_ref() != Some(data)) {
        draft = Draft::from(app, target, current.as_ref().map(|(_, d)| d));
    }
    if target.is_none() {
        Text::new(Word::plain(tl!("No launch button is selected: this form inserts a new one."))).shade(Shade::Muted).show(ui);
    }
    Text::new(Word::plain(tl!("The program file is relative to the presentation's folder (save it first)."))).shade(Shade::Muted).show(ui);
    if draft.runners.is_empty() {
        Text::new(Word::plain(tl!("No runner is configured: add a [runners.<name>] section to tools.toml (see the Edu user guide).")))
            .shade(Shade::Muted)
            .show(ui);
    }
    let base = crate::browse::deck_dir(app);
    crate::fields::section(ui, tl!("Launch Button"), "edu.launch.form", true, |ui| {
        FieldGroup::new(Word::plain(tl!("Launch Button"))).show(ui, |ui, _| {
            let mut programs = vec![Entry::new(String::new(), tl!("A program file"))];
            let blocks = draft.blocks.iter().map(|(id, first)| {
                let short: String = first.chars().take(32).collect();
                Entry::new(id.to_string(), format!("{} {id}: {short}", tl!("Code block")))
            });
            programs.extend(blocks);
            crate::pane::select(ui, tl!("Program"), &mut draft.block, &programs);
            if draft.block.is_empty() {
                Field::new(Word::plain(tl!("Program file"))).show(ui, |ui, _| {
                    Row::new().show(ui, |ui, _| {
                        TextField::new(Word::plain(tl!("Program file")), Bind::bound(&mut draft.file)).sizing(Sizing::FillWidth).show(ui);
                        crate::browse::button(ui, tl!("Program file"), crate::browse::Pick::File, base.as_deref(), &mut draft.file);
                    });
                });
            }
            for (label, value) in [(tl!("Label"), &mut draft.label), (tl!("Arguments"), &mut draft.args)] {
                Field::new(Word::plain(label)).show(ui, |ui, _| {
                    TextField::new(Word::plain(label), Bind::bound(value)).sizing(Sizing::FillWidth).show(ui);
                });
            }
            let by = if draft.block.is_empty() { tl!("By the file's extension") } else { tl!("The code block's") };
            tool_selects(ui, by, &draft.runners, &draft.envs, &mut draft.runner, &mut draft.env);
            if let Some(on) = Checkbox::new(Bind::given(draft.single_instance))
                .label(Word::plain(tl!("One instance: a new launch stops the running one")))
                .show(ui)
                .events
                .committed()
            {
                draft.single_instance = *on;
            }
            let consoles = [
                Entry::new("open".to_string(), tl!("Show its output and input in the show")),
                Entry::new("minimized".to_string(), tl!("Minimized: open it when needed")),
                Entry::new("none".to_string(), tl!("None: the program reads no input")),
            ];
            crate::pane::select(ui, tl!("Console"), &mut draft.console, &consoles);
        });
    });
    let running = target.is_some_and(|id| app.session.active().is_some_and(|d| launch::running(d.uid, id)));
    let (mut submit, mut start, mut stop) = (false, false, false);
    Row::new().show(ui, |ui, _| {
        submit = Button::new(if target.is_some() { tl!("Apply") } else { tl!("Insert Launch Button") })
            .enabled(!draft.file.trim().is_empty() || !draft.block.is_empty())
            .show(ui)
            .clicked();
        if target.is_some() {
            start = Button::new(tl!("Launch")).enabled(!running).show(ui).clicked();
            stop = Button::new(tl!("Stop")).enabled(running).show(ui).clicked();
        }
    });
    if submit {
        let mut params = json!({
            "file": draft.file.trim(), "label": draft.label, "args": split_args(&draft.args),
            "runner": draft.runner, "env": draft.env, "single_instance": draft.single_instance, "console": draft.console,
            "block": draft.block.parse::<u32>().ok(),
        });
        let command = match target {
            Some(id) => {
                params["id"] = json!(id);
                "edu.updateLaunch"
            }
            None => "edu.insertLaunch",
        };
        match app.run(command, params) {
            Ok(_) => draft.loaded = None,
            Err(e) => app.set_status(e),
        }
    }
    if start {
        launch_selected(app);
    }
    if stop {
        stop_selected(app);
    }
    ui.data_mut(|d| d.insert_temp(key, draft));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arguments_split_at_spaces_and_quotes_keep_them_together() {
        let args = split_args(r#"--camera 0  "my file.png" """#);
        assert_eq!(args, ["--camera", "0", "my file.png", ""]);
        assert_eq!(split_args(&join_args(&args)), args);
        // Quotes inside an argument survive the round trip (a shell script given to `sh -c`), and
        // a Windows path keeps its backslashes.
        let args = vec!["-c".to_string(), r#"printf "<svg/>""#.to_string(), r"C:\Program Files\x.exe".to_string()];
        assert_eq!(split_args(&join_args(&args)), args);
    }
}
