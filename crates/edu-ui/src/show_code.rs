//! # show_code — edit a code block and run it again during the slide show (F5h, D-071)
//!
//! ## What it does
//! In the slide show, a click on a code block (or Tab to it and Enter) opens an edit field on it.
//! **Run** (or Ctrl+Enter) applies the text and runs the block: its console and figures update
//! as in the editor. **Done** (or Esc) applies the text and closes the field. Leaving the slide
//! applies it too.
//!
//! Beside a block's ▶ (and a console's), a ■ stops its run while it runs, and a pill names the
//! environment the next run uses: a click lists the environments of `tools.toml` to run in
//! instead, for the rest of the show (the deck is not changed).
//!
//! Show edits are temporary: when the show ends, every block changed in it gets its text back at
//! once, and a bar offers **Keep the Changes**, which puts the show's text back in. So a deck saved
//! without an answer keeps the original code. Console output and figures stay, as after any run.
//!
//! ## How
//! The show overlay sees the deck read-only (seam S5), so it only queues what to do; the `frame`
//! hook applies the queue with the usual commands (`slide.go`, `edu.updateCode`, `edu.run`), the
//! same ones the automation interface has. A block is an egui widget that senses clicks, so the
//! show's own click (next step) does not fire on it.
//!
//! ## Rust concepts used here
//! - The hooks are plain `fn`s, so the state between them lives in `static Mutex`es.
//!
//! ## Upstream touch points
//! Seam S5: `Extension::show_overlay` (through `show::overlay`), `frame`, `canvas`; `SlideApp::show`.

use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use craft::behavior::CanvasView;
use craft::behavior::kurbo::Point;
use craft::i18n::Word;
use craft::theme::variant::Tone;
use craft::ui::buttons::Button;
use craft::ui::canvas::CanvasSpace;
use craft::ui::contract::{Bind, Politeness, Props as _, Show as _, ShowContainer as _, Trigger};
use craft::ui::menu::{Menu, MenuItem};
use craft::ui::notices::{Notice, NoticeAction, NoticeLayout};
use craft::ui::runtime::focus::FocusRequest;
use craft::ui::text::TextField;
use deckcraft_engine::model::Shape;
use deckcraft_ui_egui::extensions::ShowFrame;
use deckcraft_ui_egui::{SlideApp, tl};
use edu_code::kind::{self, CodeData};
use edu_core::element;
use egui::{Rect, Ui, vec2};
use serde_json::json;

/// The field open over a block in the show.
#[derive(Clone, Debug)]
struct Edit {
    uid: u64,
    slide: usize,
    id: u32,
    text: String,
    language: String,
    /// The text when the field opened, to tell whether it changed.
    opened: String,
    shown: bool,
    /// Screen pixels of the block's code font: the field is drawn that large.
    font_px: f32,
}

/// What the `frame` hook does next: apply a text, run the block, or both.
#[derive(Clone, Debug)]
struct Op {
    uid: u64,
    slide: usize,
    id: u32,
    text: Option<String>,
    run: bool,
    /// The environment chosen in the show for this run.
    env: Option<String>,
}

/// A block changed in the show: its slide, its text before the show, its text now.
type Changed = BTreeMap<u32, (usize, String, String)>;

#[derive(Default)]
struct State {
    edit: Option<Edit>,
    queue: Vec<Op>,
    /// Document shown → its blocks changed in this show.
    changed: Option<(u64, Changed)>,
    /// After the show: the document and the show's texts, offered back (`Keep the Changes`).
    offer: Option<(u64, Changed)>,
    /// The document of the running show.
    showing: Option<u64>,
    /// A failed run to tell the presenter: block and message, until the time given.
    notice: Option<(u32, String, Option<f64>)>,
    /// Environments chosen in the show, by (document, code block).
    envs: BTreeMap<(u64, u32), String>,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn state() -> MutexGuard<'static, Option<State>> {
    let mut s = STATE.lock().unwrap_or_else(PoisonError::into_inner);
    s.get_or_insert_with(State::default);
    s
}

/// Run `id` once the deck's tools are accepted (the console's trust request).
pub(crate) fn run_later(uid: u64, slide: usize, id: u32) {
    if let Some(s) = state().as_mut() {
        let env = s.envs.get(&(uid, id)).cloned();
        s.queue.push(Op { uid, slide, id, text: None, run: true, env });
    }
}

