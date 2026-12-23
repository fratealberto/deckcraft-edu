//! # console — runs in the window: live output, input, Run and Stop (F5, D-053)
//!
//! ## What it does
//! - [`canvas`] draws, over each console whose code is running, the run's output as it comes
//!   (the last lines that fit, with the console's colours); while the program reads input, a
//!   field at the console's bottom sends a line on Enter (one console at a time).
//! - [`frame`] stores the output of runs that ended in their console (`edu.runOutput {store}`),
//!   so the slide keeps it, and [`leave`] stops every run when the app closes.
//! - [`error_bands`] / [`paint_bands`] mark, in the code block, the line where the last run
//!   failed (from its traceback), in the editor and in the show, while the code is unchanged.
//! - [`run_selected`] / [`stop_selected`] run or stop the selected code block or console
//!   (Edu tab, context menu, Code Block pane).
//!
//! ## Libraries used and why
//! `egui` painting for the live text (the stored output is a picture like any element), `craft`
//! text field for input.
//!
//! ## Rust concepts used here
//! - `ctx.request_repaint_after` keeps frames coming while a program runs, though nothing moves.

use craft::behavior::kurbo::Point;
use craft::i18n::Word;
use craft::ui::canvas::CanvasSpace;
use craft::ui::contract::{Bind, Props as _, Show as _};
use craft::ui::menu::MenuItem;
use craft::ui::text::TextField;
use deckcraft_engine::model::{Presentation, Shape, ShapeId, Xfrm};
use deckcraft_ui_egui::{SlideApp, tl};
use edu_code::kind::CodeData;
use edu_console::kind::{self, ConsoleData};
use edu_core::element;
use edu_core::settings::Context;
use edu_tools::run::{self, Stream};
use egui::{Color32, FontId, Pos2, Rect, Ui, pos2, vec2};
use serde_json::json;

/// How often a running console is redrawn.
const REPAINT: std::time::Duration = std::time::Duration::from_millis(100);

fn rgb([r, g, b]: [u8; 3]) -> Color32 {
    Color32::from_rgb(r, g, b)
}

/// The console data of `shape`, if it is one.
fn console(shape: &Shape) -> Option<ConsoleData> {
    let e = element::read(shape).ok()??;
    (e.kind == kind::KIND).then(|| serde_json::from_value(e.data).ok()).flatten()
}

/// The selected code block or console, alone.
fn selected_runnable(app: &SlideApp) -> Option<(u32, bool)> {
    let d = app.session.active()?;
    let [shape] = d.selected_shapes()[..] else { return None };
    let e = element::read(shape).ok()??;
    match e.kind.as_str() {
        edu_code::kind::KIND => Some((shape.id.0, false)),
        kind::KIND => Some((shape.id.0, true)),
        _ => None,
    }
}

/// The console of the selection (itself, or the selected block's) and its run, if running.
fn selected_run(app: &SlideApp) -> Option<(u32, u64)> {
    let d = app.session.active()?;
    let (id, is_console) = selected_runnable(app)?;
    let console_id =
        if is_console { id } else { d.current_slide()?.shapes.iter().find(|x| console(x).is_some_and(|c| c.source == id)).map(|x| x.id.0)? };
    let run = edu_console::run_of(d.uid, console_id)?;
    run::snapshot(run).filter(|s| !s.state.finished()).map(|_| (console_id, run))
}

pub(crate) fn can_run(app: &SlideApp) -> bool {
    selected_runnable(app).is_some() && selected_run(app).is_none()
}

pub(crate) fn can_stop(app: &SlideApp) -> bool {
    selected_run(app).is_some()
}

/// The selected code block, alone.
pub(crate) fn selected_block(app: &SlideApp) -> Option<u32> {
    selected_runnable(app).filter(|(_, is_console)| !is_console).map(|(id, _)| id)
}

/// Add an empty figure for the selected code block (its next run fills it).
pub(crate) fn insert_figure(app: &mut SlideApp) {
    if let Some(id) = selected_block(app)
        && let Err(e) = app.run("edu.insertFigure", json!({"id": id}))
    {
        app.set_status(e);
    }
}

pub(crate) fn run_selected(app: &mut SlideApp) {
    if let Some((id, _)) = selected_runnable(app)
        && let Err(e) = app.run("edu.run", json!({"id": id}))
    {
        app.set_status(e);
    }
}

pub(crate) fn stop_selected(app: &mut SlideApp) {
    if let Some((console_id, _)) = selected_run(app)
        && let Err(e) = app.run("edu.stopRun", json!({"id": console_id}))
    {
        app.set_status(e);
    }
}

pub(crate) fn menu(app: &mut SlideApp, ui: &mut Ui) {
    if can_run(app) && MenuItem::new(Word::plain(tl!("Run Code"))).show(ui).response.clicked() {
        run_selected(app);
        ui.close();
    }
    if can_stop(app) && MenuItem::new(Word::plain(tl!("Stop Run"))).show(ui).response.clicked() {
        stop_selected(app);
        ui.close();
    }
    if selected_block(app).is_some() && MenuItem::new(Word::plain(tl!("Insert Figure"))).show(ui).response.clicked() {
        insert_figure(app);
        ui.close();
    }
}

/// Store the output of runs that ended.
pub(crate) fn frame(app: &mut SlideApp) {
    let Some(uid) = app.session.active().map(|d| d.uid) else { return };
    for id in edu_console::finished(uid) {
        // The console may have been deleted meanwhile: then there is nothing to store.
        let _ = app.run("edu.runOutput", json!({"id": id, "store": true}));
    }
}

pub(crate) fn leave() {
    run::stop_all();
}

