//! # tabs — the Edu panes as tabs of one pane (F14b, D-065)
//!
//! ## What it does
//! Upstream shows one task pane at a time. Each Edu pane id (`edu.code`, `edu.markdown`…) is still
//! registered, but every one draws the same tab row on top (the [`TABS`]) and then its own body;
//! picking a tab runs `view.pane` with that tab's id, so the pane stays open and only its content
//! changes. All of them share the title "Edu" and upstream's pane width.
//!
//! [`frame`] makes the open Edu pane follow the selection: when the selection becomes one Edu
//! element whose tab differs, that tab comes forward (once per selection change, so the user can
//! still pick another tab by hand). A double-click on an Edu element opens the pane on its tab
//! (see `overlay::frame`).
//!
//! ## Libraries used and why
//! - `craft::ui` `Segmented`: the control upstream's Format pane uses for its tabs, in a compact
//!   `Bar` so the seven tabs keep one line.
//!
//! ## Rust concepts
//! - A `fn` item per pane id: [`ExtensionPane::body`] is a plain function pointer (`fn(…)`), which
//!   cannot capture which pane it draws, so a small wrapper per tab passes its id.
//!
//! ## Upstream touch points
//! `app.ui.pane` (the open pane id), `view.pane`, `ExtensionPane` (S5).
//!
//! [`ExtensionPane::body`]: deckcraft_ui_egui::extensions::ExtensionPane

use std::sync::Mutex;

use craft::i18n::Word;
use craft::ui::bars::{Bar, BarKind};
use craft::ui::choice::Segmented;
use craft::ui::contract::{Bind, Entry, Show as _, ShowContainer as _};
use craft::ui::primitives::IconSpec;
use deckcraft_engine::model::ShapeId;
use deckcraft_ui_egui::extensions::ExtensionPane;
use deckcraft_ui_egui::icons::Icon;
use deckcraft_ui_egui::{SlideApp, tl};
use egui::Ui;
use serde_json::json;

/// The tabs, in order: pane id, icon, label.
const TABS: [(&str, Icon, &str); 7] = [
    (crate::pane::ID, Icon::Macros, "Code"),
    (crate::console_pane::ID, Icon::Play, "Console"),
    (crate::md_pane::ID, Icon::TextBox, "Markdown"),
    (crate::diag_pane::ID, Icon::SmartArt, "Diagram"),
    (crate::launch::ID, Icon::Action, "Launch"),
    (crate::docs_pane::ID, Icon::Thesaurus, "Docs"),
    (crate::tools_pane::ID, Icon::Settings, "Tools"),
];

/// The title every Edu tab shares in the pane's title bar.
const TITLE: &str = "Edu";

/// The Edu panes, for the extension's `panes`.
pub(crate) const PANES: &[ExtensionPane] = &[
    ExtensionPane { id: crate::pane::ID, title: TITLE, body: code },
    ExtensionPane { id: crate::console_pane::ID, title: TITLE, body: console },
    ExtensionPane { id: crate::md_pane::ID, title: TITLE, body: markdown },
    ExtensionPane { id: crate::diag_pane::ID, title: TITLE, body: diagram },
    ExtensionPane { id: crate::launch::ID, title: TITLE, body: launch },
    ExtensionPane { id: crate::docs_pane::ID, title: TITLE, body: docs },
    ExtensionPane { id: crate::tools_pane::ID, title: TITLE, body: tools },
    // The course's presentations: a pane of its own, not an element's tab.
    ExtensionPane { id: crate::library_pane::ID, title: "Lessons", body: crate::library_pane::body },
];

fn code(app: &mut SlideApp, ui: &mut Ui) {
    row(app, ui, crate::pane::ID);
    crate::pane::body(app, ui);
}

fn console(app: &mut SlideApp, ui: &mut Ui) {
    row(app, ui, crate::console_pane::ID);
    crate::console_pane::body(app, ui);
}

fn markdown(app: &mut SlideApp, ui: &mut Ui) {
    row(app, ui, crate::md_pane::ID);
    crate::md_pane::body(app, ui);
}

