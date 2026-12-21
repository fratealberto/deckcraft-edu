//! # repl — the slide show's console (F5f, D-057, D-059)
//!
//! ## What it does
//! One console over the lower part of the shown slide. It shows either:
//! - the **interactive console**: a program of the user's `tools.toml` (`edu_console::repl`),
//!   opened by **Ctrl+J** (Cmd+J on macOS) or the show bar's **Console** button; or
//! - a **launched program**: a launch button whose `console` is `open` or `minimized` brings the
//!   console to its output when pressed.
//!
//! Its field types a line into the shown program's standard input on Enter (the interactive
//! console, or a launched program's `input()`); Up and Down in the field recall the lines sent
//! before. The title strip has **Minimize**/**Restore** and **Close**: minimised, the console is
//! only that strip, so the slide shows and the program keeps running. Ctrl+J and the Console
//! button restore a minimised console, minimise an open one, and start the interactive console
//! when none is shown. Close stops the interactive console; a launched program keeps running (its
//! button stops it). The show's end stops both (`crate::launch::frame`). A failure to start shows
//! in the console for a few seconds.
//!
//! ## Libraries used and why
//! `egui` painting for the output, `craft` text field and icon buttons (as the editor's console).
//!
//! ## Rust concepts used here
//! - `ui.input_mut(|i| i.consume_key(…))` takes the key press so nothing else acts on it.
//! - `static PANEL: Mutex<Panel>`: what the console shows is shared by the show overlay, the
//!   launch buttons and the show bar's button, which are separate plain `fn` hooks.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};

use craft::behavior::CanvasView;
use craft::behavior::kurbo::Point;
use craft::i18n::Word;
use craft::theme::Mode;
use craft::ui::buttons::{IconButton, ToggleButton};
use craft::ui::contract::{Bind, Props as _, Show as _, ShowContainer as _, ThemeScope};
use craft::ui::layout_components::Stack;
use craft::ui::runtime::focus::FocusRequest;
use craft::ui::text::TextField;
use deckcraft_ui_egui::extensions::ShowFrame;
use deckcraft_ui_egui::icons::Icon;
use deckcraft_ui_egui::tl;
use edu_console::kind;
use edu_console::launch::ConsoleMode;
use edu_tools::run::{self, Stream};
use egui::{Color32, FontId, Rect, Ui, pos2, vec2};

/// Share of the slide's height the open console covers.
const SHARE: f32 = 0.42;
const NOTICE_S: f64 = 6.0;

/// The program the console shows.
#[derive(Clone, Debug, PartialEq)]
enum Source {
    Repl,
    /// A launch button's run, captioned by the button's caption.
    Launch {
        run: u64,
        caption: String,
    },
}

#[derive(Default)]
struct Panel {
    source: Option<Source>,
    minimized: bool,
}

static PANEL: Mutex<Panel> = Mutex::new(Panel { source: None, minimized: false });
/// Set by the show bar's Console button, taken by the next overlay pass.
static TOGGLE: AtomicBool = AtomicBool::new(false);

fn panel() -> std::sync::MutexGuard<'static, Panel> {
    PANEL.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Bring the console to a launch button's new run, as its `console` setting asks.
pub(crate) fn follow_launch(run: u64, caption: String, mode: ConsoleMode) {
    if mode == ConsoleMode::None {
        return;
    }
    let mut p = panel();
    p.source = Some(Source::Launch { run, caption });
    p.minimized = mode == ConsoleMode::Minimized;
}

/// Forget what the console shows (the show ended).
pub(crate) fn reset() {
    *panel() = Panel::default();
}

/// The show bar's Console button: a pressed toggle while a console is shown and open.
pub(crate) fn show_bar(ui: &mut Ui) {
    let open = {
        let p = panel();
        p.source.is_some() && !p.minimized
    };
    if ToggleButton::new(tl!("Console"), Bind::given(open)).show(ui).clicks > 0 {
        TOGGLE.store(true, Ordering::Relaxed);
    }
}

