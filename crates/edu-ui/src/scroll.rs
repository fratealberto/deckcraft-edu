//! # scroll — scroll bars on long code, Markdown and documentation (F7b, UX24, D-072)
//!
//! ## What it does
//! A code block, Markdown text, documentation page or console longer than its window gets a bar on
//! its right edge: the thumb's size is the share shown, its place the position. A console keeps
//! the last lines of its run (Settings ▸ Console Lines Kept), and scrolls back through them.
//! - **Editor**: on the selected element; drag the thumb, click the track to page, or turn the
//!   wheel over the bar. The position is saved (`edu.updateCode {first_line}`,
//!   `edu.updateMarkdown {scroll_pt}`), one undo step per move.
//! - **Slide show**: on every visible long element; the wheel over the element, the bar, and
//!   ↑/↓/PgUp/PgDn/Home/End once it has the focus (Tab) scroll it instead of turning the page. The
//!   positions go back to the saved ones when the show ends. Elsewhere the wheel and touchpad turn
//!   no slide unless the user asks for it (Settings ▸ Wheel Turns Slides in the Show, D-096).
//!   Ctrl+[ / Ctrl+] make the text under the pointer a point smaller or larger (`edu.textSize`,
//!   kept after the show, one undo step each).
//!
//! Code scrolls by lines, text by points; both are "units", and a pixel of the element's height is
//! `window / height` units, so the same code drives both.
//!
//! ## Libraries used and why
//! egui for the bar's hit areas and painting (colours from the theme's visuals).
//!
//! ## Rust concepts used here
//! - `static … Mutex<Option<State>>`: state shared by the hooks, which are plain `fn`s.
//! - `f64::clamp` keeps a value inside a range.
//! - `let … else { return }` takes a value out of an `Option` or leaves the function.
//!
//! ## Upstream touch points
//! `Extension::{canvas, frame, show_step, show_overlay}` (S5), `cmd::xfrm_of`.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::{Mutex, PoisonError};

use craft::behavior::CanvasView;
use craft::ui::canvas::CanvasSpace;
use deckcraft_engine::model::{Presentation, Shape};
use deckcraft_ui_egui::extensions::{ShowFrame, ShowStep};
use deckcraft_ui_egui::{SlideApp, tl};
use edu_core::element;
use edu_core::settings::Context;
use egui::{Rect, Sense, Ui, pos2, vec2};
use serde_json::{Value, json};

/// Width of the bar in screen points.
const BAR: f32 = 12.0;
/// Least time between two saved moves while dragging, in seconds.
const THROTTLE: f64 = 0.08;

/// Where an element's window is in its content.
#[derive(Clone, Copy, Debug)]
struct Extent {
    /// Units scrolled (lines for code, points for text).
    pos: f64,
    /// The largest `pos`.
    max: f64,
    /// Units the window shows.
    window: f64,
    content: f64,
    code: bool,
    /// A console: scrolled by lines, saved as lines from the end.
    console: bool,
}

#[derive(Default)]
struct State {
    /// Positions being moved in the editor, by (document, shape), and whether they still need saving.
    live: HashMap<(u64, u32), (f64, bool)>,
    /// When a move was last saved.
    sent: f64,
    /// Moves to save on the next frame (the show has no access to the app).
    queue: Vec<Move>,
    /// The show's document and the positions saved before it scrolled them.
    show: Option<u64>,
    originals: HashMap<u32, (usize, Move)>,
    /// Text heights by payload, so a frame doesn't lay text out again.
    heights: HashMap<u64, f64>,
    /// The long elements of the shown slide, on screen, with the targets whose focus lets the
    /// keys scroll them (the bar, and a code block's "Edit code" button).
    shown: Vec<(u32, Rect, [egui::Id; 2])>,
    /// The show's egui context, so the step hook can read the frame's input.
    ctx: Option<egui::Context>,
    /// Text size steps asked in the show: (document, shape, points), run as `edu.textSize`.
    sizes: Vec<(u64, u32, f64)>,
}

#[derive(Clone, Copy, Debug)]
struct Move {
    uid: u64,
    slide: usize,
    id: u32,
    code: bool,
    pos: f64,
    /// A console's, and its largest position (the last lines).
    console: Option<f64>,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    let mut guard = STATE.lock().unwrap_or_else(PoisonError::into_inner);
    f(guard.get_or_insert_with(State::default))
}

