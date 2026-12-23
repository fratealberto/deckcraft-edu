//! # library_pane — the Lessons pane: a course folder as a tree of presentations (L3, D-091)
//!
//! ## What it does
//! The user gives the course folder once (remembered). The pane shows its presentations as a
//! compact tree, folder by folder (folders start closed; **Find** narrows the tree by name as you
//! type and opens it, and **Search Slides** also finds slide titles in every presentation).
//! A presentation's disclosure shows its chapters and slides; a double click (or Enter) on a
//! presentation opens it at its first slide, and a click on a slide opens the presentation there
//! (or brings it forward when it is open). The same tree is a section of the Home page, so a
//! lesson opens from the start screen too (seam S5 `home`). Everything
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

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use craft::behavior::{DisplayOrder, ItemSource};
use craft::i18n::Word;
use craft::ui::buttons::Button;
use craft::ui::contract::{Bind, CollectionEvent, Props as _, SelectMode, Show as _, ShowCollection as _, ShowContainer as _, Sizing};
use craft::ui::display::{Shade, Text};
use craft::ui::form::Field;
use craft::ui::layout_components::Row;
use craft::ui::list::{List, ListRow};
use craft::ui::text::TextField;
use deckcraft_ui_egui::icons::Icon;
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
    tree: Tree,
}

/// A row of the tree.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Key {
    Folder(String),
    Deck(String),
    /// A chapter's title inside a presentation: (path, chapter).
    Chapter(String, usize),
    /// A slide: (path, index).
    Slide(String, u64),
    /// The contents that could not be read.
    Error(String),
}

/// The tree's rows in order, each with its depth, label and whether it is open (`Some` for a group).
struct Rows {
    rows: Vec<(Key, usize, String, Option<bool>)>,
}

impl DisplayOrder<Key> for Rows {
    fn len(&self) -> usize {
        self.rows.len()
    }
    fn key(&self, at: usize) -> Key {
        self.rows.get(at).map_or(Key::Error(String::new()), |r| r.0.clone())
    }
    fn depth(&self, at: usize) -> usize {
        self.rows.get(at).map_or(0, |r| r.1)
    }
    fn has_children(&self, at: usize) -> bool {
        self.rows.get(at).is_some_and(|r| r.3.is_some())
    }
    fn open(&self, at: usize) -> bool {
        self.rows.get(at).is_some_and(|r| r.3 == Some(true))
    }
    fn is_section(&self, at: usize) -> bool {
        self.rows.get(at).is_some_and(|r| matches!(r.0, Key::Chapter(..)))
    }
    fn text(&self, at: usize) -> Option<Cow<'_, str>> {
        self.rows.get(at).map(|r| Cow::Borrowed(r.2.as_str()))
    }
}

impl ItemSource<Key> for Rows {}

fn s(v: &Value, key: &str) -> String {
    v.get(key).and_then(Value::as_str).unwrap_or_default().to_string()
}

/// The Home page's (and start screen's) Lessons section: the same tree as the pane.
pub(crate) fn home(app: &mut SlideApp, ui: &mut Ui) {
    let _ = craft::ui::sections::Section::fixed(tl!("Lessons"))
        .strength(craft::ui::sections::HeaderStrength::Heading)
        .quiet_header()
        .show(ui, |ui, _| body(app, ui));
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
                d.tree.forget();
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
    let shown: Vec<(String, String, String)> = shown.iter().map(|x| (s(x, "folder"), s(x, "path"), s(x, "name"))).collect();
    let mut read = |path: &str| app.run("edu.libraryContents", json!({"path": path})).map_err(|e| e.to_string());
    if let Some((path, slide)) = tree(ui, &shown, !words.is_empty(), &mut d.tree, &mut read) {
        go(app, &path, slide);
    }
    ui.data_mut(|m| m.insert_temp(key, d));
}

/// The tree's state: the folders and presentations shown open (with their contents).
#[derive(Clone, Debug, Default)]
pub(crate) struct Tree {
    folders: BTreeSet<String>,
    open: BTreeMap<String, Result<Value, String>>,
}

impl Tree {
    /// Close every presentation (another library was opened).
    pub(crate) fn forget(&mut self) {
        self.open.clear();
    }

