// EDU-SEAM(S5): the whole file is a DeckCraft Edu seam (edu/docs/SEAMS.md).
//! UI extensions registered by crates above `ui-egui` (DeckCraft Edu's `edu-ui`).
//!
//! An extension adds task panes (opened with `view.pane {pane: id}`), a ribbon tab after the
//! standard ones, items at the end of the
//! canvas context menu of a selection, a layer drawn over the slide (after the selection handles),
//! a function called once per frame after the editor, and two slide-show hooks: one that may keep
//! a forward or backward move on the current slide (to step through an element's own states), and
//! a layer painted over the shown slide, controls added to the show's control bar, and a
//! function called when the app closes. Each
//! changes the presentation only through commands (`SlideApp::run`), like the built-in panes.
//! Registration happens at start-up, before the first frame.

use std::sync::RwLock;

use craft::behavior::CanvasView;
use craft::menu::ribbon::RibbonRow;
use craft::ui::canvas::CanvasSpace;
use deckcraft_anim::{ShowAction, ShowState};
use deckcraft_model::Presentation;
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

/// A ribbon tab added by an extension, shown after the standard tabs.
pub struct ExtensionTab {
    /// The tab's saved key; built-in tab names win.
    pub id: &'static str,
    /// The tab's caption, an English key for `tl!`.
    pub title: &'static str,
    /// Draws the tab's groups (`RibbonRow::group`).
    pub body: fn(&mut SlideApp, &mut RibbonRow<'_>),
}

/// What one extension adds to the window.
pub struct Extension {
    pub panes: &'static [ExtensionPane],
    pub ribbon_tab: Option<ExtensionTab>,
    /// Items shown at the end of the canvas context menu when shapes are selected.
    pub shape_menu: Option<fn(&mut SlideApp, &mut Ui)>,
    /// Draws over the slide in the editor, after the selection handles; `CanvasSpace::view` maps
    /// slide points to the screen.
    pub canvas: Option<fn(&mut SlideApp, &mut Ui, &CanvasSpace)>,
    /// Called once per frame after the editor and its dialogs, before the commands' requests to
    /// the window (`Session::ui_requests`) are acted on.
    pub frame: Option<fn(&mut SlideApp)>,
    /// Called in each slide-show frame after the input moved the show, before the move is played:
    /// it may put `state` back to `before` and drop `actions` to keep the show where it was.
    pub show_step: Option<fn(&mut ShowStep<'_>)>,
    /// Paints over the slide in the show (`view` maps slide points to the screen).
    pub show_overlay: Option<fn(&mut Ui, &CanvasView, &ShowFrame<'_>)>,
    /// Adds controls at the end of the show's floating control bar.
    pub show_bar: Option<fn(&mut Ui)>,
    /// Called once when the app closes, to end what the extension started (programs).
    pub leave: Option<fn()>,
    /// Adjusts the window's root values each frame (interface theme, density), after the app's own.
    pub root: Option<fn(&mut craft::ui::runtime::env::RootEnv)>,
    /// Draws a section of the Home page (also the start screen), under its heading.
    pub home: Option<fn(&mut SlideApp, &mut Ui)>,
    /// Draws a section of the New page, after its templates (EDU-SEAM(S5): user templates).
    pub new_page: Option<fn(&mut SlideApp, &mut Ui)>,
}

/// A slide-show frame's move, for [`Extension::show_step`].
pub struct ShowStep<'a> {
    pub doc: &'a Presentation,
    pub doc_uid: u64,
    /// The show's position when the frame started.
    pub before: &'a ShowState,
    /// Where the frame's input moved it.
    pub state: &'a mut ShowState,
    pub actions: &'a mut Vec<ShowAction>,
}

/// The slide being shown, for [`Extension::show_overlay`].
pub struct ShowFrame<'a> {
    pub doc: &'a Presentation,
    pub doc_uid: u64,
    pub state: &'a ShowState,
    /// A slide transition is playing (the slide is not in place yet).
    pub transition: bool,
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

/// The extensions' ribbon tabs, in registration order.
pub(crate) fn ribbon_tabs() -> Vec<&'static ExtensionTab> {
    all().into_iter().filter_map(|e| e.ribbon_tab.as_ref()).collect()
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

pub(crate) fn root(root: &mut craft::ui::runtime::env::RootEnv) {
    for f in all().into_iter().filter_map(|e| e.root) {
        f(root);
    }
}

pub(crate) fn show_step(step: &mut ShowStep<'_>) {
    for f in all().into_iter().filter_map(|e| e.show_step) {
        f(step);
    }
}

pub(crate) fn show_overlay(ui: &mut Ui, view: &CanvasView, shown: &ShowFrame<'_>) {
    for f in all().into_iter().filter_map(|e| e.show_overlay) {
        f(ui, view, shown);
    }
}

pub(crate) fn show_bar(ui: &mut Ui) {
    for f in all().into_iter().filter_map(|e| e.show_bar) {
        f(ui);
    }
}

/// Room the extensions' show-bar controls need beyond the bar's own 520 points (none without them).
pub(crate) fn show_bar_room() -> f32 {
    all().into_iter().filter(|e| e.show_bar.is_some()).count() as f32 * 240.0
}

pub(crate) fn leave() {
    for f in all().into_iter().filter_map(|e| e.leave) {
        f();
    }
}

/// The extensions' Home sections; true when one of them opened or brought forward another
/// presentation, so the Home page closes.
pub(crate) fn home(app: &mut SlideApp, ui: &mut Ui) -> bool {
    let before = app.session.active().map(|d| d.uid);
    for f in all().into_iter().filter_map(|e| e.home) {
        f(app, ui);
    }
    app.session.active().map(|d| d.uid) != before
}

/// The extensions' New page sections.
pub(crate) fn new_page(app: &mut SlideApp, ui: &mut Ui) {
    for f in all().into_iter().filter_map(|e| e.new_page) {
        f(app, ui);
    }
}

pub(crate) fn frame(app: &mut SlideApp) {
    for f in all().into_iter().filter_map(|e| e.frame) {
        f(app);
    }
}
