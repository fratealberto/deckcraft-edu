//! # show_lessons — the Lessons panel of the slide show (L3, D-091)
//!
//! ## What it does
//! During the show, **Lessons** in the show's bar (or Ctrl+L) opens a panel over the left of the
//! slide: the course's presentations (the library chosen in the Lessons pane), narrowed as you
//! type, each opening to its slides; **Search Slides** finds slide titles in every presentation.
//! Choosing a slide goes there: in this presentation, or in another one, opened and shown from
//! that slide. Esc or Ctrl+L closes the panel. A launch button whose program is a presentation
//! (`.deckcraft`) goes there the same way ([`request_file`]).
//!
//! The overlay draws without the app; what it chose waits in [`GO`] until [`frame`], which has the
//! app, opens the presentation (`edu.libraryGoTo`, `file.open`) and starts its show.
//!
//! ## Libraries used and why
//! `edu-library` (the presentations and their contents, read without the session), `craft`
//! widgets on the show's dark face, as the console.
//!
//! ## Upstream touch points
//! `SlideApp::run`, `SlideApp::start_show` (seam S5 hooks `show_bar`, `show_overlay`, `frame`).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};

use craft::behavior::CanvasView;
use craft::behavior::kurbo::Point;
use craft::i18n::Word;
use craft::theme::Mode;
use craft::ui::buttons::{Button, ToggleButton};
use craft::ui::contract::{Bind, Props as _, Show as _, ShowContainer as _, Sizing, ThemeScope};
use craft::ui::display::{Shade, Text};
use craft::ui::layout_components::Stack;
use craft::ui::runtime::focus::FocusRequest;
use craft::ui::text::TextField;
use deckcraft_ui_egui::extensions::ShowFrame;
use deckcraft_ui_egui::{SlideApp, tl};
use edu_console::kind;
use egui::{Rect, Ui, pos2};
use serde_json::{Value, json};

/// The panel's share of the slide's width.
const SHARE: f32 = 0.42;
/// Room kept free under the panel for the show's control bar.
const BAR: f32 = 64.0;
/// Presentations listed at most.
const LIST_MAX: usize = 300;

static OPEN: AtomicBool = AtomicBool::new(false);
static TOGGLE: AtomicBool = AtomicBool::new(false);
/// Set when the panel opens, so its find field takes the keyboard.
static FOCUS: AtomicBool = AtomicBool::new(false);

/// Where the show goes next.
#[derive(Clone, Debug, PartialEq)]
enum Go {
    /// A slide of a library presentation (its path in the library).
    Library { path: String, slide: u64 },
    /// A presentation file, from its first slide.
    File(String),
}

static GO: Mutex<Option<Go>> = Mutex::new(None);

/// Show the presentation at `path` (absolute) from its first slide (a launch button's).
pub(crate) fn request_file(path: String) {
    *GO.lock().unwrap_or_else(PoisonError::into_inner) = Some(Go::File(path));
}

/// What the panel keeps between frames.
#[derive(Clone, Debug, Default)]
struct State {
    find: String,
    /// The presentations (read when the panel opens).
    decks: Option<Result<Vec<edu_library::scan::Deck>, String>>,
    /// The presentation whose slides are shown, with them.
    open: Option<(String, Result<Value, String>)>,
    searched: Option<(String, Result<Value, String>)>,
}

pub(crate) fn show_bar(ui: &mut Ui) {
    if ToggleButton::new(tl!("Lessons"), Bind::given(OPEN.load(Ordering::Relaxed))).show(ui).clicks > 0 {
        TOGGLE.store(true, Ordering::Relaxed);
    }
}

pub(crate) fn show_overlay(ui: &mut Ui, view: &CanvasView, f: &ShowFrame<'_>) {
    let key = ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::L));
    if key | TOGGLE.swap(false, Ordering::Relaxed) {
        let was = OPEN.fetch_xor(true, Ordering::Relaxed);
        FOCUS.store(!was, Ordering::Relaxed);
    }
    if !OPEN.load(Ordering::Relaxed) {
        return;
    }
    if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
        OPEN.store(false, Ordering::Relaxed);
        return;
    }
    let size = &f.doc.slide_size;
    let area = Rect::from_two_pos(view.to_screen(Point::new(0.0, 0.0)), view.to_screen(Point::new(size.width, size.height))).intersect(ui.max_rect());
    let width = (area.width() * SHARE).clamp(280.0, 560.0).min(area.width() - 32.0);
    let rect = Rect::from_min_max(pos2(area.min.x + 16.0, area.min.y + 16.0), pos2(area.min.x + 16.0 + width, area.max.y - BAR));
    ui.painter().rect_filled(rect, 6.0, crate::repl::rgb(kind::BACKGROUND));
    let mut child = ui.new_child(egui::UiBuilder::new().id_salt("edu.show.lessons").max_rect(rect.shrink(12.0)));
    Stack::new().fill().theme(ThemeScope::new().mode(Mode::Dark)).show(&mut child, |ui, _| panel(ui));
}

