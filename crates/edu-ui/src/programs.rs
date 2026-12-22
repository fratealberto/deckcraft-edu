//! # programs — the running programs during the slide show, and how long they live (F5j, D-073)
//!
//! ## What it does
//! - The show bar gets a **Programs** toggle: a panel over the slide lists every program the deck
//!   has running (code runs, launch buttons, the interactive console) with its label, command and
//!   time, and a **Stop** button for each.
//! - Code runs obey their block's `timeout_s`: `0` stops the run when the show leaves the block's
//!   slide (the runner stops a run after N seconds by itself). Every code run stops when the show
//!   ends (`show_code::frame` calls [`stop_code_runs`]).
//!
//! ## How
//! The show bar hook gets no document, so the overlay pass (which has it) gathers the list into a
//! static each frame and the bar only reads its length. Stopping a program is not a change of the
//! deck, so the panel stops it directly, as the launch buttons do.
//!
//! ## Upstream touch points
//! Seam S5: `Extension::show_bar` and `show_overlay`.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};

use craft::behavior::CanvasView;
use craft::behavior::kurbo::Point;
use craft::theme::Mode;
use craft::ui::buttons::{Button, ToggleButton};
use craft::ui::contract::{Bind, Props as _, Show as _, ShowContainer as _, ThemeScope};
use craft::ui::layout_components::Stack;
use deckcraft_engine::model::Presentation;
use deckcraft_ui_egui::extensions::ShowFrame;
use deckcraft_ui_egui::tl;
use edu_core::element;
use edu_tools::run;
use egui::{Rect, Ui, pos2, vec2};

/// A running program as the panel lists it.
#[derive(Clone, Debug)]
struct Program {
    run: u64,
    label: String,
    command: String,
    secs: u64,
}

static LIST: Mutex<Vec<Program>> = Mutex::new(Vec::new());
static OPEN: AtomicBool = AtomicBool::new(false);

/// The show bar's **Programs** toggle, with the number running.
pub(crate) fn show_bar(ui: &mut Ui) {
    let n = LIST.lock().unwrap_or_else(PoisonError::into_inner).len();
    let open = OPEN.load(Ordering::Relaxed);
    let label = if n == 0 { tl!("Programs").to_string() } else { format!("{} ({n})", tl!("Programs")) };
    if ToggleButton::new(label, Bind::given(open && n > 0)).show(ui).clicks > 0 {
        OPEN.store(!open, Ordering::Relaxed);
    }
}

/// The label of shape `id` (its name, `code#1`…), or its id.
fn label_of(doc: &Presentation, id: u32) -> String {
    doc.slides.iter().flat_map(|s| s.shapes.iter()).find(|x| x.id.0 == id).map_or_else(|| format!("#{id}"), crate::labels::label_of)
}

/// The slide shape `id` is on.
fn slide_of(doc: &Presentation, id: u32) -> Option<usize> {
    doc.slides.iter().position(|s| s.shapes.iter().any(|x| x.id.0 == id))
}

fn timeout_of(doc: &Presentation, id: u32) -> Option<u64> {
    let shape = doc.slides.iter().flat_map(|s| s.shapes.iter()).find(|x| x.id.0 == id)?;
    let e = element::read(shape).ok()??;
    (e.kind == edu_code::kind::KIND).then(|| serde_json::from_value::<edu_code::kind::CodeData>(e.data).ok()?.timeout_s).flatten()
}

/// Stop every code run of document `uid` (the show ended).
pub(crate) fn stop_code_runs(uid: u64) {
    for r in edu_console::running(uid) {
        run::stop(r.run);
    }
}

/// The overlay pass: apply `timeout_s = 0`, gather the list, and draw the panel when open.
pub(crate) fn show_overlay(ui: &mut Ui, view: &CanvasView, f: &ShowFrame<'_>) {
    let mut list = Vec::new();
    let mut add = |run: u64, label: String| {
        if let Some(s) = run::snapshot(run) {
            list.push(Program { run, label, command: s.command, secs: s.elapsed.as_secs() });
        }
    };
    for r in edu_console::running(f.doc_uid) {
        // A run of a block that lives only on its slide stops once the show is elsewhere.
        if timeout_of(f.doc, r.block) == Some(0) && slide_of(f.doc, r.block) != Some(f.state.slide) {
            run::stop(r.run);
            continue;
        }
        add(r.run, label_of(f.doc, r.block));
    }
    for (id, r) in edu_console::launch::running_runs(f.doc_uid) {
        add(r, label_of(f.doc, id));
    }
    if let Some(r) = edu_console::repl::current() {
        add(r, tl!("Interactive console").to_string());
    }
    let any = !list.is_empty();
    *LIST.lock().unwrap_or_else(PoisonError::into_inner) = list.clone();
    if any {
        // The times shown tick.
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
    }
    if !OPEN.load(Ordering::Relaxed) || !any {
        return;
    }
    // Top right of the slide, on the show's dark surface like the console.
    let size = &f.doc.slide_size;
    let area = Rect::from_two_pos(view.to_screen(Point::new(0.0, 0.0)), view.to_screen(Point::new(size.width, size.height))).intersect(ui.max_rect());
    // Text grows with the slide, so the list stays readable on a large screen.
    let scale = (area.height() / 720.0).clamp(1.0, 2.0);
    let row_h = 34.0 * scale;
    let w = (area.width() * 0.45).clamp(320.0, 640.0 * scale);
    let rect = Rect::from_min_size(pos2(area.max.x - w - 16.0, area.min.y + 16.0), vec2(w, row_h * (list.len() as f32 + 1.0) + 12.0));
    let mut child = ui.new_child(egui::UiBuilder::new().id_salt("edu.programs").max_rect(ui.max_rect()));
    Stack::new().fill().theme(ThemeScope::new().mode(Mode::Dark)).show(&mut child, |ui, _| {
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 6.0, ui.visuals().extreme_bg_color.gamma_multiply(0.94));
        let text = ui.visuals().text_color();
        let font = egui::FontId::proportional(15.0 * scale);
        painter.text(rect.min + vec2(12.0, 10.0), egui::Align2::LEFT_TOP, tl!("Running programs"), font.clone(), text);
        for (i, p) in list.iter().enumerate() {
            let y = rect.min.y + 6.0 + row_h * (i as f32 + 1.0);
            let stop_at = Rect::from_min_size(pos2(rect.max.x - 84.0, y + 2.0), vec2(72.0, row_h - 6.0));
            let line = format!("{} · {} s · {}", p.label, p.secs, p.command);
            let clip = ui.painter_at(Rect::from_min_max(pos2(rect.min.x + 12.0, y), pos2(stop_at.min.x - 8.0, y + row_h)));
            clip.text(pos2(rect.min.x + 12.0, y + row_h / 2.0 - 2.0), egui::Align2::LEFT_CENTER, line, font.clone(), text);
            if Button::new(tl!("Stop")).id_salt(("edu.programs.stop", p.run)).show_at(ui, stop_at).clicked() {
                run::stop(p.run);
            }
        }
    });
}
