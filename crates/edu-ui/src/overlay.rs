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
//! Over a selection in a Markdown text or documentation page the format bar
//! ([`crate::format_bar`]) writes Markdown marks round it. The field makes each change itself
//! (`replace_selection`, on the pass after the bar's press has settled the caret), then the
//! selection is put back, so several formats apply in a row.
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
    /// The egui text widget inside the field (where its selection lives), once it had the focus.
    widget: Option<egui::Id>,
    /// The selection as character indices `(anchor, caret)`, kept while the format bar has the focus.
    selection: Option<(usize, usize)>,
    /// A format waiting to go into the field.
    pending: Option<Pending>,
}

/// A format as an edit of the field: `region` (character indices of the text) becomes `insert`,
/// then `select` (character indices of the new text) is selected. The field makes the edit itself
/// (`TextField::replace_selection`), so its caret, draft and own undo stay right; writing the bound
/// text from outside would move the caret to the end.
#[derive(Clone, Debug)]
struct Pending {
    region: (usize, usize),
    insert: String,
    select: (usize, usize),
    /// `region` is selected in the field: the edit goes in on the next pass. The pass after a bar
    /// button's press puts the caret where the field puts it when the focus arrives, so the region
    /// is selected after that pass, and replaced in the one after it.
    ready: bool,
}

impl Pending {
    /// The edit that turns `old` into `new`: the part between their common start and end.
    fn between(old: &str, new: &str, select: (usize, usize)) -> Pending {
        let (o, n): (Vec<char>, Vec<char>) = (old.chars().collect(), new.chars().collect());
        let head = o.iter().zip(&n).take_while(|(a, b)| a == b).count();
        let tail = o[head..].iter().rev().zip(n[head..].iter().rev()).take_while(|(a, b)| a == b).count();
        Pending { region: (head, o.len() - tail), insert: n[head..n.len() - tail].iter().collect(), select, ready: false }
    }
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
    *editing() =
        Some(Editing { command, param, uid, id, original: text.clone(), text, language, shown: false, widget: None, selection: None, pending: None });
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
    let ctx = ui.ctx().clone();
    let focused = e.widget.filter(|w| ctx.memory(|m| m.has_focus(*w)));
    // A waiting format goes in once the field has the focus (the font list may have taken it).
    let edit = match (&e.pending, focused) {
        (Some(p), Some(widget)) if p.ready => {
            field = field.replace_selection(p.insert.clone());
            e.pending.take().map(|p| (widget, p.select))
        }
        _ => None,
    };
    if !e.shown || (e.pending.is_some() && focused.is_none()) {
        field = field.request_focus(FocusRequest::Take);
    }
    let out = field.show_at(ui, rect);
    e.shown = true;
    match edit {
        Some((widget, range)) => {
            select(&ctx, widget, range);
            e.selection = Some(range);
            ctx.request_repaint();
        }
        None => match (&mut e.pending, focused) {
            (Some(p), Some(widget)) => {
                select(&ctx, widget, p.region);
                p.ready = true;
                ctx.request_repaint();
            }
            _ => track_selection(&ctx, &mut e),
        },
    }
    // Markdown and documentation pages get the format bar over a selection (UX20).
    let mut busy = false;
    if e.command == "edu.updateMarkdown"
        && let Some(range) = selected_bytes(&e)
    {
        let bar = crate::format_bar::show(app, ui, rect);
        busy = bar.busy;
        if let Some(format) = bar.format {
            let (text, r) = edu_markdown::markup::apply(&e.text, range, &format);
            let chars = |at: usize| text.get(..at).map_or(0, |head| head.chars().count());
            e.pending = Some(Pending::between(&e.text, &text, (chars(r.start), chars(r.end))));
            busy = true;
            ui.ctx().request_repaint();
        }
    }
    // Code blocks get a Run button over the field's corner (UX23): it applies the text and runs it.
    if e.command == "edu.updateCode" {
        let (run, over) = run_button(ui, rect);
        busy |= over;
        if run {
            apply(app, &e);
            e.original = e.text.clone();
            if let Err(err) = app.run("edu.run", json!({"id": e.id})) {
                app.set_status(err);
            }
        }
    }
    if out.escaped || (out.text_lost_focus && !busy) {
        *editing() = None;
        apply(app, &e);
    } else {
        *editing() = Some(e);
    }
}

/// A round ▶ Run button right of the field's top, in a layer of its own so a click on it never
/// reaches the slide: (pressed, pointer over it). The field may lose the focus to it; the
/// caller keeps editing while the pointer is over it.
fn run_button(ui: &mut egui::Ui, field: egui::Rect) -> (bool, bool) {
    let side = 34.0;
    let at = egui::pos2(field.right() + 12.0, field.top() + 28.0);
    let inner = egui::Area::new(egui::Id::unique("edu.code.run_button")).order(egui::Order::Foreground).fixed_pos(at).show(ui.ctx(), |ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(side, side), egui::Sense::hover());
        crate::show_code::run_badge(ui, rect, (0, 0), tl!("Run Code"))
    });
    let over = ui.ctx().pointer_hover_pos().is_some_and(|p| inner.response.rect.expand(2.0).contains(p));
    (inner.inner, over)
}

/// Note where the field's text widget is (the focused egui text widget) and what is selected in it.
fn track_selection(ctx: &egui::Context, e: &mut Editing) {
    let focused = ctx.memory(|m| m.focused()).filter(|id| egui::TextEdit::load_state(ctx, *id).is_some());
    let Some(widget) = focused.filter(|w| e.widget.is_none_or(|known| known == *w)) else { return };
    e.widget = Some(widget);
    if let Some(state) = egui::TextEdit::load_state(ctx, widget) {
        e.selection = state.cursor.char_range().map(|r| (r.secondary.index.0, r.primary.index.0));
    }
}

/// Select `(anchor, caret)` (character indices) in the text widget `widget`.
fn select(ctx: &egui::Context, widget: egui::Id, (anchor, caret): (usize, usize)) {
    let mut state = egui::TextEdit::load_state(ctx, widget).unwrap_or_default();
    state.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(anchor), egui::text::CCursor::new(caret))));
    state.store(ctx, widget);
}

/// The kept selection as a byte range of the text, when it is not empty.
fn selected_bytes(e: &Editing) -> Option<std::ops::Range<usize>> {
    let (a, b) = e.selection?;
    let byte = |chars: usize| e.text.char_indices().nth(chars).map_or(e.text.len(), |(i, _)| i);
    let (a, b) = (byte(a.min(b)), byte(a.max(b)));
    (a < b).then_some(a..b)
}

/// Send the typed text to the element, when it changed.
fn apply(app: &mut SlideApp, e: &Editing) {
    if e.text == e.original {
        return;
    }
    match app.run(e.command, json!({"id": e.id, e.param: e.text})) {
        // Formulas shown as source: say which and why (D-074).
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
