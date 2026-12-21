//! # convert — "Convert to …" items in a shape's context menu (UX7)
//!
//! ## What it does
//! With one text box, Markdown text or code block selected, the context menu offers the other two
//! kinds; a pick runs `edu.convert` (same place and text, one undo step).
//!
//! ## Libraries used and why
//! `craft` `MenuItem`, as the other Edu menu items.
//!
//! ## Rust concepts used here
//! - An array of `(kind, label)` filtered by `!=` lists only the kinds the shape is not.
//!
//! ## Upstream touch points
//! `SlideApp::run`, the selection of the active document.

use craft::i18n::Word;
use craft::ui::contract::Show as _;
use craft::ui::menu::MenuItem;
use deckcraft_ui_egui::{SlideApp, tl};
use edu_core::element;
use egui::Ui;
use serde_json::json;

/// The one selected shape and what it can be converted from: `code`, `markdown` or `text`.
fn selected(app: &SlideApp) -> Option<(u32, &'static str)> {
    let d = app.session.active()?;
    let [id] = d.selection.shapes.as_slice() else { return None };
    let shape = d.current_slide()?.shapes.iter().find(|x| x.id == *id)?;
    let kind = match element::read(shape).ok()? {
        Some(e) if e.kind == edu_code::kind::KIND => "code",
        Some(e) if e.kind == edu_markdown::kind::KIND => "markdown",
        Some(_) => return None,
        None if shape.text.is_some() => "text",
        None => return None,
    };
    Some((id.0, kind))
}

pub(crate) fn menu(app: &mut SlideApp, ui: &mut Ui) {
    let Some((id, from)) = selected(app) else { return };
    for (to, label) in [("code", tl!("Convert to Code Block")), ("markdown", tl!("Convert to Markdown Text")), ("text", tl!("Convert to Text Box"))] {
        if to != from && MenuItem::new(Word::plain(label)).show(ui).response.clicked() {
            if let Err(e) = app.run("edu.convert", json!({"id": id, "to": to})) {
                app.set_status(e);
            }
            ui.close();
        }
    }
}
