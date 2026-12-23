//! # show_console — move, resize and close consoles and figures in the slide show (UX29, D-084, D-104)
//!
//! ## What it does
//! A run in the show can put a new console on the slide (a code block without one), and the
//! figures a run draws (matplotlib) are pictures on the slide. Each console and figure on the
//! shown slide gets a thin **strip** along its top edge: drag it to move it, or Tab to it and use
//! the arrow keys (Shift+arrows resize). A **grip** in the bottom-right corner resizes it by
//! dragging (a figure keeps its proportions), and **Close** in the strip hides it for the rest
//! of the show.
//!
//! Like code edited in the show (D-071), these changes are temporary: when the show ends every
//! console or figure moved, resized or closed in it goes back to where it was, visible.
//!
//! ## How
//! The show overlay sees the deck read-only (seam S5), so it queues what to do; the `frame` hook
//! applies it with the same commands the automation interface has: `edu.updateConsole {id, rect}`
//! (moves and redraws at the new size in one step), `shape.resize` and `shape.move` for a
//! figure, and `shape.visible`.
//!
//! ## Rust concepts used here
//! - The hooks are plain `fn`s, so the state between them lives in a `static Mutex`.
//! - `kurbo::Point - Point` gives a `Vec2`: the pointer's travel in slide points.

use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use craft::behavior::CanvasView;
use craft::behavior::kurbo::Point;
use craft::i18n::Word;
use craft::ui::buttons::IconButton;
use craft::ui::contract::{Props as _, Show as _};
use deckcraft_engine::model::Xfrm;
use deckcraft_ui_egui::extensions::ShowFrame;
use deckcraft_ui_egui::icons::Icon;
use deckcraft_ui_egui::{SlideApp, tl};
use edu_core::element;
use egui::{Rect, Ui, pos2, vec2};
use serde_json::json;

/// Height of the strip, in screen points.
const STRIP: f32 = 24.0;
/// Side of the resize grip, in screen points.
const GRIP: f32 = 16.0;
/// One arrow-key step, in slide points.
const STEP_PT: f64 = 10.0;
/// Smallest console, in slide points.
const MIN_W: f64 = 80.0;
const MIN_H: f64 = 40.0;

/// What the strip handles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum What {
    Console,
    /// A figure a run drew: resized with its proportions.
    Figure,
}

/// A change queued by the overlay for the `frame` hook.
#[derive(Clone, Debug)]
enum Op {
    Place { uid: u64, slide: usize, id: u32, what: What, before: Xfrm, to: Xfrm },
    Hide { uid: u64, slide: usize, id: u32, what: What, before: Xfrm },
}

/// A pointer drag in progress: the console, whether it resizes, its place and the pointer at the start.
#[derive(Clone, Copy, Debug)]
struct Drag {
    id: u32,
    what: What,
    resize: bool,
    start: Xfrm,
    from: Point,
}

#[derive(Default)]
struct State {
    queue: Vec<Op>,
    drag: Option<Drag>,
    /// The document shown and, per console or figure changed in this show, its slide and its place before.
    changed: Option<(u64, BTreeMap<u32, (usize, What, Xfrm)>)>,
    showing: Option<u64>,
    /// The strips drawn last frame, and the window's context: [`show_step`] keeps the show where
    /// it is when a focused strip takes the arrow keys.
    handles: Vec<egui::Id>,
    /// The strips and grips drawn last frame, in screen points: a press or release on one is
    /// theirs, not a click on the slide that turns it.
    hot: Vec<Rect>,
    ctx: Option<egui::Context>,
    /// An arrow key the show saw (and took) while a strip had the focus, for the overlay to apply.
    key: Option<(f64, f64, bool)>,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn state() -> MutexGuard<'static, Option<State>> {
    let mut s = STATE.lock().unwrap_or_else(PoisonError::into_inner);
    s.get_or_insert_with(State::default);
    s
}

/// `x` moved by `(dx, dy)` or, when `resize`, grown by it (never below the smallest console); a
/// figure grows by the larger of the two, keeping its proportions.
fn moved(x: Xfrm, dx: f64, dy: f64, resize: bool, what: What) -> Xfrm {
    let mut to = x;
    if resize && what == What::Figure && x.w > 0.0 && x.h > 0.0 {
        let ratio = x.w / x.h;
        let grow = if dx.abs() * x.h >= dy.abs() * x.w { dx } else { dy * ratio };
        to.w = (x.w + grow).max(MIN_W).max(MIN_H * ratio);
        to.h = to.w / ratio;
    } else if resize {
        to.w = (x.w + dx).max(MIN_W);
        to.h = (x.h + dy).max(MIN_H);
    } else {
        to.x = x.x + dx;
        to.y = x.y + dy;
    }
    to
}