/// The scroll extent of `shape`, when it is an Edu element longer than its window.
fn extent(doc: &Presentation, cx: &Context, shape: &Shape) -> Option<Extent> {
    let e = element::read(shape).ok()??;
    if e.kind == edu_code::kind::KIND {
        let data: edu_code::kind::CodeData = serde_json::from_value(e.data).ok()?;
        let l = edu_code::kind::lines(&data, cx);
        let max = (l.last_first() - 1) as f64;
        return (max > 0.0).then_some(Extent {
            pos: ((l.first - 1) as f64).min(max),
            max,
            window: l.visible as f64,
            content: l.total as f64,
            code: true,
            console: false,
        });
    }
    if e.kind == edu_console::kind::KIND {
        let data: edu_console::kind::ConsoleData = serde_json::from_value(e.data).ok()?;
        let (total, fit, first) = edu_console::kind::window(&data);
        let max = total.saturating_sub(fit) as f64;
        return (max > 0.0).then_some(Extent { pos: first as f64, max, window: fit as f64, content: total as f64, code: true, console: true });
    }
    if e.kind != edu_markdown::kind::KIND && e.kind != edu_markdown::kind::DOCS_KIND {
        return None;
    }
    let mut key = std::collections::hash_map::DefaultHasher::new();
    e.data.to_string().hash(&mut key);
    doc.masters.first().map(|m| m.theme.fonts.minor.latin.clone()).hash(&mut key);
    let key = key.finish();
    let data: edu_markdown::kind::MarkdownData = serde_json::from_value(e.data).ok()?;
    let view = data.view?;
    let content = match with(|s| s.heights.get(&key).copied()) {
        Some(h) => h,
        None => {
            let natural = edu_markdown::kind::MarkdownData { view: Some(edu_markdown::kind::View::new(view.width_pt, 1.0)), ..data };
            let h = edu_markdown::kind::measure(&natural, cx).ok()?.1;
            with(|s| {
                if s.heights.len() > 256 {
                    s.heights.clear();
                }
                s.heights.insert(key, h);
            });
            h
        }
    };
    text_extent(view.scroll_pt, view.height_pt, content)
}

/// A text's scroll range, when it is taller than its window. `then` (not `then_some`): the
/// `Extent` is built only when there is a range, since `clamp` panics on a negative `max`.
fn text_extent(scroll: f64, window: f64, content: f64) -> Option<Extent> {
    let max = content - window;
    (max >= 1.0).then(|| Extent { pos: scroll.clamp(0.0, max), max, window, content, code: false, console: false })
}

/// The command and parameters that save position `pos` of element `id`.
fn command(m: &Move) -> (&'static str, Value) {
    if let Some(max) = m.console {
        ("edu.updateConsole", json!({"id": m.id, "back": (max - m.pos).round().max(0.0) as u64}))
    } else if m.code {
        ("edu.updateCode", json!({"id": m.id, "first_line": m.pos.round() as u64 + 1}))
    } else {
        ("edu.updateMarkdown", json!({"id": m.id, "scroll_pt": m.pos}))
    }
}

/// The track of the bar inside `rect` (the element on screen).
fn track(rect: Rect) -> Rect {
    Rect::from_min_max(pos2(rect.right() - BAR - 2.0, rect.top() + 2.0), pos2(rect.right() - 2.0, rect.bottom() - 2.0))
}

fn thumb(track: Rect, e: &Extent) -> Rect {
    let len = (track.height() * (e.window / e.content) as f32).clamp(20.0_f32.min(track.height()), track.height());
    let top = track.top() + (track.height() - len) * (e.pos / e.max) as f32;
    Rect::from_min_size(pos2(track.left(), top), vec2(track.width(), len))
}

fn bar_id(salt: (u64, u32)) -> egui::Id {
    egui::Id::unique(("edu.scroll.bar", salt))
}

