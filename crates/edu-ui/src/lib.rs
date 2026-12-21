//! # edu-ui — DeckCraft Edu in the window
//!
//! ## What it does
//! The desktop and web apps call [`register`] at start-up: it registers every Edu kind and command
//! (`edu_app::register`) and adds Edu's parts of the window through seam S5:
//! - the **Code Block** task pane ([`pane`]), opened from the canvas context menu of a code block
//!   (`view.pane {pane: "edu.code"}`), to edit a block's code and style or insert a new one;
//! - the code field over a code block ([`overlay`]), opened by a double-click or "Edit Code on
//!   Slide", to change the code where it is shown;
//! - the **Markdown Text** and **Diagram** task panes (`md_pane`, `diag_pane`), alike, and the same
//!   on-slide field for their text and source;
//! - the **Tools** pane ([`tools_pane`]): the environments, runners and renderers of `tools.toml`;
//! - the **Documentation** pane ([`docs_pane`]): import a documentation page onto the slide
//!   ([`import_docs`]), browse and search a doc bundle;
//! - the **Edu** ribbon tab ([`tab`]): insert any Edu element, open the panes, check and repair;
//! - running code ([`console`]): live output over the console, program input, Run and Stop;
//! - launch buttons ([`launch`]): their pane, and starting or stopping their program by a click
//!   in the show;
//! - in the slide show, the interactive console ([`repl`], Ctrl+J), and the highlighted ranges of an `interactive` block one at a time ([`show`]);
//! - the redraw of a code block after a resize ([`fit`]: handles, Size and Position…), so it shows
//!   more or fewer lines and columns instead of stretching the picture (D-033).
//!
//! Everything changes the presentation through commands (`edu.insertCode`, `edu.updateCode`), so
//! the pane does nothing the automation interface can't do.
//!
//! ## Libraries used and why
//! - `deckcraft-ui-egui`: `SlideApp` and the extension registry (seam S5).
//! - `craft` (`ui` feature): the same widgets, theme tokens and translation as upstream's panes.
//! - `egui`: the `Ui` the widgets draw into, and its memory for the pane's draft.
//!
//! ## Rust concepts used here
//! - A `static` holding a struct of `fn` pointers and `&'static` slices (`static EXTENSION`) is a
//!   value built at compile time, so the registry can keep a `&'static` reference to it.
//!
//! ## Upstream touch points
//! - `deckcraft_ui_egui::extensions::register_extension` (seam S5); the desktop and web entry
//!   points call [`register`] (seam S6).
//! - `xtask/src/layers.rs` (seam S6): layer L6, after `ui-egui` and `edu-app` in `INTRA_LAYER_ORDER`.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
#![forbid(unsafe_code)]

mod browse;
mod console;
mod convert;
mod diag_pane;
mod docs_pane;
mod fields;
pub mod fit;
mod import_docs;
mod launch;
mod md_pane;
mod overlay;
mod pane;
mod repl;
pub mod show;
mod tab;
mod tools_pane;

use deckcraft_ui_egui::extensions::{Extension, ExtensionPane, ExtensionTab, register_extension};

static EXTENSION: Extension = Extension {
    panes: &[
        ExtensionPane { id: pane::ID, title: "Code Block", body: pane::body },
        ExtensionPane { id: md_pane::ID, title: "Markdown Text", body: md_pane::body },
        ExtensionPane { id: diag_pane::ID, title: "Diagram", body: diag_pane::body },
        ExtensionPane { id: launch::ID, title: "Launch Button", body: launch::body },
        ExtensionPane { id: tools_pane::ID, title: "Tools", body: tools_pane::body },
        ExtensionPane { id: docs_pane::ID, title: "Documentation", body: docs_pane::body },
    ],
    ribbon_tab: Some(ExtensionTab { id: tab::ID, title: "Edu", body: tab::body }),
    shape_menu: Some(shape_menu),
    canvas: Some(canvas),
    frame: Some(frame),
    show_step: Some(show::step),
    show_overlay: Some(show::overlay),
    show_bar: Some(repl::show_bar),
    leave: Some(console::leave),
};

fn shape_menu(app: &mut deckcraft_ui_egui::SlideApp, ui: &mut egui::Ui) {
    overlay::menu(app, ui);
    pane::menu(app, ui);
    md_pane::menu(app, ui);
    diag_pane::menu(app, ui);
    console::menu(app, ui);
    launch::menu(app, ui);
    convert::menu(app, ui);
    import_docs::menu(app, ui);
}

fn canvas(app: &mut deckcraft_ui_egui::SlideApp, ui: &mut egui::Ui, space: &craft::ui::canvas::CanvasSpace) {
    console::canvas(app, ui, space);
    launch::canvas(app, ui, space);
    overlay::canvas(app, ui, space);
}

fn frame(app: &mut deckcraft_ui_egui::SlideApp) {
    overlay::frame(app);
    console::frame(app);
    launch::frame(app);
    tools_pane::frame(app);
    fit::frame(app);
}

/// Make every Edu kind, command and window part known. Call it once, before the app starts.
pub fn register() -> Result<(), &'static str> {
    edu_app::register()?;
    register_extension(&EXTENSION);
    Ok(())
}