    /// Open or close a folder or a presentation (reading its contents with `read` when it opens).
    fn toggle(&mut self, key: &Key, open: bool, read: &mut dyn FnMut(&str) -> Result<Value, String>) {
        match key {
            Key::Folder(f) if open => {
                self.folders.insert(f.clone());
            }
            Key::Folder(f) => {
                self.folders.remove(f);
            }
            Key::Deck(path) if open => {
                self.open.insert(path.clone(), read(path));
            }
            Key::Deck(path) => {
                self.open.remove(path);
            }
            _ => {}
        }
    }
}

/// The library as a compact tree (the pane's, Home's and the show's Lessons panel): `decks` as
/// (folder, path, name) in order; while `finding`, every folder is open. A presentation's
/// contents come from `read` when it opens. Returns the slide chosen: (path, index), by a
/// double click or Enter on a presentation (its first slide) or a click on a slide.
pub(crate) fn tree(
    ui: &mut Ui,
    decks: &[(String, String, String)],
    finding: bool,
    t: &mut Tree,
    read: &mut dyn FnMut(&str) -> Result<Value, String>,
) -> Option<(String, u64)> {
    let mut rows = Vec::new();
    let mut folder: Option<&String> = None;
    for (f, path, name) in decks {
        let folder_open = finding || t.folders.contains(f);
        if folder != Some(f) {
            let caption = if f.is_empty() { tl!("Course folder").to_string() } else { f.clone() };
            rows.push((Key::Folder(f.clone()), 0, caption, Some(folder_open)));
            folder = Some(f);
        }
        if !folder_open {
            continue;
        }
        let contents = t.open.get(path);
        rows.push((Key::Deck(path.clone()), 1, name.clone(), Some(contents.is_some())));
        match contents {
            Some(Ok(lesson)) => {
                let chapters = lesson["chapters"].as_array().cloned().unwrap_or_default();
                let titled = chapters.len() > 1;
                for (c, chapter) in chapters.iter().enumerate() {
                    if titled {
                        rows.push((Key::Chapter(path.clone(), c), 2, s(chapter, "title"), None));
                    }
                    for slide in chapter["slides"].as_array().into_iter().flatten() {
                        let index = slide["index"].as_u64().unwrap_or(0);
                        let hidden = if slide["hidden"].as_bool() == Some(true) { format!(" ({})", tl!("hidden")) } else { String::new() };
                        rows.push((Key::Slide(path.clone(), index), 2, format!("{} · {}{hidden}", index + 1, s(slide, "title")), None));
                    }
                }
            }
            Some(Err(e)) => rows.push((Key::Error(path.clone()), 2, e.clone(), None)),
            None => {}
        }
    }
    let source = Rows { rows };
    let out = List::<Key>::new(Word::plain(tl!("Lessons")))
        .tree(true)
        .select(SelectMode::Single)
        .natural_height(true)
        .sizing(Sizing::FillWidth)
        .header(false)
        .show_items(ui, &source, &mut |k, item| {
            let (_, depth, label, open) = source.rows.get(item.at).cloned().unwrap_or((k.clone(), 0, String::new(), None));
            let row = match k {
                Key::Folder(_) => ListRow::new(label).icon(if open == Some(true) { Icon::OpenFolder } else { Icon::Folder }.id().into()),
                Key::Deck(_) => ListRow::new(label).icon(Icon::Slide.id().into()),
                Key::Chapter(..) => ListRow::new(label).section_heading(),
                Key::Slide(..) | Key::Error(_) => ListRow::new(label),
            };
            let row = row.depth(depth);
            match open {
                Some(o) => row.group(o),
                None => row,
            }
        });
    let mut chosen = None;
    for event in out.events {
        match event {
            CollectionEvent::Open(change) => t.toggle(&change.key, change.open, read),
            // A double click or Enter: a presentation opens at its first slide, a slide there.
            CollectionEvent::Activate(Key::Deck(path)) => chosen = Some((path, 0)),
            CollectionEvent::Activate(Key::Slide(path, index)) => chosen = Some((path, index)),
            CollectionEvent::Activate(k @ Key::Folder(_)) => {
                let open = matches!(&k, Key::Folder(f) if t.folders.contains(f));
                t.toggle(&k, !open, read);
            }
            // A click on a slide goes there.
            CollectionEvent::Picked { key: Key::Slide(path, index), .. } => chosen = Some((path, index)),
            CollectionEvent::Selection {
                change: craft::behavior::SelectionChange::Set(keys), by: craft::ui::contract::LeadSource::Pointer, ..
            } => {
                if let Some(Key::Slide(path, index)) = keys.last() {
                    chosen = Some((path.clone(), *index));
                }
            }
            _ => {}
        }
    }
    chosen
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