/// The bar of `e` over `rect`: paints it, and the new position when it was dragged, clicked, or
/// the wheel turned over `wheel_area`.
fn bar(ui: &mut Ui, rect: Rect, e: &Extent, salt: (u64, u32), wheel_area: Rect, name: &str) -> Option<f64> {
    let t = track(rect);
    let response = ui.interact(t, bar_id(salt), Sense::click_and_drag());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ScrollBar, true, name));
    let per_px = e.window / f64::from(rect.height().max(1.0));
    let mut pos = None;
    if response.dragged()
        && let Some(p) = response.interact_pointer_pos()
    {
        let th = thumb(t, e);
        let room = f64::from((t.height() - th.height()).max(1.0));
        pos = Some(f64::from(p.y - t.top() - th.height() / 2.0) / room * e.max);
    } else if response.clicked()
        && let Some(p) = response.interact_pointer_pos()
    {
        let th = thumb(t, e);
        pos = Some(if p.y < th.top() { e.pos - e.window } else { e.pos + e.window });
    }
    let over = ui.ctx().pointer_hover_pos().is_some_and(|p| wheel_area.contains(p));
    let (lines, points) = ui.input(wheel);
    if pos.is_none() && over && (lines != 0.0 || points != 0.0) && !ui.input(|i| i.modifiers.command) {
        // A notch moves three lines of code, or an eighth of a text's window.
        let notch = if e.code { 3.0 } else { e.window / 8.0 };
        pos = Some(e.pos - f64::from(lines) * notch - f64::from(points) * per_px);
    }
    // A light track and a dark thumb with a light edge: it reads over light and dark code themes.
    let v = ui.visuals();
    let painter = ui.painter();
    painter.rect_filled(t, BAR / 2.0, v.panel_fill.gamma_multiply(0.7));
    let hot = response.hovered() || response.dragged();
    let ink = if hot { v.selection.bg_fill } else { v.widgets.inactive.fg_stroke.color };
    let th = thumb(t, e).shrink(2.0);
    painter.rect_filled(th, BAR / 2.0 - 2.0, ink);
    painter.rect_stroke(th, BAR / 2.0 - 2.0, egui::Stroke::new(1.0, v.panel_fill), egui::StrokeKind::Outside);
    pos.map(|p| p.clamp(0.0, e.max))
}

/// The frame's wheel turn: (notches, points), content moving down positive. Read from the raw
/// input: the show takes line notches out of `events` to turn pages.
fn wheel(i: &egui::InputState) -> (f32, f32) {
    i.raw.events.iter().fold((0.0, 0.0), |(lines, points), e| match e {
        egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta, .. } => (lines, points + delta.y),
        egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Line, delta, .. } => (lines + delta.y, points),
        egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Page, delta, .. } => (lines + delta.y * 10.0, points),
        _ => (lines, points),
    })
}

/// The selected element's bar in the editor.
pub(crate) fn canvas(app: &mut SlideApp, ui: &mut Ui, space: &CanvasSpace) {
    let Some(d) = app.session.active() else { return };
    let [shape] = d.selected_shapes()[..] else { return };
    let Ok(cx) = Context::of(&d.doc) else { return };
    let Some(mut e) = extent(&d.doc, &cx, shape) else { return };
    let (uid, id, slide) = (d.uid, shape.id.0, d.selection.slide);
    let x = deckcraft_engine::cmd::xfrm_of(&d.doc, &d.selection, shape);
    let a = x.affine();
    let corners =
        [(0.0, 0.0), (x.w, 0.0), (0.0, x.h), (x.w, x.h)].map(|(px, py)| space.view.to_screen(a * craft::behavior::kurbo::Point::new(px, py)));
    let rect = Rect::from_points(&corners);
    if let Some((p, _)) = with(|s| s.live.get(&(uid, id)).copied()) {
        e.pos = p;
    }
    let name = format!("{} {}", tl!("Scroll"), crate::labels::label_of(shape));
    // In the canvas's own layer after the canvas, as the on-slide editor's field: the canvas then
    // neither moves the shape nor scrolls under the bar.
    let t = track(rect);
    let moved = bar(ui, rect, &e, (uid, id), t, &name);
    let held = ui.ctx().input(|i| i.pointer.any_down());
    let now = ui.input(|i| i.time);
    let changed = moved.filter(|p| (p - e.pos).abs() > 1e-3);
    // Save at most every THROTTLE seconds while moving, then once more for the last position.
    let due = with(|s| {
        if let Some(p) = changed {
            s.live.insert((uid, id), (p, true));
        }
        let due = match s.live.get(&(uid, id)) {
            Some(&(p, true)) if now - s.sent >= THROTTLE => Some(p),
            Some(&(_, false)) if changed.is_none() && !held => {
                s.live.remove(&(uid, id));
                None
            }
            _ => None,
        };
        if let Some(p) = due {
            s.sent = now;
            s.live.insert((uid, id), (p, false));
        }
        due
    });
    if let Some(pos) = due {
        let (cmd, params) = command(&Move { uid, slide, id, code: e.code, pos, console: e.console.then_some(e.max) });
        if let Err(err) = app.run(cmd, params) {
            app.set_status(err);
        }
    }
    if with(|s| s.live.contains_key(&(uid, id))) {
        ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(THROTTLE));
    }
}