fn code_of(shape: &Shape) -> Option<CodeData> {
    let e = element::read(shape).ok()??;
    (e.kind == kind::KIND).then(|| serde_json::from_value(e.data).ok()).flatten()
}

/// The focus target of code block `id` in the show (its "Edit code" button).
pub(crate) fn target_id(uid: u64, id: u32) -> egui::Id {
    egui::Id::unique("edu.show.code").with((uid, id))
}

fn screen_rect(view: &CanvasView, x: deckcraft_engine::model::Xfrm) -> Rect {
    let a = x.affine();
    let corners = [(0.0, 0.0), (x.w, 0.0), (0.0, x.h), (x.w, x.h)].map(|(px, py)| view.to_screen(a * Point::new(px, py)));
    Rect::from_points(&corners)
}

/// Queue the field's text when it changed, and a run when asked.
fn close(s: &mut State, e: &Edit, run: bool) {
    let text = (e.text != e.opened).then(|| e.text.clone());
    if text.is_some() || run {
        let env = s.envs.get(&(e.uid, e.id)).cloned();
        s.queue.push(Op { uid: e.uid, slide: e.slide, id: e.id, text, run, env });
    }
}

/// The show overlay: blocks as targets, the open field and its Run / Done buttons.
pub(crate) fn overlay(ui: &mut Ui, view: &CanvasView, f: &ShowFrame<'_>) {
    let Some(slide) = f.doc.slides.get(f.state.slide) else { return };
    let mut guard = state();
    let Some(s) = guard.as_mut() else { return };
    // The field of another slide or deck: apply what was typed.
    if let Some(e) = s.edit.take() {
        if e.uid == f.doc_uid && e.slide == f.state.slide {
            s.edit = Some(e);
        } else {
            close(s, &e, false);
        }
    }
    let now = ui.input(|i| i.time);
    let timeline = deckcraft_anim::ShowState::timeline(f.doc, f.state.slide);
    let (plays, stamps) = (f.state.trigger_plays(), f.state.trigger_stamps());
    for shape in &slide.shapes {
        let data = code_of(shape);
        let console = is_console(shape);
        if data.is_none() && !console {
            continue;
        }
        let a = timeline.state_ordered(shape.id, None, f.state.step, 0.0, &plays, &stamps);
        // A console closed in the show is hidden: no buttons on it.
        let Some(x) = shape.xfrm.filter(|_| a.visible && a.opacity > 0.0 && !shape.hidden) else { continue };
        let rect = screen_rect(view, x);
        let id = shape.id.0;
        let label = crate::labels::label_of(shape);
        let Some(data) = data else {
            // A console runs its block again (UX23).
            let block = element::read(shape)
                .ok()
                .flatten()
                .and_then(|e| serde_json::from_value::<edu_console::kind::ConsoleData>(e.data).ok())
                .map_or(id, |c| c.source);
            let live = edu_console::running(f.doc_uid).into_iter().find(|r| r.console == id).map(|r| r.run);
            if run_badge(ui, rect, (f.doc_uid, id), &format!("{} {label}", tl!("Run again"))) {
                let env = s.envs.get(&(f.doc_uid, block)).cloned();
                s.queue.push(Op { uid: f.doc_uid, slide: f.state.slide, id, text: None, run: true, env });
            }
            side_badges(ui, s, rect, (f.doc_uid, id), block, &label, live);
            paint_notice(ui, s, id, rect, now);
            continue;
        };
        if let Some(mut e) = s.edit.take_if(|e| e.id == id) {
            let (run, done) = field(ui, rect, &mut e);
            if run || done {
                close(s, &e, run);
                if run {
                    // The field stays open on the new text: the next run compares with it.
                    e.opened = e.text.clone();
                    s.edit = Some(e);
                }
            } else {
                s.edit = Some(e);
            }
        } else {
            let response = ui.interact(rect, target_id(f.doc_uid, id), egui::Sense::click());
            let name = format!("{} {label}", tl!("Edit code"));
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
            let enter = response.has_focus() && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
            if response.has_focus() {
                let painter = ui.painter();
                painter.rect_stroke(rect.expand(2.0), 4.0, egui::Stroke::new(3.0, egui::Color32::BLACK), egui::StrokeKind::Outside);
                painter.rect_stroke(rect.expand(5.0), 4.0, egui::Stroke::new(3.0, ui.visuals().selection.bg_fill), egui::StrokeKind::Outside);
            }
            if response.clicked() || enter {
                if let Some(old) = s.edit.take() {
                    close(s, &old, false);
                }
                s.edit = Some(Edit {
                    uid: f.doc_uid,
                    slide: f.state.slide,
                    id,
                    text: data.text.clone(),
                    language: data.language.clone(),
                    opened: data.text.clone(),
                    shown: false,
                    font_px: font_px(f.doc, &data, rect.width() / x.w.max(1.0) as f32),
                });
            }
            // Its own button, on top of the block: runs without opening the field (UX23).
            if runnable(&data) {
                if run_badge(ui, rect, (f.doc_uid, id), &format!("{} {label}", tl!("Run"))) {
                    let env = s.envs.get(&(f.doc_uid, id)).cloned();
                    s.queue.push(Op { uid: f.doc_uid, slide: f.state.slide, id, text: None, run: true, env });
                }
                let live = edu_console::running(f.doc_uid).into_iter().find(|r| r.block == id).map(|r| r.run);
                side_badges(ui, s, rect, (f.doc_uid, id), id, &label, live);
            }
        }
        paint_notice(ui, s, id, rect, now);
    }
    // The block went away (an animation hid it): apply what was typed.
    if let Some(e) = s.edit.take_if(|e| !slide.shapes.iter().any(|x| x.id.0 == e.id)) {
        close(s, &e, false);
    }
}

