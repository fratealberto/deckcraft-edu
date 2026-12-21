//! # overlay — edit a code block's code, a Markdown text or a diagram's source on the slide
//!
//! ## What it does
//! A double-click on a code block, a Markdown text or a diagram (or "Edit on Slide" in its context
//! menu) opens a multi-line field over it, coloured with the block's language (Markdown for a
//! Markdown text). As when editing a text box, **Esc** or a click elsewhere leaves the field and
//! applies the text through `edu.updateCode`, `edu.updateMarkdown` or `edu.updateDiagram` (which
//! renders the diagram again), as one undo step, so **Undo** puts
//! the old text back. Enter breaks the line. Style and file settings stay in the element's pane.
//!
//! Tab moves the focus instead of inserting a tab, in this field and in the Edu panes' code,
//! Markdown and diagram fields: with craft-libs' `tab_inserts`, a multi-line field keeps Tab but
//! no longer keeps the arrow keys (`text_adapter::keys_of` keeps one `KeepKeys`), so the caret could
//! not move (UX1). Arrows matter more; Reindent and spaces indent.
//!
//! Ctrl+Enter (Cmd+Enter) is not used to apply: the window's shortcut for "Play from Current
//! Slide" is dispatched before the field sees the key (craft-libs: a multi-line field does not
//! claim its submit chord), so it would also start the show.
//!
//! A double-click on any other picture opens the Format pane: the engine asks the window for it
//! (`UiRequest::Pane`), and [`frame`] turns that request into the code field when the picture is
//! a code block.
//!
//! ## Libraries used and why
//! `craft`'s `TextField` (mono, multi-line, `color_ranges`), the field upstream's script editors
//! use, so caret, selection, IME, undo inside the field and screen readers work as elsewhere.
//! Colours are theme inks (`RangeInk`), not the block's palette: the field follows the window's
//! theme and contrast, the slide keeps its own.
//!
//! ## Rust concepts used here
//! - `static EDITING: Mutex<Option<Editing>>`: the hooks are plain `fn`s with no state of their
//!   own, so the open field lives in a global guarded by a lock. `Mutex::new` is `const`, so the
//!   static needs no lazy initialisation.
//! - `move |text| …` makes the colouring closure own its copy of the language, as the field keeps
//!   the closure beyond this function (`'static`).
//!
//! ## Upstream touch points
//! - Seam S5: `Extension::canvas` (drawn after the selection handles) and `Extension::frame`.
//! - `Session::ui_requests` (public) and `cmd::xfrm_of` (the block's place on the slide).

use std::sync::{Mutex, MutexGuard, PoisonError};

use craft::behavior::kurbo::Point;
use craft::i18n::Word;
use craft::ui::canvas::CanvasSpace;
use craft::ui::contract::{Bind, Props as _, Show as _};
use craft::ui::menu::MenuItem;
use craft::ui::primitives::{ColorRange, RangeInk};
use craft::ui::runtime::focus::FocusRequest;
use craft::ui::text::TextField;
use deckcraft_engine::UiRequest;
use deckcraft_engine::model::ShapeId;
use deckcraft_ui_egui::{SlideApp, tl};
use edu_code::highlight::{self, Class};
use serde_json::json;

/// The field open over an element.
#[derive(Clone, Debug)]
struct Editing {
    /// The command that applies the text, and its text parameter.
    command: &'static str,
    param: &'static str,
    /// The document and block edited.
    uid: u64,
    id: u32,
    /// The block's code when the field opened, and the code being typed.
    original: String,
    text: String,
    language: String,
    /// The field has been shown (and took the focus) once.
    shown: bool,
}

static EDITING: Mutex<Option<Editing>> = Mutex::new(None);

fn editing() -> MutexGuard<'static, Option<Editing>> {
    EDITING.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What the field edits: the element, its text and language, the update command and its text parameter.
struct Target {
    id: u32,
    text: String,
    language: String,
    command: &'static str,
    param: &'static str,
}

/// The selected element's target, when one is selected alone.
fn target(app: &SlideApp) -> Option<Target> {
    if let Some((id, data)) = crate::pane::selected(app) {
        return Some(Target { id, text: data.text, language: data.language, command: "edu.updateCode", param: "text" });
    }
    if let Some((id, data)) = crate::diag_pane::selected(app) {
        return Some(Target { id, text: data.source, language: data.language, command: "edu.updateDiagram", param: "source" });
    }
    let (id, data) = crate::md_pane::selected(app)?;
    Some(Target { id, text: data.text, language: "markdown".into(), command: "edu.updateMarkdown", param: "text" })
}

