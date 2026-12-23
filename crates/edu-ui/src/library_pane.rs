//! # library_pane — the Lessons pane: a course folder as a tree of presentations (L3, D-091)
//!
//! ## What it does
//! The user gives the course folder once (remembered). The pane lists its presentations folder by
//! folder; **Find** narrows the list by name as you type, and **Search Slides** also finds slide
//! titles in every presentation. Opening a presentation's row shows its chapters and slides; a
//! slide's row opens the presentation there (or brings it forward when it is open). Everything
//! goes through `edu.libraryOpen`, `edu.libraryContents`, `edu.librarySearch` and
//! `edu.libraryGoTo`, so an agent can do the same.
//!
//! ## Libraries used and why
//! `craft` widgets, as the other Edu panes.
//!
//! ## Rust concepts used here
//! - The draft lives in egui's memory between frames (`get_temp_mut_or_default`), as in the other
//!   panes; it keeps the answers, so a frame reads no file.
//!
//! ## Upstream touch points
//! `SlideApp::run` (commands), `view.pane`.

use craft::i18n::Word;
use craft::ui::buttons::Button;
use craft::ui::contract::{Bind, Props as _, Show as _, ShowContainer as _, Sizing};
use craft::ui::display::{Shade, Text};
use craft::ui::form::Field;
use craft::ui::layout_components::Row;
use craft::ui::text::TextField;
use deckcraft_ui_egui::{SlideApp, tl};
use egui::Ui;
use serde_json::{Value, json};

/// The pane's `view.pane` id.
pub(crate) const ID: &str = "edu.library";
/// Presentations listed at most while finding by name.
const LIST_MAX: usize = 400;

#[derive(Clone, Debug, Default)]
struct Draft {
    /// The course folder as typed.
    root: String,
    /// The last `edu.libraryOpen` answer (`None` until the pane first asks).
    library: Option<Result<Value, String>>,
    find: String,
    /// The last slide search: its words and answer.
    searched: Option<(String, Result<Value, String>)>,
    /// The presentation whose contents are shown, and their answer.
    open: Option<(String, Result<Value, String>)>,
}

fn s(v: &Value, key: &str) -> String {
    v.get(key).and_then(Value::as_str).unwrap_or_default().to_string()
}