/// The code lines where the last runs on slide `index` failed: (block's box, band top, height), in
/// the block's points. Only while the block still holds the code that ran.
pub(crate) fn error_bands(doc: &Presentation, index: usize) -> Vec<(Xfrm, f64, f64)> {
    let Some(slide) = doc.slides.get(index) else { return vec![] };
    let Ok(cx) = Context::of(doc) else { return vec![] };
    slide
        .shapes
        .iter()
        .filter_map(|shape| {
            let c = console(shape)?;
            let line = c.error_line?;
            let block = slide.shapes.iter().find(|x| x.id.0 == c.source)?;
            let e = element::read(block).ok()??;
            let code: CodeData = (e.kind == edu_code::kind::KIND).then(|| serde_json::from_value(e.data).ok())??;
            (c.code_hash.as_deref() == Some(edu_code::file::hash(&code.text).as_str())).then_some(())?;
            let (top, h) = edu_code::kind::line_band(&code, &cx, line)?;
            Some((block.xfrm?, top, h))
        })
        .collect()
}

/// Paint `bands` (see [`error_bands`]) in the console's error colour.
pub(crate) fn paint_bands(ui: &Ui, view: &craft::behavior::CanvasView, bands: &[(Xfrm, f64, f64)]) {
    let [r, g, b] = kind::ERROR;
    for (x, top, h) in bands {
        let a = x.affine();
        let corners = [(0.0, *top), (x.w, *top), (0.0, top + h), (x.w, top + h)].map(|(px, py)| view.to_screen(a * Point::new(px, py)));
        let band = Rect::from_points(&corners);
        let painter = ui.painter();
        painter.rect_filled(band, 0.0, Color32::from_rgba_unmultiplied(r, g, b, 70));
        painter.rect_filled(Rect::from_min_size(band.min, vec2(4.0, band.height())), 0.0, rgb(kind::ERROR));
    }
}

pub(crate) fn canvas(app: &mut SlideApp, ui: &mut Ui, space: &CanvasSpace) {
    let Some(d) = app.session.active() else { return };
    let uid = d.uid;
    paint_bands(ui, &space.view, &error_bands(&d.doc, d.selection.slide));
    let Some(slide) = d.current_slide() else { return };
    let mut input = None;
    for shape in &slide.shapes {
        let Some(data) = console(shape) else { continue };
        let Some(run) = edu_console::run_of(uid, shape.id.0) else { continue };
        let Some(snap) = run::snapshot(run) else { continue };
        crate::news::announce(ui.ctx(), &snap);
        let x = deckcraft_engine::cmd::xfrm_of(&d.doc, &d.selection, shape);
        let a = x.affine();
        let corners = [(0.0, 0.0), (x.w, 0.0), (0.0, x.h), (x.w, x.h)].map(|(px, py)| space.view.to_screen(a * Point::new(px, py)));
        let rect = Rect::from_points(&corners);
        let scale = f64::from((space.view.to_screen(a * Point::new(1.0, 0.0)) - space.view.to_screen(a * Point::new(0.0, 0.0))).length());
        let running = !snap.state.finished();
        if running {
            ui.ctx().request_repaint_after(REPAINT);
        }
        if running && snap.stdin && input.is_none() {
            input = Some((shape.id, rect, run));
        }
        paint(ui, rect, scale, &data, &snap, running);
    }
    if let Some((id, rect, run)) = input {
        input_field(app, ui, id, rect, run);
    }
}

fn paint(ui: &Ui, rect: Rect, scale: f64, data: &ConsoleData, snap: &run::Snapshot, running: bool) {
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, rgb(kind::BACKGROUND));
    let size = (data.size_pt.unwrap_or(kind::DEFAULT_SIZE_PT) * scale).max(4.0) as f32;
    let font = FontId::monospace(size);
    let pitch = size * 1.2;
    let pad = size * 0.5;
    let status = if running { format!("● {} · {:.1} s", tl!("running"), snap.elapsed.as_secs_f64()) } else { String::new() };
    let mut lines: Vec<(Color32, &str)> = snap
        .lines
        .iter()
        .map(|(k, t)| {
            let c = match k {
                Stream::Out => kind::TEXT,
                Stream::Err => kind::ERROR,
                Stream::In => kind::INPUT,
            };
            (rgb(c), t.as_str())
        })
        .collect();
    lines.insert(0, (rgb(kind::INFO), snap.command.as_str()));
    if running {
        lines.push((rgb(kind::INFO), status.as_str()));
    }
    // The last lines that fit, as a terminal scrolls.
    let fit = (((rect.height() - 2.0 * pad) / pitch).floor().max(1.0)) as usize;
    let first = lines.len().saturating_sub(fit);
    for (i, (color, text)) in lines[first..].iter().enumerate() {
        let at: Pos2 = rect.min + vec2(pad, pad + i as f32 * pitch);
        painter.text(at, egui::Align2::LEFT_TOP, *text, font.clone(), *color);
    }
}

fn input_field(app: &mut SlideApp, ui: &mut Ui, id: ShapeId, rect: Rect, run: u64) {
    let key = egui::Id::unique(("edu.console.input", run));
    let mut text = ui.data_mut(|d| d.get_temp::<String>(key).unwrap_or_default());
    let strip = Rect::from_min_max(pos2(rect.min.x, (rect.max.y - 26.0).max(rect.min.y)), rect.max);
    let out = TextField::new(Word::plain(tl!("Program input")), Bind::bound(&mut text)).mono().submits().id(key).show_at(ui, strip);
    if out.submitted {
        if let Err(e) = app.run("edu.sendInput", json!({"id": id.0, "text": text})) {
            app.set_status(e);
        }
        text.clear();
    }
    ui.data_mut(|d| d.insert_temp(key, text));
}