fn screen_rect(view: &CanvasView, x: Xfrm) -> Rect {
    let a = view.to_screen(Point::new(x.x, x.y));
    let b = view.to_screen(Point::new(x.x + x.w, x.y + x.h));
    Rect::from_two_pos(a, b)
}

const ARROWS: [(egui::Key, f64, f64); 4] =
    [(egui::Key::ArrowLeft, -1.0, 0.0), (egui::Key::ArrowRight, 1.0, 0.0), (egui::Key::ArrowUp, 0.0, -1.0), (egui::Key::ArrowDown, 0.0, 1.0)];

/// The arrow key pressed: the step it asks for, and whether Shift (resize).
fn arrows(i: &egui::InputState) -> Option<(f64, f64, bool)> {
    ARROWS.iter().find(|(k, _, _)| i.key_pressed(*k)).map(|(_, dx, dy)| (dx * STEP_PT, dy * STEP_PT, i.modifiers.shift))
}

/// Keep the show where it was when a strip or grip took the pointer, or an arrow key moved a
/// focused console or figure instead.
pub(crate) fn show_step(step: &mut deckcraft_ui_egui::extensions::ShowStep<'_>) {
    if step.state == step.before {
        return;
    }
    let mut guard = state();
    let Some(s) = guard.as_mut() else { return };
    let Some(ctx) = s.ctx.clone() else { return };
    // A press, drag or release on a strip or grip: the show stays where it is.
    let (pointer, pressing) = ctx.input(|i| (i.pointer.interact_pos(), i.pointer.any_down() || i.pointer.any_released()));
    if s.drag.is_some() || (pressing && pointer.is_some_and(|p| s.hot.iter().any(|r| r.contains(p)))) {
        *step.state = step.before.clone();
        step.actions.clear();
        return;
    }
    let arrow = ctx.input(arrows);
    if arrow.is_some() && ctx.memory(|m| s.handles.iter().any(|h| m.has_focus(*h))) {
        // The show may take the key before the overlay sees it: keep it for the overlay.
        s.key = arrow;
        *step.state = step.before.clone();
        step.actions.clear();
    }
}