fn panel(ui: &mut Ui) {
    let key = egui::Id::unique("edu.show.lessons.state");
    let mut st = ui.data_mut(|m| m.get_temp_mut_or_default::<State>(key).clone());
    let decks = st.decks.get_or_insert_with(edu_library::decks).clone();
    Text::new(tl!("Lessons")).role(craft::ui::style::TypeRole::SectionCaption).show(ui);
    let decks = match decks {
        Ok(d) => d,
        Err(e) => {
            Text::new(e).shade(Shade::Muted).show(ui);
            ui.data_mut(|m| m.insert_temp(key, st));
            return;
        }
    };
    let mut field = TextField::search(Word::plain(tl!("Find")), Bind::bound(&mut st.find)).sizing(Sizing::FillWidth);
    if FOCUS.swap(false, Ordering::Relaxed) {
        field = field.request_focus(FocusRequest::Take);
    }
    field.show(ui);
    let words = st.find.trim().to_string();
    if Button::new(tl!("Search Slides")).enabled(!words.is_empty()).show(ui).clicked() {
        st.searched = Some((words.clone(), edu_library::search_for(&words, 50)));
    }
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        if let Some((_, answer)) = st.searched.clone().filter(|(q, _)| *q == words) {
            match answer {
                Ok(v) => {
                    for hit in v["hits"].as_array().into_iter().flatten() {
                        let index = hit["slide"].as_u64();
                        let name = hit["name"].as_str().unwrap_or_default();
                        let label = match index {
                            Some(i) => format!("{name} › {} · {}", i + 1, hit["title"].as_str().unwrap_or_default()),
                            None => name.to_string(),
                        };
                        if Button::new(label).sizing(Sizing::FillWidth).show(ui).clicked() {
                            go(Go::Library { path: hit["path"].as_str().unwrap_or_default().to_string(), slide: index.unwrap_or(0) });
                        }
                    }
                }
                Err(e) => {
                    Text::new(e).shade(Shade::Muted).show(ui);
                }
            }
            return;
        }
        let lower: Vec<String> = words.split_whitespace().map(str::to_lowercase).collect();
        let mut folder = None;
        for deck in decks.iter().filter(|d| lower.iter().all(|w| d.path.to_lowercase().contains(w.as_str()))).take(LIST_MAX) {
            if folder.as_ref() != Some(&deck.folder) {
                Text::new(deck.folder.clone()).shade(Shade::Muted).show(ui);
                folder = Some(deck.folder.clone());
            }
            let open = st.open.as_ref().is_some_and(|(p, _)| *p == deck.path);
            let label = format!("{} {}", if open { "▾" } else { "▸" }, deck.name);
            if Button::new(label).sizing(Sizing::FillWidth).show(ui).clicked() {
                st.open = if open { None } else { Some((deck.path.clone(), edu_library::contents_of(&deck.path))) };
            }
            if let Some((_, answer)) = st.open.clone().filter(|(p, _)| *p == deck.path) {
                slides(ui, &deck.path, answer);
            }
        }
    });
    ui.data_mut(|m| m.insert_temp(key, st));
}

/// One presentation's slides, by chapter.
fn slides(ui: &mut Ui, path: &str, answer: Result<Value, String>) {
    let lesson = match answer {
        Ok(v) => v,
        Err(e) => {
            Text::new(e).shade(Shade::Muted).show(ui);
            return;
        }
    };
    ui.indent(("edu.show.lessons.slides", path), |ui| {
        for chapter in lesson["chapters"].as_array().into_iter().flatten() {
            Text::new(chapter["title"].as_str().unwrap_or_default().to_string()).shade(Shade::Muted).show(ui);
            for slide in chapter["slides"].as_array().into_iter().flatten() {
                let index = slide["index"].as_u64().unwrap_or(0);
                let label = format!("{} · {}", index + 1, slide["title"].as_str().unwrap_or_default());
                if Button::new(label).sizing(Sizing::FillWidth).show(ui).clicked() {
                    go(Go::Library { path: path.to_string(), slide: index });
                }
            }
        }
    });
}

fn go(to: Go) {
    *GO.lock().unwrap_or_else(PoisonError::into_inner) = Some(to);
    OPEN.store(false, Ordering::Relaxed);
}

/// Open what the panel or a launch button chose, and show it.
pub(crate) fn frame(app: &mut SlideApp) {
    let Some(to) = GO.lock().unwrap_or_else(PoisonError::into_inner).take() else { return };
    let showing = app.show.is_some();
    let done = match &to {
        Go::Library { path, slide } => app.run("edu.libraryGoTo", json!({"path": path, "slide": slide})).map(|r| r["slide"].as_u64().unwrap_or(0)),
        Go::File(path) => app.run("file.open", json!({"path": path})).map(|_| 0),
    };
    match done {
        Ok(slide) if showing => app.start_show(usize::try_from(slide).unwrap_or(0), false),
        Ok(_) => {}
        Err(e) => app.set_status(e),
    }
}
