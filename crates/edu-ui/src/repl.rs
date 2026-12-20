//! # repl — the interactive console in the slide show (F5f, D-057)
//!
//! ## What it does
//! During the show, **Ctrl+J** (Cmd+J on macOS) opens a console over the lower part of the slide:
//! an interactive program of the user's `tools.toml` (`edu_console::repl`), its output, and a
//! field that types a line into it on Enter; Up and Down in the field recall the lines sent before
//! (this session's history, kept while the window lives). Ctrl+J again closes it and stops the program; the
//! show's end stops it too (`crate::launch::frame`). A failure to start (no interactive runner)
//! shows in the panel for a few seconds.
//!
//! ## Libraries used and why
//! `egui` painting for the output, `craft` text field for the input (as the editor's console).
//!
//! ## Rust concepts used here
//! - `ui.input_mut(|i| i.consume_key(…))` takes the key press so nothing else acts on it.

use craft::behavior::CanvasView;
use craft::behavior::kurbo::Point;
use craft::i18n::Word;
use craft::ui::contract::{Bind, Props as _, Show as _};
use craft::ui::runtime::focus::FocusRequest;
use craft::ui::text::TextField;
use deckcraft_ui_egui::extensions::ShowFrame;
use deckcraft_ui_egui::tl;
use edu_console::kind;
use edu_tools::run::{self, Stream};
use egui::{Color32, FontId, Rect, Ui, pos2, vec2};

/// Share of the slide's height the console covers.
const SHARE: f32 = 0.42;
const NOTICE_S: f64 = 6.0;

fn rgb([r, g, b]: [u8; 3]) -> Color32 {
    Color32::from_rgb(r, g, b)
}

pub(crate) fn show_overlay(ui: &mut Ui, view: &CanvasView, f: &ShowFrame<'_>) {
    let toggle = ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::J));
    let notice_key = egui::Id::unique("edu.repl.notice");
    let input_key = egui::Id::unique("edu.repl.input");
    let focus_key = egui::Id::unique("edu.repl.focus");
    let had_focus_key = egui::Id::unique("edu.repl.had_focus");
    let history_key = egui::Id::unique("edu.repl.history");
    let now = ui.input(|i| i.time);
    if toggle {
        if edu_console::repl::current().is_some() {
            edu_console::repl::stop();
        } else {
            let dir = crate::launch::deck_dir(f.doc_uid);
            let languages = edu_console::repl::slide_languages(f.doc, f.state.slide);
            match edu_console::repl::start(dir.as_deref(), None, &languages) {
                Ok(_) => {
                    ui.data_mut(|d| d.insert_temp(focus_key, true));
                }
                Err(e) => {
                    ui.data_mut(|d| d.insert_temp(notice_key, (e, now)));
                }
            }
        }
    }
    let notice = ui.data(|d| d.get_temp::<(String, f64)>(notice_key)).filter(|(_, at)| now - at < NOTICE_S);
    let run = edu_console::repl::current();
    if run.is_none() && notice.is_none() {
        return;
    }
    // The slide's box on screen (not the show's bars around it).
    let size = &f.doc.slide_size;
    let area = Rect::from_two_pos(view.to_screen(Point::new(0.0, 0.0)), view.to_screen(Point::new(size.width, size.height))).intersect(ui.max_rect());
    let rect = Rect::from_min_max(pos2(area.min.x + 16.0, area.max.y - area.height() * SHARE), pos2(area.max.x - 16.0, area.max.y - 16.0));
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 6.0, rgb(kind::BACKGROUND).gamma_multiply(0.94));
    let size = (rect.height() / 16.0).clamp(12.0, 22.0);
    let font = FontId::monospace(size);
    let pitch = size * 1.25;
    let pad = size * 0.6;
    let mut lines: Vec<(Color32, String)> = Vec::new();
    let snap = run.and_then(run::snapshot);
    let title = match &snap {
        Some(s) => format!("{} · {} · {}", tl!("Interactive console"), s.command, tl!("Ctrl+J closes")),
        None => tl!("Interactive console").to_string(),
    };
    lines.push((rgb(kind::INFO), title));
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
    let field_h = size + 14.0;
    let room = (((rect.height() - 2.0 * pad - field_h) / pitch).floor().max(1.0)) as usize;
    // The title stays; the output scrolls.
    let tail = lines.len().saturating_sub(room.saturating_sub(1)).max(1);
    let shown: Vec<&(Color32, String)> = lines.iter().take(1).chain(lines.iter().skip(tail)).collect();
    for (i, (color, text)) in shown.iter().enumerate() {
        painter.text(rect.min + vec2(pad, pad + i as f32 * pitch), egui::Align2::LEFT_TOP, text, font.clone(), *color);
    }
    if run.is_some() {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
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
        let mut field = TextField::new(Word::plain(tl!("Interactive console input")), Bind::bound(&mut text)).mono().submits().id(input_key);
        // Whether the field holds the focus is tracked here: the response is the outer component's,
        // not its text part's, so `has_focus` on it stays false while the user types.
        let mut focused = ui.data(|d| d.get_temp::<bool>(had_focus_key)).unwrap_or(false);
        if ui.data_mut(|d| d.remove_temp::<bool>(focus_key)).unwrap_or(false) {
            field = field.request_focus(FocusRequest::Take);
            focused = true;
        }
        let out = field.show_at(ui, strip);
        if out.submitted {
            if let Err(e) = edu_console::repl::send(&text) {
                ui.data_mut(|d| d.insert_temp(notice_key, (e, now)));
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