/// The show overlay: a strip, a grip and Close on each console and figure of the shown slide.
pub(crate) fn overlay(ui: &mut Ui, view: &CanvasView, f: &ShowFrame<'_>) {
    let Some(slide) = f.doc.slides.get(f.state.slide) else { return };
    let mut guard = state();
    let Some(s) = guard.as_mut() else { return };
    let pointer = ui.input(|i| i.pointer.latest_pos()).map(|p| view.to_doc(p));
    s.handles.clear();
    s.hot.clear();
    s.ctx = Some(ui.ctx().clone());
    for shape in &slide.shapes {
        let what = if element::read(shape).ok().flatten().is_some_and(|e| e.kind == edu_console::kind::KIND) {
            What::Console
        } else if element::figure_of(shape).is_some() {
            What::Figure
        } else {
            continue;
        };
        let Some(x) = shape.xfrm.filter(|_| !shape.hidden) else { continue };
        let (move_name, resize_name, close_name) = match what {
            What::Console => (tl!("Move console"), tl!("Resize console"), tl!("Close console")),
            What::Figure => (tl!("Move figure"), tl!("Resize figure"), tl!("Close figure")),
        };
        let id = shape.id.0;
        let label = crate::labels::label_of(shape);
        let rect = screen_rect(view, x);
        // The strip sits on the console's top edge, outside it, like a window's title bar; inside
        // when the console touches the top of the slide.
        let top = if rect.min.y - STRIP >= view.rect.min.y { rect.min.y - STRIP } else { rect.min.y };
        let strip = Rect::from_min_max(pos2(rect.min.x, top), pos2(rect.max.x, top + STRIP));
        let grip = Rect::from_min_max(rect.max - vec2(GRIP, GRIP), rect.max);
        s.hot.extend([strip, grip]);
        let place = |to: Xfrm| Op::Place { uid: f.doc_uid, slide: f.state.slide, id, what, before: x, to };

        // Close at the strip's left end; a console's right end is left to the Run again button.
        let close_at = Rect::from_min_size(strip.min, vec2(STRIP, strip.height()));
        let right = if what == What::Console { 64.0 } else { 0.0 };
        let move_at = Rect::from_min_max(pos2(close_at.max.x, strip.min.y), pos2((strip.max.x - right).max(close_at.max.x), strip.max.y));
        let name = format!("{move_name} {label}");
        let handle_id = egui::Id::unique("edu.show.console.move").with((f.doc_uid, id));
        s.handles.push(handle_id);
        let handle = ui.interact(move_at, handle_id, egui::Sense::click_and_drag());
        // The arrow keys move the console, not the focus to the next widget.
        let filter = egui::EventFilter { horizontal_arrows: true, vertical_arrows: true, ..Default::default() };
        if handle.clicked() || handle.drag_started() {
            ui.memory_mut(|m| m.request_focus_with_filter(handle_id, filter));
        }
        handle.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
        let grip_r = ui.interact(grip, egui::Id::unique("edu.show.console.grip").with((f.doc_uid, id)), egui::Sense::drag());
        let grip_name = format!("{resize_name} {label}");
        grip_r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &grip_name));
        // Read from memory: in the show's canvas the response's own flag stays false.
        let focused = ui.memory(|m| m.has_focus(handle_id));
        let hovered = handle.hovered() || grip_r.hovered() || focused;

        // Drags: remember where they started; on release, queue the new place.
        for (r, resize) in [(&handle, false), (&grip_r, true)] {
            if r.drag_started()
                && let Some(from) = pointer
            {
                s.drag = Some(Drag { id, what, resize, start: x, from });
            }
        }
        let mut preview = None;
        if let (Some(d), Some(p)) = (s.drag.filter(|d| d.id == id), pointer) {
            let v = p - d.from;
            let to = moved(d.start, v.x, v.y, d.resize, d.what);
            if handle.drag_stopped() || grip_r.drag_stopped() {
                s.drag = None;
                if to != d.start {
                    s.queue.push(place(to));
                }
            } else {
                preview = Some(to);
            }
        }
        if focused {
            // Reached by Tab: the same filter, from the next frame.
            ui.memory_mut(|m| m.set_focus_lock_filter(handle_id, filter));
        }
        if focused && let Some((dx, dy, resize)) = s.key.take().or_else(|| ui.input(arrows)) {
            s.queue.push(place(moved(x, dx, dy, resize, what)));
        }
        if handle.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
            handle.clone().on_hover_text(tl!("Drag to move; Tab here and use the arrow keys (Shift+arrows: resize)"));
        }
        if grip_r.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeNwSe);
        }

        // Paint: the strip and grip stay faint until the pointer or the focus is on them.
        let visuals = ui.visuals().clone();
        let painter = ui.painter();
        let fill = if hovered { visuals.widgets.hovered.bg_fill } else { visuals.widgets.inactive.bg_fill };
        painter.rect_filled(strip, 0.0, fill);
        let ink = visuals.widgets.inactive.fg_stroke.color;
        let mid = strip.center().y;
        for k in 0..3 {
            let y = mid - 4.0 + 4.0 * k as f32;
            painter.line_segment([pos2(move_at.center().x - 14.0, y), pos2(move_at.center().x + 14.0, y)], egui::Stroke::new(1.5, ink));
        }
        for k in 1..4 {
            let o = GRIP * k as f32 / 4.0;
            painter.line_segment([pos2(grip.max.x - o, grip.max.y - 2.0), pos2(grip.max.x - 2.0, grip.max.y - o)], egui::Stroke::new(1.5, ink));
        }
        if focused {
            painter.rect_stroke(rect.expand(2.0), 2.0, egui::Stroke::new(3.0, visuals.selection.bg_fill), egui::StrokeKind::Outside);
        }
        if let Some(to) = preview {
            painter.rect_stroke(screen_rect(view, to), 2.0, egui::Stroke::new(2.0, visuals.selection.bg_fill), egui::StrokeKind::Outside);
        }
        let close = IconButton::new(Icon::Close.id())
            .label(Word::plain(close_name))
            .tooltip(close_name)
            .id_salt(("edu.show.console.close", f.doc_uid, id))
            .show_at(ui, close_at);
        if close.clicked() {
            s.queue.push(Op::Hide { uid: f.doc_uid, slide: f.state.slide, id, what, before: x });
        }
    }
}