/// Bars on the shown slide's long elements, and their wheel and keys.
pub(crate) fn show_overlay(ui: &mut Ui, view: &CanvasView, f: &ShowFrame<'_>) {
    let Some(slide) = f.doc.slides.get(f.state.slide) else { return };
    let Ok(cx) = Context::of(f.doc) else { return };
    let timeline = deckcraft_anim::ShowState::timeline(f.doc, f.state.slide);
    let (plays, stamps) = (f.state.trigger_plays(), f.state.trigger_stamps());
    let step = ui.input(|i| match (i.modifiers.command, i.key_pressed(egui::Key::OpenBracket), i.key_pressed(egui::Key::CloseBracket)) {
        (true, true, _) => -1.0,
        (true, _, true) => 1.0,
        _ => 0.0,
    });
    let pointer = ui.ctx().pointer_hover_pos();
    let mut shown = Vec::new();
    for shape in &slide.shapes {
        // Ctrl+[ / Ctrl+]: the text under the pointer gets a point smaller or larger (D-096).
        if step != 0.0
            && let (Some(p), Some(x)) = (pointer, shape.xfrm)
            && element::read(shape)
                .ok()
                .flatten()
                .is_some_and(|e| [edu_code::kind::KIND, edu_markdown::kind::KIND, edu_markdown::kind::DOCS_KIND].contains(&e.kind.as_str()))
        {
            let xa = x.affine();
            let corners =
                [(0.0, 0.0), (x.w, 0.0), (0.0, x.h), (x.w, x.h)].map(|(px, py)| view.to_screen(xa * craft::behavior::kurbo::Point::new(px, py)));
            if Rect::from_points(&corners).contains(p) {
                let id = shape.id.0;
                with(|s| s.sizes.push((f.doc_uid, id, step)));
                ui.ctx().request_repaint();
            }
        }
        let a = timeline.state_ordered(shape.id, None, f.state.step, 0.0, &plays, &stamps);
        // A console closed in the show is hidden: no bar on it.
        let Some(x) = shape.xfrm.filter(|_| a.visible && a.opacity > 0.0 && !shape.hidden) else { continue };
        let Some(mut e) = extent(f.doc, &cx, shape) else { continue };
        let id = shape.id.0;
        if let Some(m) = with(|s| s.queue.iter().find(|q| q.uid == f.doc_uid && q.id == id).copied()) {
            e.pos = m.pos;
        }
        let xa = x.affine();
        let corners =
            [(0.0, 0.0), (x.w, 0.0), (0.0, x.h), (x.w, x.h)].map(|(px, py)| view.to_screen(xa * craft::behavior::kurbo::Point::new(px, py)));
        let rect = Rect::from_points(&corners);
        // The bar takes the focus (Tab); a code block's "Edit code" button lets the keys scroll too.
        let bar_focus = bar_id((f.doc_uid, id));
        let focus = [bar_focus, if e.code && !e.console { crate::show_code::target_id(f.doc_uid, id) } else { bar_focus }];
        let name = format!("{} {}", tl!("Scroll"), crate::labels::label_of(shape));
        let mut moved = bar(ui, rect, &e, (f.doc_uid, id), rect, &name);
        let focused = ui.ctx().memory(|m| focus.iter().any(|f| m.has_focus(*f)));
        if focused {
            let painter = ui.painter();
            painter.rect_stroke(rect.expand(2.0), 4.0, egui::Stroke::new(3.0, ui.visuals().selection.bg_fill), egui::StrokeKind::Outside);
            if let Some(k) = key_move(ui, &e) {
                moved = Some(k);
            }
        }
        shown.push((id, rect, focus));
        if let Some(pos) = moved.filter(|p| (p - e.pos).abs() > 1e-3) {
            let m = Move { uid: f.doc_uid, slide: f.state.slide, id, code: e.code, pos, console: e.console.then_some(e.max) };
            with(|s| {
                s.queue.retain(|q| !(q.uid == m.uid && q.id == m.id));
                s.queue.push(m);
            });
            ui.ctx().request_repaint();
        }
    }
    with(|s| {
        s.shown = shown;
        s.ctx = Some(ui.ctx().clone());
    });
}