/// The block's code font on screen: its size in points times the view's points-to-pixels.
fn font_px(doc: &deckcraft_engine::model::Presentation, data: &CodeData, px_per_pt: f32) -> f32 {
    let style = edu_core::settings::Settings::read(doc).ok().and_then(|s| data.style.resolve(&s).ok()).unwrap_or_else(|| data.style.clone());
    kind::drawn_size(data, &style) as f32 * px_per_pt
}

/// The window's monospace size, which the field is drawn at before scaling.
const FIELD_PX: f32 = 13.0;

/// A run that could not start, under its element for a while.
fn paint_notice(ui: &Ui, s: &mut State, id: u32, rect: Rect, now: f64) {
    if !s.notice.as_ref().is_some_and(|(nid, ..)| *nid == id) {
        return;
    }
    let until = s.notice.as_mut().map_or(now, |n| *n.2.get_or_insert(now + 6.0));
    let text = s.notice.as_ref().map(|n| n.1.clone()).unwrap_or_default();
    if now > until {
        s.notice = None;
        return;
    }
    let painter = ui.painter();
    let ink = ui.visuals().error_fg_color;
    let galley = painter.layout(text, egui::FontId::proportional(16.0), ink, rect.width().max(300.0));
    let at = egui::pos2(rect.min.x, rect.max.y + 44.0);
    painter.rect_filled(Rect::from_min_size(at, galley.size()).expand(6.0), 4.0, ui.visuals().extreme_bg_color);
    painter.galley(at, galley, ink);
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
}

fn is_console(shape: &Shape) -> bool {
    element::read(shape).ok().flatten().is_some_and(|e| e.kind == edu_console::kind::KIND)
}

/// Whether a block names a language a runner could take (plain text has none).
fn runnable(data: &CodeData) -> bool {
    !matches!(data.language.as_str(), "" | "text" | "plain" | "plaintext")
}

/// The side of the badges on an element `rect` on screen.
fn badge_side(rect: Rect) -> f32 {
    (rect.height() * 0.12).clamp(28.0, 44.0)
}