/// The `frame` hook: apply the queue; at the show's end put every changed console and figure back.
pub(crate) fn frame(app: &mut SlideApp) {
    let showing = app.show.is_some();
    let uid = app.session.active().map(|d| d.uid);
    let (queue, ended) = {
        let mut guard = state();
        let Some(s) = guard.as_mut() else { return };
        let ended = match (s.showing, showing) {
            (None, true) => {
                s.showing = uid;
                None
            }
            (Some(_), false) => {
                s.showing = None;
                s.drag = None;
                s.changed.take()
            }
            _ => None,
        };
        (std::mem::take(&mut s.queue), ended)
    };
    for op in queue {
        apply(app, op);
    }
    if let Some((uid, changed)) = ended {
        restore(app, uid, &changed);
    }
}

fn apply(app: &mut SlideApp, op: Op) {
    let (uid, slide, id, what, before) = match &op {
        Op::Place { uid, slide, id, what, before, .. } | Op::Hide { uid, slide, id, what, before } => (*uid, *slide, *id, *what, *before),
    };
    if app.session.active().is_none_or(|d| d.uid != uid) {
        return;
    }
    let _ = app.session.execute("slide.go", &json!({"index": slide}));
    let done = match &op {
        Op::Place { to, .. } => place(app, id, what, *to),
        Op::Hide { .. } => app.session.execute("shape.visible", &json!({"visible": false, "ids": [id]})),
    };
    match done {
        Ok(_) => {
            if let Some(s) = state().as_mut() {
                let (_, changed) = s.changed.get_or_insert_with(|| (uid, BTreeMap::new()));
                // The first place seen in this show is the one to put back.
                changed.entry(id).or_insert((slide, what, before));
            }
        }
        Err(e) => app.set_status(e.to_string()),
    }
}

/// Put console or figure `id` (on the current slide) at `to`.
fn place(app: &mut SlideApp, id: u32, what: What, to: Xfrm) -> deckcraft_engine::Result<serde_json::Value> {
    match what {
        What::Console => app.session.execute("edu.updateConsole", &json!({"id": id, "rect": [to.x, to.y, to.w, to.h]})),
        What::Figure => {
            app.session.execute("shape.resize", &json!({"ids": [id], "w": to.w, "h": to.h}))?;
            app.session.execute("shape.move", &json!({"ids": [id], "x": to.x, "y": to.y}))
        }
    }
}

/// Put the consoles and figures changed in the show of `uid` back where they were, visible.
fn restore(app: &mut SlideApp, uid: u64, changed: &BTreeMap<u32, (usize, What, Xfrm)>) {
    let Some(back) = app.session.active().filter(|d| d.uid == uid).map(|d| d.selection.slide) else { return };
    for (id, (slide, what, x)) in changed {
        let _ = app.session.execute("slide.go", &json!({"index": slide}));
        let _ = app.session.execute("shape.visible", &json!({"visible": true, "ids": [id]}));
        if let Err(e) = place(app, *id, *what, *x) {
            app.set_status(e.to_string());
        }
    }
    let _ = app.session.execute("slide.go", &json!({"index": back}));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_console_moves_by_the_drag_and_never_resizes_below_its_smallest_size() {
        let x = Xfrm::new(100.0, 100.0, 300.0, 120.0);
        let m = moved(x, 25.0, -10.0, false, What::Console);
        assert!(m.x > x.x && m.y < x.y && m.w == x.w && m.h == x.h);
        let small = moved(x, -1000.0, -1000.0, true, What::Console);
        assert!(small.w >= MIN_W && small.h >= MIN_H && small.x == x.x && small.y == x.y);
    }

    #[test]
    fn a_figure_resizes_with_its_proportions_and_never_below_the_smallest_size() {
        let x = Xfrm::new(100.0, 100.0, 400.0, 300.0);
        let ratio = |r: Xfrm| r.w / r.h;
        for (dx, dy) in [(60.0, 0.0), (0.0, 45.0), (-50.0, 80.0), (-2000.0, -2000.0)] {
            let r = moved(x, dx, dy, true, What::Figure);
            assert!((ratio(r) - ratio(x)).abs() < 1e-9, "{dx},{dy}: {r:?}");
            assert!(r.w >= MIN_W && r.h >= MIN_H && r.x == x.x && r.y == x.y);
        }
        assert!(moved(x, 60.0, 0.0, true, What::Figure).w > x.w);
    }
}