/// What the console shows while it still has something to show: the interactive console while
/// it runs; a launched program until the console is closed (its last lines stay readable).
fn shown() -> Option<(Source, bool)> {
    let mut p = panel();
    if p.source == Some(Source::Repl) && edu_console::repl::current().is_none() {
        p.source = None;
    }
    p.source.clone().map(|s| (s, p.minimized))
}

fn run_of(source: &Source) -> Option<u64> {
    match source {
        Source::Repl => edu_console::repl::current(),
        Source::Launch { run, .. } => Some(*run),
    }
}

pub(crate) fn show_overlay(ui: &mut Ui, view: &CanvasView, f: &ShowFrame<'_>) {
    // The console's controls stand on its dark face in every theme, as the show's bars do.
    let mut child = ui.new_child(egui::UiBuilder::new().id_salt("edu.repl").max_rect(ui.max_rect()));
    Stack::new().fill().theme(ThemeScope::new().mode(Mode::Dark)).show(&mut child, |ui, _| overlay(ui, view, f));
}

fn overlay(ui: &mut Ui, view: &CanvasView, f: &ShowFrame<'_>) {
    let key = ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::J));
    let toggle = key | TOGGLE.swap(false, Ordering::Relaxed);
    let notice_key = egui::Id::unique("edu.repl.notice");
    let input_key = egui::Id::unique("edu.repl.input");
    let focus_key = egui::Id::unique("edu.repl.focus");
    let had_focus_key = egui::Id::unique("edu.repl.had_focus");
    let history_key = egui::Id::unique("edu.repl.history");
    let now = ui.input(|i| i.time);
    if toggle {
        match shown() {
            Some((_, true)) => {
                panel().minimized = false;
                ui.data_mut(|d| d.insert_temp(focus_key, true));
            }
            Some((_, false)) => {
                panel().minimized = true;
                ui.data_mut(|d| d.insert_temp(had_focus_key, false));
            }
            None => {
                let dir = crate::launch::deck_dir(f.doc_uid);
                let languages = edu_console::repl::slide_languages(f.doc, f.state.slide);
                match edu_console::repl::start(dir.as_deref(), None, &languages) {
                    Ok(_) => {
                        *panel() = Panel { source: Some(Source::Repl), minimized: false };
                        ui.data_mut(|d| d.insert_temp(focus_key, true));
                    }
                    Err(e) => {
                        ui.data_mut(|d| d.insert_temp(notice_key, (e, now)));
                    }
                }
            }
        }
    }
    let notice = ui.data(|d| d.get_temp::<(String, f64)>(notice_key)).filter(|(_, at)| now - at < NOTICE_S);
    let current = shown();
    if current.is_none() && notice.is_none() {
        return;
    }
    // The slide's box on screen (not the show's bars around it).
    let size = &f.doc.slide_size;
    let area = Rect::from_two_pos(view.to_screen(Point::new(0.0, 0.0)), view.to_screen(Point::new(size.width, size.height))).intersect(ui.max_rect());
    let font_size = (area.height() * SHARE / 16.0).clamp(12.0, 22.0);
    let font = FontId::monospace(font_size);
    let pitch = font_size * 1.25;
    let pad = font_size * 0.6;
    let field_h = font_size + 14.0;
    let minimized = current.as_ref().is_some_and(|(_, m)| *m);
    let rect = if minimized {
        let w = (area.width() * 0.5).clamp(220.0, 520.0).min(area.width() - 32.0);
        Rect::from_min_size(pos2(area.min.x + 16.0, area.max.y - 16.0 - field_h - pad), vec2(w, field_h + pad))
    } else {
        Rect::from_min_max(pos2(area.min.x + 16.0, area.max.y - area.height() * SHARE), pos2(area.max.x - 16.0, area.max.y - 16.0))
    };
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 6.0, rgb(kind::BACKGROUND).gamma_multiply(0.94));
    let snap = current.as_ref().and_then(|(s, _)| run_of(s)).and_then(run::snapshot);
    let live = snap.as_ref().is_some_and(|s| !s.state.finished());
    let title = match (current.as_ref().map(|(s, _)| s), &snap) {
        (Some(Source::Repl), Some(s)) => format!("{} · {}", tl!("Interactive console"), s.command),
        (Some(Source::Launch { caption, .. }), Some(s)) if live => format!("{caption} · {}", s.command),
        (Some(Source::Launch { caption, .. }), Some(s)) => format!("{caption} · {}", edu_console::status(s, None)),
        _ => tl!("Console").to_string(),
    };
    // Minimised, a program waiting for an answer says so first, so the presenter sees it.
    let title = if minimized && live && snap.as_ref().is_some_and(|s| s.prompt) { format!("{} · {title}", tl!("Waiting for input")) } else { title };
    // Title strip: its text, then Minimize/Restore and Close at the right.
    let button = field_h;
    let buttons = Rect::from_min_max(
        pos2(rect.max.x - pad / 2.0 - 2.0 * button, rect.min.y + pad / 4.0),
        pos2(rect.max.x - pad / 2.0, rect.min.y + pad / 4.0 + button),
    );
    let title_room = (buttons.min.x - rect.min.x - pad).max(0.0);
    let galley = painter.layout(title, font.clone(), rgb(kind::INFO), f32::INFINITY);
    let title_painter = ui.painter_at(Rect::from_min_size(rect.min, vec2(pad + title_room, rect.height())));
    title_painter.galley(rect.min + vec2(pad, pad / 4.0 + (button - galley.size().y) / 2.0), galley, rgb(kind::INFO));
    if let Some((source, _)) = &current {
        let (icon, name) = if minimized { (Icon::ChevronUp, tl!("Restore console")) } else { (Icon::ChevronDown, tl!("Minimize console")) };
        let flip = IconButton::new(icon.id())
            .label(Word::plain(name))
            .tooltip(name)
            .id_salt("edu.repl.flip")
            .show_at(ui, Rect::from_min_size(buttons.min, vec2(button, button)));
        let close = IconButton::new(Icon::Close.id())
            .label(Word::plain(tl!("Close console")))
            .tooltip(tl!("Close console"))
            .id_salt("edu.repl.close")
            .show_at(ui, Rect::from_min_size(buttons.min + vec2(button, 0.0), vec2(button, button)));
        if craft::ui::contract::clicked(&flip) {
            let mut p = panel();
            p.minimized = !p.minimized;
        }
        if craft::ui::contract::clicked(&close) {
            if *source == Source::Repl {
                edu_console::repl::stop();
            }
            reset();
            ui.data_mut(|d| d.insert_temp(had_focus_key, false));
            return;
        }
    }
    if live {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
    }
    if minimized {
        return;
    }
    let mut lines: Vec<(Color32, String)> = Vec::new();
    if let Some(s) = &snap {
        lines.extend(s.lines.iter().map(|(k, t)| {
            let c = match k {
                Stream::Out => kind::TEXT,
                Stream::Err => kind::ERROR,
                Stream::In => kind::INPUT,
            };
            (rgb(c), t.clone())
        }));
    }
    if let Some((text, _)) = &notice {
        lines.push((rgb(kind::ERROR), text.clone()));
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
    }
    let takes_input = live && snap.as_ref().is_some_and(|s| s.stdin);
    let top = rect.min.y + pad / 4.0 + button + pad / 2.0;
    let bottom = if takes_input { rect.max.y - field_h - pad } else { rect.max.y - pad };
    let room = (((bottom - top) / pitch).floor().max(1.0)) as usize;
    // The last lines that fit, as a terminal scrolls.
    let first = lines.len().saturating_sub(room);
    for (i, (color, text)) in lines[first..].iter().enumerate() {
        painter.text(pos2(rect.min.x + pad, top + i as f32 * pitch), egui::Align2::LEFT_TOP, text, font.clone(), *color);
    }
    let Some(run) = current.as_ref().and_then(|(s, _)| run_of(s)).filter(|_| takes_input) else { return };
    let strip = Rect::from_min_max(pos2(rect.min.x + pad, rect.max.y - field_h - pad / 2.0), pos2(rect.max.x - pad, rect.max.y - pad / 2.0));
    let mut text = ui.data_mut(|d| d.get_temp::<String>(input_key).unwrap_or_default());
    let mut history = ui.data_mut(|d| d.get_temp::<History>(history_key).unwrap_or_default());
    // Up/Down are taken only while the field had the focus, so the show keeps its arrow keys otherwise.
    if ui.data(|d| d.get_temp::<bool>(had_focus_key)).unwrap_or(false) {
        let up = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp));
        let down = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown));
        if let Some(recalled) = history.step(up, down) {
            text = recalled;
        }
    }
    let label = if current.as_ref().is_some_and(|(s, _)| *s == Source::Repl) { tl!("Interactive console input") } else { tl!("Program input") };
    let mut field = TextField::new(Word::plain(label), Bind::bound(&mut text)).mono().submits().id(input_key);
    // Whether the field holds the focus is tracked here: the response is the outer component's,
    // not its text part's, so `has_focus` on it stays false while the user types.
    let mut focused = ui.data(|d| d.get_temp::<bool>(had_focus_key)).unwrap_or(false);
    if ui.data_mut(|d| d.remove_temp::<bool>(focus_key)).unwrap_or(false) {
        field = field.request_focus(FocusRequest::Take);
        focused = true;
    }
    let out = field.show_at(ui, strip);
    if out.submitted {
        if let Err(e) = run::send(run, &text) {
            ui.data_mut(|d| d.insert_temp(notice_key, (e.to_string(), now)));
        }
        history.push(&text);
        text.clear();
        ui.data_mut(|d| d.insert_temp(focus_key, true));
    }
    if out.text_lost_focus || out.escaped {
        focused = false;
    } else if out.response.clicked() {
        focused = true;
    }
    ui.data_mut(|d| {
        d.insert_temp(input_key, text);
        d.insert_temp(history_key, history);
        d.insert_temp(had_focus_key, focused);
    });
}