/// The ■ Stop badge left of the ▶ (while `live` runs) and the environment pill left of both, on
/// the element at `rect`, for code block `block`.
fn side_badges(ui: &mut Ui, s: &mut State, rect: Rect, salt: (u64, u32), block: u32, label: &str, live: Option<u64>) {
    if rect.width() < 60.0 {
        return;
    }
    let side = badge_side(rect);
    let mut right = rect.max.x - side - 8.0 - 6.0;
    if let Some(run) = live {
        let at = Rect::from_min_size(egui::pos2(right - side, rect.min.y + 8.0), vec2(side, side));
        if badge(ui, at, ("edu.show.code.stop", salt), &format!("{} {label}", tl!("Stop")), Glyph::Stop) {
            edu_tools::run::stop(run);
        }
        right = at.min.x - 6.0;
    }
    let chosen = s.envs.get(&(salt.0, block)).cloned();
    let text = chosen.clone().unwrap_or_else(|| tl!("Environment").to_string());
    let font = egui::FontId::proportional(side * 0.42);
    let [r, g, b] = edu_console::launch::FACE;
    let [lr, lg, lb] = edu_console::launch::LABEL;
    let ink = egui::Color32::from_rgb(lr, lg, lb);
    let galley = ui.painter().layout_no_wrap(format!("{text} ▾"), font, ink);
    let w = (galley.size().x + side * 0.7).min(rect.width() * 0.5);
    let at = Rect::from_min_size(egui::pos2(right - w, rect.min.y + 8.0), vec2(w, side));
    let response = ui.interact(at, egui::Id::unique("edu.show.code.env").with(salt), egui::Sense::click());
    let name = format!("{} {label}: {text}", tl!("Run in Environment"));
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, &name));
    let face = egui::Color32::from_rgb(r, g, b);
    let face = if response.hovered() { face.gamma_multiply(1.2) } else { face };
    let painter = ui.painter();
    painter.rect_filled(at, side / 2.0, face);
    painter.with_clip_rect(at.shrink(4.0)).galley(egui::pos2(at.min.x + side * 0.35, at.center().y - galley.size().y / 2.0), galley, ink);
    if response.has_focus() {
        painter.rect_stroke(at.expand(3.0), side / 2.0, egui::Stroke::new(3.0, ui.visuals().selection.bg_fill), egui::StrokeKind::Outside);
    }
    if response.hovered() {
        response.clone().on_hover_text(tl!("The environment the next run uses, for this show"));
    }
    Menu::new(tl!("Run in Environment")).opened_by(&response, Trigger::Click).show(ui, |ui, cx| {
        if MenuItem::new(Word::plain(tl!("As the Block Says"))).radio_mark(chosen.is_none()).show(ui).response.clicked() {
            s.envs.remove(&(salt.0, block));
            cx.request_close();
        }
        let tools = edu_tools::config::load().map(|t| t.envs).unwrap_or_default();
        if tools.is_empty() {
            MenuItem::new(Word::plain(tl!("tools.toml lists no environment"))).enabled(false).show(ui);
        }
        for (env, e) in tools {
            let shown = if e.label.is_empty() { env.clone() } else { format!("{env} — {}", e.label) };
            if MenuItem::new(shown).radio_mark(chosen.as_deref() == Some(env.as_str())).show(ui).response.clicked() {
                s.envs.insert((salt.0, block), env);
                cx.request_close();
            }
        }
    });
}

/// What a round badge shows.
#[derive(Clone, Copy)]
enum Glyph {
    Play,
    Stop,
}

/// A ▶ button inside the element's top-right corner, named `name`, in the launch buttons' colours
/// so it reads on any slide; true when clicked, or on Enter while it has the focus.
pub(crate) fn run_badge(ui: &mut Ui, rect: Rect, salt: (u64, u32), name: &str) -> bool {
    // A small rect is the button itself; a large one is the element it sits in.
    let side = if rect.width() < 60.0 { rect.width() } else { badge_side(rect) };
    let at = if rect.width() < 60.0 { rect } else { Rect::from_min_size(egui::pos2(rect.max.x - side - 8.0, rect.min.y + 8.0), vec2(side, side)) };
    badge(ui, at, ("edu.show.code.badge", salt), name, Glyph::Play)
}

