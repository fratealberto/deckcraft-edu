//! # tab — the Edu ribbon tab (F14, D-049)
//!
//! ## What it does
//! The **Edu** tab, after View, puts every Edu action in one place, so an element can be added to
//! any slide, an empty one too:
//! Buttons are large (icon over label), as upstream's tabs; craft's ribbon shrinks a group to
//! compact and then to one collapsed button only when the window is too narrow (author's request
//! 2026-12-21, replacing the icon-only buttons of D-059). The panes are one **Panes** menu.
//! - **Insert**: Code Block and Markdown Text add an empty element in the middle of the slide and
//!   open both the on-slide editor and the element's pane; Diagram clears the selection and opens
//!   the Diagram pane, which inserts after a render (it needs a renderer, see `diag_pane`); Launch
//!   Button opens the Launch Button pane, which asks for the program file first.
//! - **Run**: run the selected code block (or console) with the user's tools, or launch the
//!   selected launch button's program; Stop stops either.
//! - **Panes**: a menu that opens the Code Block, Markdown Text, Diagram, Launch Button, Tools and
//!   Documentation panes.
//! - **Import/Export**: a menu of what comes in and goes out (`crate::import_export`).
//! - **Settings**: a gear menu with the Tools pane, the interface theme and density, and the
//!   element checks: check the deck's Edu elements, repair the ones that need it, redraw them all,
//!   label them (UX27, D-076).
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

use craft::i18n::Word;
use craft::keymap::CommandRef;
use craft::menu::ribbon::{RibbonGroup, RibbonRow};
use craft::ui::buttons::{Arrangement, Button};
use craft::ui::contract::{PopupKind, Props as _, Show as _, ShowContainer as _, Trigger};
use craft::ui::controls::disclosure::DisclosureGlyph;
use craft::ui::menu::{Menu, MenuItem};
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
            (tl!("Launch Button"), Icon::Action, What::Launch),
        ] {
            if big_button(ui, icon, label, label, has_slide) {
                insert(app, what);
            }
        }
        // A documentation page is chosen in the Documentation pane first (source, symbol, sections).
        if big_button(ui, Icon::Thesaurus, tl!("Documentation"), tl!("Import a documentation page (Documentation pane)"), has_slide) {
            run(app, "view.pane", json!({"pane": crate::docs_pane::ID}));
        }
    });
    row.group(RibbonGroup::new("edu.run", "Run", Icon::Play.id().into()), |ui| {
        let can_run = crate::console::can_run(app) || crate::launch::selected_running(app) == Some(false);
        if big_button(ui, Icon::Play, tl!("Run Code"), tl!("Run Code"), can_run) {
            if crate::launch::selected(app).is_some() { crate::launch::launch_selected(app) } else { crate::console::run_selected(app) }
        }
        let can_stop = crate::console::can_stop(app) || crate::launch::selected_running(app) == Some(true);
        if big_button(ui, Icon::Stop, tl!("Stop"), tl!("Stop"), can_stop) {
            if crate::launch::selected(app).is_some() { crate::launch::stop_selected(app) } else { crate::console::stop_selected(app) }
        }
        let has_block = crate::console::selected_block(app).is_some();
        if big_button(ui, Icon::Picture, tl!("Figure"), tl!("Insert Figure: an empty picture the selected code block's next run fills"), has_block) {
            crate::console::insert_figure(app);
        }
    });
    row.group(RibbonGroup::new("edu.panes", "Panes", Icon::SelectionPane.id().into()), |ui| {
        let opener = Button::new(tl!("Panes"))
            .icon(Icon::SelectionPane.id())
            .arrangement(Arrangement::Stacked)
            .trailing_icon(DisclosureGlyph::menu_button())
            .popup(PopupKind::Menu)
            .tooltip(tl!("Open an Edu pane"))
            .show(ui);
        Menu::new(tl!("Panes")).opened_by(&opener.response, Trigger::Click).show(ui, |ui, cx| {
            for (label, pane) in [
                (tl!("Code Block Pane"), crate::pane::ID),
                (tl!("Markdown Pane"), crate::md_pane::ID),
                (tl!("Diagram Pane"), crate::diag_pane::ID),
                (tl!("Launch Pane"), crate::launch::ID),
                (tl!("Tools Pane"), crate::tools_pane::ID),
                (tl!("Documentation Pane"), crate::docs_pane::ID),
                (tl!("Lessons Pane"), crate::library_pane::ID),
            ] {
                if MenuItem::command(CommandRef::with_params("view.pane", json!({"pane": pane}))).label(label).show(ui).ran {
                    cx.request_close();
                }
            }
        });
    });
    row.group(RibbonGroup::new("edu.course", "Course", Icon::OpenFolder.id().into()), |ui| {
        if big_button(ui, Icon::OpenFolder, tl!("Lessons"), tl!("The course's presentations: find a lesson or a slide and go there"), true) {
            let _ = app.run("view.pane", json!({"pane": crate::library_pane::ID}));
        }
    });
    row.group(RibbonGroup::new("edu.io", "Import/Export", Icon::Export.id().into()), |ui| {
        crate::import_export::menu(app, ui);
    });
    row.group(RibbonGroup::new("edu.settings", "Settings", Icon::Settings.id().into()), |ui| {
        settings(app, ui);
    });
}

/// The gear menu: the Tools pane, the look, and the element checks.
fn settings(app: &mut SlideApp, ui: &mut egui::Ui) {
    let has_doc = app.session.active().is_some();
    let opener = Button::new(tl!("Settings"))
        .icon(Icon::Settings.id())
        .arrangement(Arrangement::Stacked)
        .trailing_icon(DisclosureGlyph::menu_button())
        .popup(PopupKind::Menu)
        .tooltip(tl!("Tools, interface theme and density, and checks of the Edu elements"))
        .show(ui);
    Menu::new(tl!("Settings")).opened_by(&opener.response, Trigger::Click).show(ui, |ui, cx| {
        if MenuItem::command(CommandRef::with_params("view.pane", json!({"pane": crate::tools_pane::ID}))).label(tl!("Tools Pane")).show(ui).ran {
            cx.request_close();
        }
        crate::look_ui::submenus(app, ui);
        MenuItem::heading(tl!("Edu Elements")).show(ui);
        let rows: [(&'static str, &'static str, Option<(&str, &str, &'static str)>); 4] = [
            (tl!("Check"), tl!("Check Edu Elements"), None),
            (tl!("Repair"), tl!("Repair Edu Elements"), Some(("edu.refresh", "repaired", tl!("Edu elements repaired:")))),
            (tl!("Redraw All"), tl!("Redraw All Edu Elements"), Some(("edu.redraw", "redrawn", tl!("Edu elements redrawn:")))),
            (
                tl!("Label All"),
                tl!("Give Edu elements with automatic names a label (code#1, md#1…)"),
                Some(("edu.labelElements", "labelled", tl!("Edu elements labelled:"))),
            ),
        ];
        for (label, tip, command) in rows {
            if MenuItem::new(Word::plain(label)).tooltip(tip).enabled(has_doc).show(ui).response.clicked() {
                match command {
                    None => check(app),
                    Some((command, key, done)) => report(app, command, key, done),
                }
                cx.request_close();
            }
        }
    });
}

/// A large ribbon button: `icon` over `label`, with `tip` as its tooltip. Whether it was clicked.
fn big_button(ui: &mut egui::Ui, icon: Icon, label: &'static str, tip: &'static str, enabled: bool) -> bool {
    Button::new(label).icon(icon.id()).arrangement(Arrangement::Stacked).tooltip(tip).enabled(enabled).show(ui).clicked()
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
