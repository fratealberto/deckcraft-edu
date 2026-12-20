//! # tab — the Edu ribbon tab (F14, D-049)
//!
//! ## What it does
//! The **Edu** tab, after View, puts every Edu action in one place, so an element can be added to
//! any slide, an empty one too:
//! - **Insert**: Code Block and Markdown Text add an empty element in the middle of the slide and
//!   open both the on-slide editor and the element's pane; Diagram clears the selection and opens
//!   the Diagram pane, which inserts after a render (it needs a renderer, see `diag_pane`); Launch
//!   Button opens the Launch Button pane, which asks for the program file first.
//! - **Run**: run the selected code block (or console) with the user's tools, or launch the
//!   selected launch button's program; Stop stops either.
//! - **Panes**: open the Code Block, Markdown Text, Diagram, Launch Button and Tools panes.
//! - **Elements**: check the deck's Edu elements, repair the ones that need it, redraw them all.
//!
//! Every button runs a registered command, so the automation interface can do the same.
//!
//! ## Libraries used and why
//! `craft` ribbon groups and buttons, as upstream's tabs.
//!
//! ## Rust concepts used here
//! - `for (a, b, c) in [(…), (…)]` iterates over an array of tuples by value: a small table of
//!   buttons without a struct.
//!
//! ## Upstream touch points
//! `deckcraft_ui_egui::extensions::ExtensionTab` (seam S5); upstream icons (`Icon`).

use craft::keymap::CommandRef;
use craft::menu::ribbon::{RibbonGroup, RibbonRow};
use craft::ui::buttons::{Arrangement, Button};
use craft::ui::contract::{Props as _, Show as _};
use deckcraft_ui_egui::icons::Icon;
use deckcraft_ui_egui::{SlideApp, tl};
use serde_json::{Value, json};

/// The tab's saved key and caption.
pub(crate) const ID: &str = "Edu";

/// Share of the slide a new code block or Markdown text covers.
const SHARE: (f64, f64) = (0.6, 0.5);

pub(crate) fn body(app: &mut SlideApp, row: &mut RibbonRow<'_>) {
    let has_slide = app.session.active().is_some_and(|d| d.current_slide().is_some());
    row.group(RibbonGroup::new("edu.insert", "Insert", Icon::Plus.id().into()), |ui| {
        for (label, icon, what) in [
            (tl!("Code Block"), Icon::Macros, What::Code),
            (tl!("Markdown Text"), Icon::TextBox, What::Markdown),
            (tl!("Diagram"), Icon::SmartArt, What::Diagram),
            (tl!("Launch Button"), Icon::Play, What::Launch),
        ] {
            if Button::new(label).icon(icon.id()).arrangement(Arrangement::Stacked).enabled(has_slide).show(ui).clicked() {
                insert(app, what);
            }
        }
    });
    row.group(RibbonGroup::new("edu.run", "Run", Icon::Play.id().into()), |ui| {
        if Button::new(tl!("Run Code"))
            .icon(Icon::Play.id())
            .arrangement(Arrangement::Stacked)
            .enabled(crate::console::can_run(app) || crate::launch::selected_running(app) == Some(false))
            .show(ui)
            .clicked()
        {
            if crate::launch::selected(app).is_some() { crate::launch::launch_selected(app) } else { crate::console::run_selected(app) }
        }
        if Button::new(tl!("Stop"))
            .icon(Icon::Stop.id())
            .arrangement(Arrangement::Stacked)
            .enabled(crate::console::can_stop(app) || crate::launch::selected_running(app) == Some(true))
            .show(ui)
            .clicked()
        {
            if crate::launch::selected(app).is_some() { crate::launch::stop_selected(app) } else { crate::console::stop_selected(app) }
        }
    });
    row.group(RibbonGroup::new("edu.panes", "Panes", Icon::SelectionPane.id().into()), |ui| {
        for (label, pane) in [
            (tl!("Code Block Pane"), crate::pane::ID),
            (tl!("Markdown Pane"), crate::md_pane::ID),
            (tl!("Diagram Pane"), crate::diag_pane::ID),
            (tl!("Launch Pane"), crate::launch::ID),
            (tl!("Tools Pane"), crate::tools_pane::ID),
            (tl!("Documentation Pane"), crate::docs_pane::ID),
        ] {
            Button::command(CommandRef::with_params("view.pane", json!({"pane": pane}))).label(label).icon(Icon::SelectionPane.id()).show(ui);
        }
    });
    row.group(RibbonGroup::new("edu.elements", "Elements", Icon::Check.id().into()), |ui| {
        if Button::new(tl!("Check")).icon(Icon::Check.id()).show(ui).clicked() {
            check(app);
        }
        if Button::new(tl!("Repair")).icon(Icon::ResetPicture.id()).show(ui).clicked() {
            report(app, "edu.refresh", "repaired", tl!("Edu elements repaired:"));
        }
        if Button::new(tl!("Redraw All")).icon(Icon::Palette.id()).show(ui).clicked() {
            report(app, "edu.redraw", "redrawn", tl!("Edu elements redrawn:"));
        }
    });
}

#[derive(Clone, Copy)]
enum What {
    Code,
    Markdown,
    Diagram,
    Launch,
}

fn insert(app: &mut SlideApp, what: What) {
    let (command, pane) = match what {
        What::Code => ("edu.insertCode", crate::pane::ID),
        What::Markdown => ("edu.insertMarkdown", crate::md_pane::ID),
        // These panes insert when nothing is selected.
        What::Diagram | What::Launch => {
            let pane = if matches!(what, What::Diagram) { crate::diag_pane::ID } else { crate::launch::ID };
            run(app, "edit.deselect", json!({}));
            run(app, "view.pane", json!({"pane": pane}));
            return;
        }
    };
    let Some(size) = app.session.active().map(|d| d.doc.slide_size) else { return };
    let (w, h) = (size.width * SHARE.0, size.height * SHARE.1);
    let rect = [(size.width - w) / 2.0, (size.height - h) / 2.0, w, h];
    if run(app, command, json!({"text": "", "rect": rect})).is_some() {
        run(app, "view.pane", json!({"pane": pane}));
        crate::overlay::open(app);
    }
}

/// Run `command`; a failure goes to the status line.
fn run(app: &mut SlideApp, command: &str, params: Value) -> Option<Value> {
    app.run(command, params).map_err(|e| app.set_status(e)).ok()
}

fn check(app: &mut SlideApp) {
    let Some(r) = run(app, "edu.check", json!({})) else { return };
    let (all, broken) = (r["elements"].as_u64().unwrap_or(0), r["repairable"].as_u64().unwrap_or(0));
    app.set_status(format!("{} {all} · {} {broken}", tl!("Edu elements:"), tl!("to repair:")));
}

fn report(app: &mut SlideApp, command: &str, key: &str, label: &str) {
    if let Some(r) = run(app, command, json!({})) {
        let n = r[key].as_array().map_or(0, Vec::len);
        app.set_status(format!("{label} {n}"));
    }
}