/// The position the arrow and page keys move `e` to.
fn key_move(ui: &mut Ui, e: &Extent) -> Option<f64> {
    let line = if e.code { 1.0 } else { e.window / 10.0 };
    ui.input(|i| {
        let step = [
            (egui::Key::ArrowDown, line),
            (egui::Key::ArrowUp, -line),
            (egui::Key::PageDown, e.window * 0.9),
            (egui::Key::PageUp, -e.window * 0.9),
            (egui::Key::End, e.max),
            (egui::Key::Home, -e.max),
        ];
        step.iter().find(|(k, _)| i.key_pressed(*k)).map(|(_, d)| (e.pos + d).clamp(0.0, e.max))
    })
}

/// Keep the show where it was when the frame's wheel or keys scroll an element instead.
pub(crate) fn show_step(step: &mut ShowStep<'_>) {
    if step.state == step.before {
        return;
    }
    let (shown, ctx) = with(|s| (s.shown.clone(), s.ctx.clone()));
    let Some(ctx) = ctx else { return };
    let (pointer, dy, keys) = ctx.input(|i| {
        let keys = [egui::Key::ArrowDown, egui::Key::ArrowUp, egui::Key::PageDown, egui::Key::PageUp, egui::Key::Home, egui::Key::End]
            .iter()
            .any(|k| i.key_pressed(*k));
        let (lines, points) = wheel(i);
        (i.pointer.hover_pos(), lines + points, keys)
    });
    let wheel = dy != 0.0 && pointer.is_some_and(|p| shown.iter().any(|(_, r, _)| r.contains(p)));
    let key = keys && shown.iter().any(|(_, _, focus)| ctx.memory(|m| focus.iter().any(|f| m.has_focus(*f))));
    if wheel || key || (scrolled_only(&ctx) && !crate::look::current().wheel_turns) {
        *step.state = step.before.clone();
        step.actions.clear();
    }
}

/// The frame had a wheel or touchpad scroll and no key or button press (raw input: the show takes
/// wheel notches out of `events`): only keys and clicks
/// turn slides then (D-096).
fn scrolled_only(ctx: &egui::Context) -> bool {
    ctx.input(|i| {
        let wheel = i.raw.events.iter().any(|e| matches!(e, egui::Event::MouseWheel { .. }));
        let pressed =
            i.raw.events.iter().any(|e| matches!(e, egui::Event::Key { pressed: true, .. } | egui::Event::PointerButton { pressed: true, .. }));
        wheel && !pressed
    })
}

/// Save the show's moves on the editor's copy, and put the saved positions back when it ends.
pub(crate) fn frame(app: &mut SlideApp) {
    let showing = app.show.is_some().then(|| app.session.active().map(|d| d.uid)).flatten();
    let (queue, ended) = with(|s| {
        let ended = match (s.show, showing) {
            (None, Some(uid)) => {
                s.show = Some(uid);
                None
            }
            (Some(was), None) => {
                s.show = None;
                s.ctx = None;
                s.shown.clear();
                let _ = was;
                Some(std::mem::take(&mut s.originals))
            }
            _ => None,
        };
        (std::mem::take(&mut s.queue), ended)
    });
    for (uid, id, by) in with(|s| std::mem::take(&mut s.sizes)) {
        if app.session.active().is_some_and(|d| d.uid == uid)
            && let Err(e) = app.session.execute("edu.textSize", &json!({"id": id, "by": by}))
        {
            app.set_status(e.to_string());
        }
    }
    for m in queue {
        let Some(d) = app.session.active().filter(|d| d.uid == m.uid) else { continue };
        let Ok(cx) = Context::of(&d.doc) else { continue };
        let before = d.doc.slides.get(m.slide).and_then(|s| s.shapes.iter().find(|x| x.id.0 == m.id)).and_then(|x| extent(&d.doc, &cx, x));
        let _ = app.session.execute("slide.go", &json!({"index": m.slide}));
        let (cmd, params) = command(&m);
        if app.session.execute(cmd, &params).is_ok()
            && let Some(b) = before
        {
            with(|s| {
                s.originals.entry(m.id).or_insert((m.slide, Move { pos: b.pos, ..m }));
            });
        }
    }
    for (_, (slide, m)) in ended.unwrap_or_default() {
        let _ = app.session.execute("slide.go", &json!({"index": slide}));
        let (cmd, params) = command(&m);
        let _ = app.session.execute(cmd, &params);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_shorter_than_its_window_has_no_bar_and_a_longer_one_keeps_its_position_in_range() {
        assert!(text_extent(0.0, 120.0, 40.0).is_none());
        let e = text_extent(500.0, 120.0, 300.0).unwrap();
        assert!(e.pos <= e.max && e.max < e.content);
    }
}