pub(crate) fn body(app: &mut SlideApp, ui: &mut Ui) {
    let key = egui::Id::unique(ID);
    let mut d = ui.data_mut(|m| m.get_temp_mut_or_default::<Draft>(key).clone());
    if d.library.is_none() {
        // Quietly: no library yet is the normal start, said below as a hint.
        d.library = Some(app.session.execute("edu.libraryOpen", &json!({})).map_err(|e| e.to_string()));
        if let Some(Ok(v)) = &d.library {
            d.root = s(v, "root");
        }
    }
    Field::new(Word::plain(tl!("Course folder"))).show(ui, |ui, _| {
        Row::new().show(ui, |ui, _| {
            TextField::new(Word::plain(tl!("Course folder")), Bind::bound(&mut d.root)).mono().sizing(Sizing::FillWidth).show(ui);
            crate::browse::button(ui, tl!("Course folder"), crate::browse::Pick::Folder, None, &mut d.root);
            if Button::new(tl!("Open")).show(ui).clicked() {
                d.library = Some(app.run("edu.libraryOpen", json!({"root": d.root.trim()})).map_err(|e| e.to_string()));
                d.searched = None;
                d.open = None;
            }
        });
    });
    let decks = match d.library.clone() {
        Some(Ok(v)) => v["decks"].as_array().cloned().unwrap_or_default(),
        _ => {
            Text::new(tl!("Choose the folder of a course (the folder that holds its presentations, in subfolders too) and press Open."))
                .shade(Shade::Muted)
                .show(ui);
            ui.data_mut(|m| m.insert_temp(key, d));
            return;
        }
    };
    Field::new(Word::plain(tl!("Find"))).show(ui, |ui, _| {
        Row::new().show(ui, |ui, _| {
            TextField::search(Word::plain(tl!("Find")), Bind::bound(&mut d.find)).sizing(Sizing::FillWidth).show(ui);
            let words = d.find.trim().to_string();
            if Button::new(tl!("Search Slides")).enabled(!words.is_empty()).show(ui).clicked() {
                let answer = app.run("edu.librarySearch", json!({"query": words})).map_err(|e| e.to_string());
                d.searched = Some((words, answer));
            }
        });
    });
    let words: Vec<String> = d.find.split_whitespace().map(str::to_lowercase).collect();
    if let Some((query, answer)) = d.searched.clone().filter(|(q, _)| *q == d.find.trim()) {
        hits(app, ui, &query, answer);
        ui.data_mut(|m| m.insert_temp(key, d));
        return;
    }
    let shown: Vec<&Value> = decks.iter().filter(|x| words.iter().all(|w| s(x, "path").to_lowercase().contains(w.as_str()))).take(LIST_MAX).collect();
    Text::new(format!("{} {}", shown.len(), tl!("presentations"))).shade(Shade::Muted).show(ui);
    if let Some(Ok(v)) = &d.library {
        if let Some(w) = v["warning"].as_str() {
            Text::new(format!("⚠ {w}")).show(ui);
        }
        if v["order"] == "library.toml" {
            Text::new(tl!("In the order of library.toml in the course folder (edit it to change the order).")).shade(Shade::Muted).show(ui);
        } else if Button::new(tl!("Save Library Tree")).show(ui).clicked() {
            match app.run("edu.librarySaveTree", json!({})) {
                Ok(r) => {
                    app.set_status(format!("{} {}", tl!("Library tree written; edit it to reorder the lessons:"), s(&r, "path")));
                    d.library = Some(app.run("edu.libraryOpen", json!({})).map_err(|e| e.to_string()));
                }
                Err(e) => app.set_status(e),
            }
        }
    }
    let mut folder = None;
    for deck in shown {
        let f = s(deck, "folder");
        if folder.as_ref() != Some(&f) {
            let caption = if f.is_empty() { tl!("Course folder").to_string() } else { f.clone() };
            Text::new(caption).role(craft::ui::style::TypeRole::SectionCaption).show(ui);
            folder = Some(f);
        }
        let path = s(deck, "path");
        let open = d.open.as_ref().is_some_and(|(p, _)| *p == path);
        let label = format!("{} {}", if open { "▾" } else { "▸" }, s(deck, "name"));
        if Button::new(label).sizing(Sizing::FillWidth).show(ui).clicked() {
            d.open = if open { None } else { Some((path.clone(), app.run("edu.libraryContents", json!({"path": path})).map_err(|e| e.to_string()))) };
        }
        if let Some((_, answer)) = d.open.clone().filter(|(p, _)| *p == path) {
            contents(app, ui, &path, answer);
        }
    }
    ui.data_mut(|m| m.insert_temp(key, d));
}

/// One presentation's chapters and slides, each slide a row that goes there.
fn contents(app: &mut SlideApp, ui: &mut Ui, path: &str, answer: Result<Value, String>) {
    let lesson = match answer {
        Ok(v) => v,
        Err(e) => {
            Text::new(e).shade(Shade::Muted).show(ui);
            return;
        }
    };
    ui.indent(("edu.library.contents", path), |ui| {
        for chapter in lesson["chapters"].as_array().into_iter().flatten() {
            Text::new(s(chapter, "title")).shade(Shade::Muted).show(ui);
            for slide in chapter["slides"].as_array().into_iter().flatten() {
                let index = slide["index"].as_u64().unwrap_or(0);
                let hidden = if slide["hidden"].as_bool() == Some(true) { format!(" ({})", tl!("hidden")) } else { String::new() };
                let label = format!("{} · {}{hidden}", index + 1, s(slide, "title"));
                if Button::new(label).sizing(Sizing::FillWidth).show(ui).clicked() {
                    go(app, path, index);
                }
            }
        }
    });
}

/// The slides and presentations a search found.
fn hits(app: &mut SlideApp, ui: &mut Ui, query: &str, answer: Result<Value, String>) {
    let found = match answer {
        Ok(v) => v["hits"].as_array().cloned().unwrap_or_default(),
        Err(e) => {
            Text::new(e).shade(Shade::Muted).show(ui);
            return;
        }
    };
    Text::new(format!("{} {} “{query}”", found.len(), tl!("found for"))).shade(Shade::Muted).show(ui);
    for hit in found {
        let index = hit["slide"].as_u64();
        let label = match index {
            Some(i) => format!("{} › {} · {}", s(&hit, "name"), i + 1, s(&hit, "title")),
            None => s(&hit, "name"),
        };
        if Button::new(label).sizing(Sizing::FillWidth).show(ui).clicked() {
            go(app, &s(&hit, "path"), index.unwrap_or(0));
        }
    }
}

fn go(app: &mut SlideApp, path: &str, slide: u64) {
    if let Err(e) = app.run("edu.libraryGoTo", json!({"path": path, "slide": slide})) {
        app.set_status(e);
    }
}