/// A round badge at `at` showing `glyph`; true when clicked, or on Enter while it has the focus.
fn badge(ui: &mut Ui, at: Rect, salt: (&str, (u64, u32)), name: &str, glyph: Glyph) -> bool {
    let side = at.width();
    let response = ui.interact(at, egui::Id::unique(salt.0).with(salt.1), egui::Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    let [r, g, b] = edu_console::launch::FACE;
    let [lr, lg, lb] = edu_console::launch::LABEL;
    let face = egui::Color32::from_rgb(r, g, b);
    let face = if response.hovered() { face.gamma_multiply(1.2) } else { face };
    let painter = ui.painter();
    painter.circle_filled(at.center(), side / 2.0, face);
    let c = at.center();
    let t = side * 0.22;
    let ink = egui::Color32::from_rgb(lr, lg, lb);
    match glyph {
        Glyph::Play => {
            let tri = vec![egui::pos2(c.x - t * 0.8, c.y - t), egui::pos2(c.x - t * 0.8, c.y + t), egui::pos2(c.x + t, c.y)];
            painter.add(egui::Shape::convex_polygon(tri, ink, egui::Stroke::NONE));
        }
        Glyph::Stop => {
            painter.rect_filled(Rect::from_center_size(c, vec2(t * 1.7, t * 1.7)), 2.0, ink);
        }
    }
    if response.has_focus() {
        painter.circle_stroke(at.center(), side / 2.0 + 3.0, egui::Stroke::new(3.0, ui.visuals().selection.bg_fill));
    }
    let enter = response.has_focus() && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
    if response.hovered() {
        response.clone().on_hover_text(name);
    }
    response.clicked() || enter
}

/// The edit field over the block, with Run and Done in its top corner: (run, done). The field is
/// laid out at the window's text size in its own layer, scaled to the block's code size, so
/// it reads like the slide (egui scales the drawing and the pointer of a transformed layer).
fn field(ui: &mut Ui, rect: Rect, e: &mut Edit) -> (bool, bool) {
    let scale = (e.font_px / FIELD_PX).clamp(1.0, 4.0);
    let area_id = egui::Id::unique(("edu.show.code.area", e.uid, e.id));
    let local = Rect::from_min_size((rect.min.to_vec2() / scale).to_pos2(), rect.size() / scale);
    let ctx = ui.ctx().clone();
    // Ctrl+Enter runs; taken before the field, so it doesn't add a line.
    let run_key = ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Enter));
    let inner = egui::Area::new(area_id).order(egui::Order::Foreground).fixed_pos(local.min).show(&ctx, |ui| {
        let language = e.language.clone();
        let lines = e.text.lines().count().clamp(2, 60);
        let mut field = TextField::new(Word::plain(tl!("Code on Slide")), Bind::bound(&mut e.text))
            .mono()
            .lines(lines)
            .keeps_on_escape()
            .color_ranges(move |text| crate::overlay::inks(text, &language))
            .id(egui::Id::unique(("edu.show.code.field", e.uid, e.id)));
        if !e.shown {
            field = field.request_focus(FocusRequest::Take);
            e.shown = true;
        }
        let out = field.show_at(ui, local);
        let h = 24.0;
        let done_at = Rect::from_min_size(egui::pos2(local.max.x - 116.0 - 4.0, local.min.y + 4.0), vec2(116.0, h));
        let run_at = Rect::from_min_size(egui::pos2(done_at.min.x - 136.0 - 6.0, local.min.y + 4.0), vec2(136.0, h));
        let run = Button::new(tl!("Run (Ctrl+Enter)")).id_salt(("edu.show.code.run", e.id)).show_at(ui, run_at).clicked();
        let done = Button::new(tl!("Done (Esc)")).id_salt(("edu.show.code.done", e.id)).show_at(ui, done_at).clicked();
        (run, done || out.escaped)
    });
    ctx.set_transform_layer(inner.response.layer_id, egui::emath::TSTransform::from_scaling(scale));
    let (run, done) = inner.inner;
    (run || run_key, done)
}

/// The `frame` hook: apply the queue; at the show's end put the code back and offer the changes.
pub(crate) fn frame(app: &mut SlideApp) {
    let showing = app.show.is_some();
    let uid = app.session.active().map(|d| d.uid);
    let (queue, ended) = {
        let mut guard = state();
        let Some(s) = guard.as_mut() else { return };
        let ended = match (s.showing, showing) {
            (None, true) => {
                s.showing = uid;
                s.offer = None;
                None
            }
            (Some(was), false) => {
                s.showing = None;
                s.envs.clear();
                // Code runs live until the show ends (D-073).
                crate::programs::stop_code_runs(was);
                if let Some(e) = s.edit.take() {
                    close(s, &e, false);
                }
                Some(was)
            }
            _ => None,
        };
        (std::mem::take(&mut s.queue), ended)
    };
    for op in queue {
        apply(app, op);
    }
    if let Some(was) = ended {
        restore(app, was);
    }
}

