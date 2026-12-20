// EDU-SEAM(S5): the whole file is a DeckCraft Edu seam (edu/docs/SEAMS.md).
//! UI extensions registered by crates above `ui-egui` (DeckCraft Edu's `edu-ui`).
//!
//! An extension adds task panes (opened with `view.pane {pane: id}`), items at the end of the
//! canvas context menu of a selection, a layer drawn over the slide (after the selection handles)
//! and a function called once per frame after the editor. Each
//! changes the presentation only through commands (`SlideApp::run`), like the built-in panes.
//! Registration happens at start-up, before the first frame.

use std::sync::RwLock;

use craft::ui::canvas::CanvasSpace;
use egui::Ui;

use crate::SlideApp;

/// A task pane added by an extension.
pub struct ExtensionPane {
    /// The `view.pane` id; built-in ids win.
    pub id: &'static str,
    /// The pane's title, an English key for `tl!`.
    pub title: &'static str,
    pub body: fn(&mut SlideApp, &mut Ui),
}

/// What one extension adds to the window.
pub struct Extension {
    pub panes: &'static [ExtensionPane],
    /// Items shown at the end of the canvas context menu when shapes are selected.
    pub shape_menu: Option<fn(&mut SlideApp, &mut Ui)>,
    /// Draws over the slide in the editor, after the selection handles; `CanvasSpace::view` maps
    /// slide points to the screen.
    pub canvas: Option<fn(&mut SlideApp, &mut Ui, &CanvasSpace)>,
    /// Called once per frame after the editor and its dialogs, before the commands' requests to
    /// the window (`Session::ui_requests`) are acted on.
    pub frame: Option<fn(&mut SlideApp)>,
}

static EXTENSIONS: RwLock<Vec<&'static Extension>> = RwLock::new(Vec::new());

/// Add `extension` to every window. Call it before the app starts.
pub fn register_extension(extension: &'static Extension) {
    EXTENSIONS.write().unwrap_or_else(std::sync::PoisonError::into_inner).push(extension);
}

fn all() -> Vec<&'static Extension> {
    EXTENSIONS.read().unwrap_or_else(std::sync::PoisonError::into_inner).clone()
}

/// The extension pane with id `id`.
pub(crate) fn pane(id: &str) -> Option<&'static ExtensionPane> {
    all().into_iter().flat_map(|e| e.panes.iter()).find(|p| p.id == id)
}

pub(crate) fn shape_menu(app: &mut SlideApp, ui: &mut Ui) {
    for f in all().into_iter().filter_map(|e| e.shape_menu) {
        f(app, ui);
    }
}

pub(crate) fn canvas(app: &mut SlideApp, ui: &mut Ui, space: &CanvasSpace) {
    for f in all().into_iter().filter_map(|e| e.canvas) {
        f(app, ui, space);
    }
}

pub(crate) fn frame(app: &mut SlideApp) {
    for f in all().into_iter().filter_map(|e| e.frame) {
        f(app);
    }
}
