//! # docs_pane — the Documentation pane: browse a doc bundle (F6, P5.3)
//!
//! ## What it does
//! The user gives a doc bundle's folder; the pane lists its top-level entries (or a search's
//! results), opens an entry's children, and shows the selected entry's signatures and page. It
//! reads only, through `edu.docsOpen`, `edu.docsSearch` and `edu.docsPage`, so an agent sees the
//! same. At the top, **Import Documentation** ([`crate::import_docs`]) looks a symbol up in a docset
//! or a Python environment and puts the page on the slide (`edu.docs` element, P5.4).
//! Above the bundle, the **Docsets folder** setting (Zeal/Dash docsets, `[docs] docsets` in
//! `tools.toml`) is shown through `edu.docsets` and saved with `edu.docsSetFolder`.
//!
//! ## Libraries used and why
//! `craft` widgets, as the other Edu panes.
//!
//! ## Rust concepts used here
//! - The pane keeps the last answers (`Value`) in its draft and asks again only when the folder,
//!   the query or the entry changes, so a frame costs no file reads.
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
pub(crate) const ID: &str = "edu.docs";
/// Most entries listed at once.
const LIST_MAX: usize = 40;

#[derive(Clone, Debug, Default)]
struct Draft {
    /// The docsets folder being edited, and the last answer of `edu.docsets`/`edu.docsSetFolder`
    /// (`None` until the pane first asks).
    docsets: String,
    docsets_state: Option<Result<String, String>>,
    path: String,
    query: String,
    /// The entry whose children are listed (`None`: the top level), and the one shown.
    parent: Option<String>,
    shown: Option<String>,
    /// What the list and the page were read for, and the answers.
    listed: Option<(String, String, Option<String>)>,
    list: Option<Result<Value, String>>,
    page_for: Option<(String, String)>,
    page: Option<Result<Value, String>>,
    /// Import Documentation (P5.4).
    import: crate::import_docs::Draft,
}

/// Count of docsets as a status line.
fn docsets_status(v: &Value) -> String {
    // `edu.docsets` lists them, `edu.docsSetFolder` counts them.
    let n = v["docsets"].as_array().map_or_else(|| v["docsets"].as_u64().unwrap_or(0) as usize, Vec::len);
    format!("{n} {}", tl!("docsets found"))
}

/// The Zeal/Dash docsets folder setting: read once, saved on request.
fn docsets_folder(app: &mut SlideApp, ui: &mut Ui, d: &mut Draft) {
    if d.docsets_state.is_none() {
        // Read quietly (not through `app.run`, which puts errors on the status bar): no folder
        // yet is the normal start, said below as a hint.
        d.docsets_state = Some(match app.session.execute("edu.docsets", &json!({})) {
            Ok(v) => {
                d.docsets = s(&v, "setting");
                Ok(docsets_status(&v))
            }
            Err(_) if d.docsets.trim().is_empty() => {
                Ok(tl!("No docsets folder yet: choose Zeal's or Dash's docsets folder and press Save.").to_string())
            }
            Err(e) => Err(e.to_string()),
        });
    }
    Field::new(Word::plain(tl!("Docsets folder"))).show(ui, |ui, _| {
        Row::new().show(ui, |ui, _| {
            TextField::new(Word::plain(tl!("Docsets folder")), Bind::bound(&mut d.docsets)).mono().sizing(Sizing::FillWidth).show(ui);
            crate::browse::button(ui, tl!("Docsets folder"), crate::browse::Pick::Folder, None, &mut d.docsets);
            if Button::new(tl!("Save")).show(ui).clicked() {
                d.docsets_state =
                    Some(app.run("edu.docsSetFolder", json!({"path": d.docsets.trim()})).map(|v| docsets_status(&v)).map_err(|e| e.to_string()));
                // The import section lists the folder's docsets: read them again.
                d.import.choices = None;
            }
        });
    });
    if let Some(state) = &d.docsets_state {
        let line = match state {
            Ok(line) => line.clone(),
            Err(e) => e.clone(),
        };
        Text::new(line).shade(Shade::Muted).show(ui);
    }
}

fn s(v: &Value, key: &str) -> String {
    v.get(key).and_then(Value::as_str).unwrap_or_default().to_string()
}