fn rgb([r, g, b]: [u8; 3]) -> Color32 {
    Color32::from_rgb(r, g, b)
}

/// The lines sent to the console, oldest first, and the one Up/Down last recalled.
#[derive(Clone, Default)]
struct History {
    lines: Vec<String>,
    at: Option<usize>,
}

impl History {
    /// Keeps a sent line (not a blank one, nor the same line twice in a row) and ends the recall.
    fn push(&mut self, line: &str) {
        if !line.trim().is_empty() && self.lines.last().map(String::as_str) != Some(line) {
            self.lines.push(line.to_string());
        }
        self.at = None;
    }

    /// Up recalls an older line, Down a newer one; Down past the newest gives an empty field.
    /// `None` when neither key was pressed or there is nothing to recall.
    fn step(&mut self, up: bool, down: bool) -> Option<String> {
        if self.lines.is_empty() || up == down {
            return None;
        }
        self.at = match (self.at, up) {
            (None, true) => Some(self.lines.len() - 1),
            (Some(i), true) => Some(i.saturating_sub(1)),
            (None, false) => return None,
            (Some(i), false) if i + 1 < self.lines.len() => Some(i + 1),
            (Some(_), false) => None,
        };
        Some(self.at.and_then(|i| self.lines.get(i).cloned()).unwrap_or_default())
    }
}

#[cfg(test)]
mod tests {
    use super::History;

    #[test]
    fn history_walks_back_and_forth() {
        let mut h = History::default();
        for line in ["a = 1", "a = 1", " ", "print(a)"] {
            h.push(line);
        }
        assert_eq!(h.step(true, false).as_deref(), Some("print(a)"));
        assert_eq!(h.step(true, false).as_deref(), Some("a = 1"));
        // Older than the oldest stays on it; repeats and blank lines were not kept.
        assert_eq!(h.step(true, false).as_deref(), Some("a = 1"));
        assert_eq!(h.step(false, true).as_deref(), Some("print(a)"));
        assert_eq!(h.step(false, true).as_deref(), Some(""));
        assert_eq!(h.step(false, true), None);
    }
}
