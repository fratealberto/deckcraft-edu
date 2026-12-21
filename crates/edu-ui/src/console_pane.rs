//! # console_pane — the Console tab (F14c, UX16)
//!
//! ## What it does
//! For the selected console: which code block of the slide it runs (**Runs**, by label); a change
//! is `edu.updateConsole` (one undo step). The runner and environment are the block's (Code tab),
//! which win over the console's. Without a console selected it says how one is made.
//!
//! ## Upstream touch points
//! None beyond `SlideApp::run`.

use craft::i18n::Word;
use craft::ui::contract::{Entry, Show as _, ShowContainer as _};
use craft::ui::display::{Shade, Text};
use craft::ui::form::FieldGroup;
use deckcraft_ui_egui::{SlideApp, tl};
use edu_core::element;
use egui::Ui;
use serde_json::{Value, json};

/// The pane's `view.pane` id.
pub(crate) const ID: &str = "edu.console";

/// The one selected console: id and payload.
fn selected(app: &SlideApp) -> Option<(u32, Value)> {
    let d = app.session.active()?;
    let [shape] = d.selected_shapes()[..] else { return None };
    let e = element::read(shape).ok()??;
    (e.kind == edu_console::kind::KIND).then_some((shape.id.0, e.data))
}

pub(crate) fn body(app: &mut SlideApp, ui: &mut Ui) {
    let Some((id, data)) = selected(app) else {
        Text::new(Word::plain(tl!(
            "No console is selected. A console shows the output of a code block: select a block and press Run Code (Edu tab); the console appears beside it."
        )))
        .shade(Shade::Muted)
        .show(ui);
        return;
    };
    let blocks = crate::labels::blocks(app);
    let mut source = data["source"].as_u64().map(|s| s.to_string()).unwrap_or_default();
    let before = source.clone();
    crate::fields::section(ui, tl!("Console"), "edu.console.form", true, |ui| {
        FieldGroup::new(Word::plain(tl!("Console"))).show(ui, |ui, _| {
            let mut entries: Vec<Entry<String>> = blocks.iter().map(|(b, name)| Entry::new(b.to_string(), name.clone())).collect();
            if !blocks.iter().any(|(b, _)| b.to_string() == source) {
                entries.insert(0, Entry::new(source.clone(), tl!("A block not on this slide")));
            }
            crate::pane::select(ui, tl!("Runs"), &mut source, &entries);
        });
    });
    if source != before
        && let Ok(block) = source.parse::<u32>()
        && let Err(e) = app.run("edu.updateConsole", json!({"id": id, "source": block}))
    {
        app.set_status(e);
    }
    Text::new(Word::plain(tl!("Its runner and environment are the code block's (Code tab)."))).shade(Shade::Muted).show(ui);
    Text::new(Word::plain(tl!("Run Code on the block (Edu tab) writes its output here."))).shade(Shade::Muted).show(ui);
}