fn diagram(app: &mut SlideApp, ui: &mut Ui) {
    row(app, ui, crate::diag_pane::ID);
    crate::diag_pane::body(app, ui);
}

fn launch(app: &mut SlideApp, ui: &mut Ui) {
    row(app, ui, crate::launch::ID);
    crate::launch::body(app, ui);
}

fn docs(app: &mut SlideApp, ui: &mut Ui) {
    row(app, ui, crate::docs_pane::ID);
    crate::docs_pane::body(app, ui);
}

fn tools(app: &mut SlideApp, ui: &mut Ui) {
    row(app, ui, crate::tools_pane::ID);
    crate::tools_pane::body(app, ui);
}

/// The tab row; picking another tab shows its pane.
fn row(app: &mut SlideApp, ui: &mut Ui, current: &'static str) {
    let entries: Vec<Entry<&'static str>> =
        TABS.iter().map(|(id, icon, label)| Entry::new(*id, Word::plain(tl!(*label))).icon(IconSpec::svg(icon.id()))).collect();
    // In a compact bar the segments keep one line and take the compact size, so the seven tabs
    // fit the pane's width (UX18b).
    let mut picked = None;
    Bar::new(Word::plain(tl!("Edu panes")), BarKind::Tool).compact().show(ui, |ui, _| {
        picked = Segmented::new(Word::plain(tl!("Edu panes")), Bind::given(current), &entries).show(ui).events.committed().copied();
    });
    if let Some(id) = picked.filter(|id| *id != current) {
        show(app, id);
    }
    ui.add_space(ui.spacing().item_spacing.y);
    crate::labels::field(app, ui);
}

fn show(app: &mut SlideApp, id: &str) {
    if let Err(e) = app.run("view.pane", json!({"pane": id})) {
        app.set_status(e);
    }
}

/// The tab of an Edu element kind (`None`: no tab handles it).
pub(crate) fn tab_of(kind: &str) -> Option<&'static str> {
    Some(match kind {
        edu_code::kind::KIND => crate::pane::ID,
        edu_markdown::kind::KIND => crate::md_pane::ID,
        edu_markdown::kind::DOCS_KIND => crate::docs_pane::ID,
        edu_diagram::kind::KIND => crate::diag_pane::ID,
        edu_console::launch::KIND => crate::launch::ID,
        edu_console::kind::KIND => crate::console_pane::ID,
        _ => return None,
    })
}

/// The tab of the one selected shape, when it is an Edu element with a tab.
pub(crate) fn selected_tab(app: &SlideApp) -> Option<(ShapeId, &'static str)> {
    let d = app.session.active()?;
    let [shape] = d.selected_shapes()[..] else { return None };
    let kind = edu_core::element::read(shape).ok()??.kind;
    Some((shape.id, tab_of(&kind)?))
}

/// Open the Edu pane on the tab of the selected element (a double-click); false when the
/// selection is not an Edu element with a tab.
pub(crate) fn open_selected(app: &mut SlideApp) -> bool {
    let Some((_, tab)) = selected_tab(app) else { return false };
    if app.ui.pane.as_deref() != Some(tab) {
        show(app, tab);
    }
    true
}

/// The selection the pane last followed.
static FOLLOWED: Mutex<Option<ShapeId>> = Mutex::new(None);

/// While an Edu tab is open, a newly selected Edu element brings its own tab forward.
pub(crate) fn frame(app: &mut SlideApp) {
    let selected = selected_tab(app);
    let mut followed = FOLLOWED.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let now = selected.map(|(id, _)| id);
    if *followed == now {
        return;
    }
    *followed = now;
    drop(followed);
    let open = app.ui.pane.as_deref().is_some_and(|p| TABS.iter().any(|(id, ..)| *id == p));
    if let Some((_, tab)) = selected.filter(|(_, tab)| open && app.ui.pane.as_deref() != Some(*tab)) {
        show(app, tab);
    }
}