/// Open the field over the selected element, if one is selected alone.
pub(crate) fn open(app: &SlideApp) -> bool {
    let (Some(Target { id, text, language, command, param }), Some(uid)) = (target(app), app.session.active().map(|d| d.uid)) else { return false };
    *editing() = Some(Editing { command, param, uid, id, original: text.clone(), text, language, shown: false });
    true
}

pub(crate) fn menu(app: &mut SlideApp, ui: &mut egui::Ui) {
    if target(app).is_some() && MenuItem::new(Word::plain(tl!("Edit on Slide"))).show(ui).response.clicked() {
        open(app);
        ui.close();
    }
}

/// A double-click on an Edu element opens the Edu pane on its tab instead of the Format pane, and
/// a code block, Markdown text or diagram is also edited on the slide.
pub(crate) fn frame(app: &mut SlideApp) {
    let format = |r: &UiRequest| matches!(r, UiRequest::Pane { id } if id == "format");
    if !app.session.ui_requests.iter().any(format) {
        return;
    }
    let edits = open(app);
    if crate::tabs::open_selected(app) || edits {
        app.session.ui_requests.retain(|r| !format(r));
    }
}

pub(crate) fn canvas(app: &mut SlideApp, ui: &mut egui::Ui, space: &CanvasSpace) {
    let Some(mut e) = editing().clone() else { return };
    let Some(rect) = block_rect(app, &e, space) else {
        // A click elsewhere changes the selection before the field reports losing the focus:
        // apply what was typed if the block is still there, then close.
        *editing() = None;
        if app.session.active().is_some_and(|d| d.uid == e.uid && d.shape(ShapeId(e.id)).is_some()) {
            apply(app, &e);
        }
        return;
    };
    let language = e.language.clone();
    let lines = e.text.lines().count().clamp(2, 60);
    let label = match e.command {
        "edu.updateCode" => tl!("Code on Slide"),
        "edu.updateDiagram" => tl!("Diagram Source on Slide"),
        _ => tl!("Markdown on Slide"),
    };
    let mut field = TextField::new(Word::plain(label), Bind::bound(&mut e.text))
        .mono()
        .lines(lines)
        .keeps_on_escape()
        .color_ranges(move |text| inks(text, &language))
        .id(egui::Id::unique(("edu.code.overlay", e.uid, e.id)));
    if !e.shown {
        field = field.request_focus(FocusRequest::Take);
    }
    let out = field.show_at(ui, rect);
    e.shown = true;
    if out.escaped || out.text_lost_focus {
        *editing() = None;
        apply(app, &e);
    } else {
        *editing() = Some(e);
    }
}

/// Send the typed text to the element, when it changed.
fn apply(app: &mut SlideApp, e: &Editing) {
    if e.text == e.original {
        return;
    }
    match app.run(e.command, json!({"id": e.id, e.param: e.text})) {
        // Formulas shown as source: say so (D-047).
        Ok(r) => crate::md_pane::warn_formulas(app, &r),
        Err(err) => app.set_status(err),
    }
}

/// The element's box on the screen, at least big enough to type in; `None` when it is not
/// the one selected shape of the active document.
fn block_rect(app: &SlideApp, e: &Editing, space: &CanvasSpace) -> Option<egui::Rect> {
    let d = app.session.active().filter(|d| d.uid == e.uid)?;
    let id = ShapeId(e.id);
    if d.selection.shapes != [id] {
        return None;
    }
    let shape = d.shape(id)?;
    let x = deckcraft_engine::cmd::xfrm_of(&d.doc, &d.selection, shape);
    let a = x.affine();
    let corners = [(0.0, 0.0), (x.w, 0.0), (0.0, x.h), (x.w, x.h)].map(|(px, py)| space.view.to_screen(a * Point::new(px, py)));
    let rect = egui::Rect::from_points(&corners);
    Some(rect.union(egui::Rect::from_min_size(rect.min, egui::vec2(240.0, 120.0))))
}

/// The theme inks of `text`'s tokens as `language`.
pub(crate) fn inks(text: &str, language: &str) -> Vec<ColorRange> {
    highlight::classes(text, language)
        .into_iter()
        .filter_map(|(class, range)| {
            let ink = match class {
                Class::Keyword | Class::Meta => RangeInk::Accent,
                Class::Type | Class::Function => RangeInk::Info,
                Class::String => RangeInk::Good,
                Class::Number => RangeInk::Warn,
                Class::Comment => RangeInk::Muted,
                Class::Plain => return None,
            };
            Some(ColorRange::new(range, ink))
        })
        .collect()
}