pub(crate) fn body(app: &mut SlideApp, ui: &mut Ui) {
    let key = egui::Id::unique(ID);
    let mut d = ui.data_mut(|m| m.get_temp_mut_or_default::<Draft>(key).clone());
    crate::import_docs::section(app, ui, &mut d.import);
    crate::fields::section(ui, tl!("Docsets"), "edu.docs.docsets", true, |ui| docsets_folder(app, ui, &mut d));
    crate::fields::section(ui, tl!("Browse a Documentation Bundle"), "edu.docs.bundle", false, |ui| bundle(app, ui, &mut d));
    ui.data_mut(|m| m.insert_temp(key, d));
}

/// A documentation bundle's entries: browse, search, read a page (P5.1).
fn bundle(app: &mut SlideApp, ui: &mut Ui, d: &mut Draft) {
    Field::new(Word::plain(tl!("Documentation folder"))).show(ui, |ui, _| {
        Row::new().show(ui, |ui, _| {
            TextField::new(Word::plain(tl!("Documentation folder")), Bind::bound(&mut d.path)).mono().sizing(Sizing::FillWidth).show(ui);
            crate::browse::button(ui, tl!("Documentation folder"), crate::browse::Pick::Folder, None, &mut d.path);
        });
    });
    Field::new(Word::plain(tl!("Search"))).show(ui, |ui, _| {
        TextField::search(Word::plain(tl!("Search")), Bind::bound(&mut d.query)).sizing(Sizing::FillWidth).show(ui);
    });
    let path = d.path.trim().to_string();
    if path.is_empty() {
        Text::new(tl!("Give the folder of a documentation bundle (it holds manifest.json).")).shade(Shade::Muted).show(ui);
        return;
    }
    let want = (path.clone(), d.query.trim().to_string(), d.parent.clone());
    if d.listed.as_ref() != Some(&want) {
        d.list = Some(if want.1.is_empty() {
            app.run("edu.docsOpen", json!({"path": path, "parent": d.parent})).map_err(|e| e.to_string())
        } else {
            app.run("edu.docsSearch", json!({"path": path, "query": want.1, "limit": LIST_MAX})).map_err(|e| e.to_string())
        });
        d.listed = Some(want);
    }
    match d.list.clone().unwrap_or(Ok(Value::Null)) {
        Err(e) => {
            Text::new(e).shade(Shade::Muted).show(ui);
        }
        Ok(list) => {
            if d.query.trim().is_empty() {
                let title = if list["library"].as_str().is_some_and(|l| !l.is_empty()) {
                    format!("{} {} · {} {}", s(&list, "library"), s(&list, "library_version"), list["count"], tl!("entries"))
                } else {
                    format!("{} {}", list["count"], tl!("entries"))
                };
                Text::new(title).role(craft::ui::style::TypeRole::SectionCaption).show(ui);
                if let Some(parent) = d.parent.clone() {
                    Row::new().show(ui, |ui, _| {
                        if Button::new(tl!("Up")).show(ui).clicked() {
                            d.parent = None;
                        }
                        Text::new(parent.clone()).show(ui);
                    });
                }
            }
            let items = list.get("children").or_else(|| list.get("results")).and_then(Value::as_array).cloned().unwrap_or_default();
            if items.is_empty() {
                Text::new(tl!("Nothing found.")).shade(Shade::Muted).show(ui);
            }
            for e in items.iter().take(LIST_MAX) {
                let id = s(e, "id");
                let label = format!("{id} — {}", s(e, "summary"));
                if Button::new(label).sizing(Sizing::FillWidth).show(ui).clicked() {
                    d.shown = Some(id.clone());
                    // A module or class opens: its members are listed next.
                    if matches!(s(e, "kind").as_str(), "module" | "class" | "namespace" | "package") {
                        d.parent = Some(id);
                        d.query.clear();
                    }
                }
            }
        }
    }
    if let Some(id) = d.shown.clone() {
        let want = (path.clone(), id.clone());
        if d.page_for.as_ref() != Some(&want) {
            d.page = Some(app.run("edu.docsPage", json!({"path": path, "id": id})).map_err(|e| e.to_string()));
            d.page_for = Some(want);
        }
        match d.page.clone().unwrap_or(Ok(Value::Null)) {
            Err(e) => {
                Text::new(e).shade(Shade::Muted).show(ui);
            }
            Ok(p) => {
                Text::new(id).role(craft::ui::style::TypeRole::SectionCaption).show(ui);
                let mut text = s(&p, "text");
                Field::new(Word::plain(tl!("Page"))).show(ui, |ui, _| {
                    TextField::new(Word::plain(tl!("Page")), Bind::bound(&mut text))
                        .mono()
                        .lines(16)
                        .wraps()
                        .read_only(true)
                        .sizing(Sizing::FillWidth)
                        .show(ui);
                });
            }
        }
    }
}