/// One queued step, on the editor's copy of the deck.
fn apply(app: &mut SlideApp, op: Op) {
    let Some(d) = app.session.active().filter(|d| d.uid == op.uid) else { return };
    let before = d.doc.slides.get(op.slide).and_then(|s| s.shapes.iter().find(|x| x.id.0 == op.id)).and_then(code_of).map(|c| c.text);
    let _ = app.session.execute("slide.go", &json!({"index": op.slide}));
    if let Some(text) = &op.text {
        if let Err(e) = app.session.execute("edu.updateCode", &json!({"id": op.id, "text": text})) {
            notify(op.id, e.to_string());
            return;
        }
        let mut guard = state();
        if let Some(s) = guard.as_mut() {
            let (_, changed) = s.changed.get_or_insert_with(|| (op.uid, Changed::new()));
            let original = changed.get(&op.id).map(|(_, o, _)| o.clone()).or(before).unwrap_or_default();
            changed.insert(op.id, (op.slide, original, text.clone()));
        }
    }
    let params = match &op.env {
        Some(env) => json!({"id": op.id, "env": env}),
        None => json!({"id": op.id}),
    };
    if op.run
        && let Err(e) = app.session.execute("edu.run", &params)
    {
        let pending = app.session.active().map(|d| edu_console::deck_tools::pending(d.uid, &d.doc)).unwrap_or_default();
        if pending.is_empty() {
            notify(op.id, e.to_string());
        } else {
            crate::repl::ask_trust(pending, crate::repl::Retry::Code(op.uid, op.id));
        }
    }
}

fn notify(id: u32, text: String) {
    if let Some(s) = state().as_mut() {
        s.notice = Some((id, text, None));
    }
}

/// Put the code changed in the show of `uid` back as it was, and keep the show's text to offer.
fn restore(app: &mut SlideApp, uid: u64) {
    let changed = {
        let mut guard = state();
        let Some(s) = guard.as_mut() else { return };
        match s.changed.take() {
            Some((u, c)) if u == uid && !c.is_empty() => c,
            _ => return,
        }
    };
    if !write(app, uid, &changed, |(_, original, _)| original) {
        return;
    }
    if let Some(s) = state().as_mut() {
        s.offer = Some((uid, changed));
    }
}

/// Write one of each block's texts (picked by `pick`), then go back to the slide shown before.
fn write(app: &mut SlideApp, uid: u64, changed: &Changed, pick: impl Fn(&(usize, String, String)) -> &String) -> bool {
    let Some(back) = app.session.active().filter(|d| d.uid == uid).map(|d| d.selection.slide) else { return false };
    for (id, entry) in changed {
        let _ = app.session.execute("slide.go", &json!({"index": entry.0}));
        if let Err(e) = app.session.execute("edu.updateCode", &json!({"id": id, "text": pick(entry)})) {
            app.set_status(e.to_string());
        }
    }
    let _ = app.session.execute("slide.go", &json!({"index": back}));
    true
}

/// The canvas hook: after a show that changed code, offer to keep the changes.
pub(crate) fn canvas(app: &mut SlideApp, ui: &mut Ui, _: &CanvasSpace) {
    let Some(uid) = app.session.active().map(|d| d.uid) else { return };
    let n = state().as_ref().and_then(|s| s.offer.as_ref()).filter(|(u, _)| *u == uid).map(|(_, c)| c.len());
    let Some(n) = n else { return };
    let mut notice = Notice::new(
        Tone::Info,
        Word::plain(tl!("The code changed during the slide show was put back as it was. Keep the changes to use them in the presentation.")),
    )
    .layout(NoticeLayout::Bar)
    .title(format!("{} {n}", tl!("Code blocks changed in the show:")))
    .action(NoticeAction::new(Word::plain(tl!("Keep the Changes"))))
    .dismiss()
    .announce(Politeness::Polite);
    let room = ui.clip_rect();
    let size = notice.measure_in(ui, craft::behavior::Proposal::Width(room.width()));
    let out = notice.show_at(ui, Rect::from_min_size(room.min, vec2(room.width(), size.y)));
    if out.action.is_none() && !out.dismissed {
        return;
    }
    let offer = state().as_mut().and_then(|s| s.offer.take());
    if out.action.is_some()
        && let Some((uid, changed)) = offer
        && write(app, uid, &changed, |(_, _, now)| now)
    {
        app.set_status(tl!("The code changed in the slide show is kept."));
    }
}
