//! # show — step through a code block's highlighted ranges in the slide show (D-040)
//!
//! ## What it does
//! A code block with `interactive` set treats each of its `highlight` ranges as a step of the
//! slide show. On its slide the block first shows no highlight; each advance highlights the next
//! range alone, and after the last one the show moves on. Going back undoes the ranges first. The
//! slide's own animations play before the ranges; with several interactive blocks on a slide,
//! their ranges follow the blocks' stacking order. In the editor, pictures and exports the block
//! keeps showing every range.
//!
//! Two hooks of seam S5 do it: [`step`] keeps the show on the slide while ranges are left (it puts
//! the show's position back as it was before the frame's move), and [`overlay`] paints the block
//! with the current range over the slide picture.
//!
//! ## Libraries used and why
//! - `deckcraft-anim`: the show's position (`ShowState`) and its slide order (`show_order`).
//! - `deckcraft-render`: draws the block's SVG at the screen's size, so it stays sharp full screen.
//!
//! ## Rust concepts used here
//! - `static AT: Mutex<…>`: the hooks are plain `fn`s, so the step reached lives in a global.
//! - egui textures are kept in `ctx.data` (`TextureHandle` frees the GPU image when dropped).
//!
//! ## Upstream touch points
//! Seam S5: `Extension::show_step` and `show_overlay`, called from `show/ui.rs`.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::{Mutex, PoisonError};

use craft::behavior::CanvasView;
use craft::behavior::kurbo::Point;
use deckcraft_anim::{ShowState, show_order};
use deckcraft_engine::model::{Presentation, ShapeId};
use deckcraft_ui_egui::extensions::{ShowFrame, ShowStep};
use edu_code::kind::{self, CodeData};
use edu_core::element;
use edu_core::settings::Context;

/// The step reached on a slide: how many ranges have been shown there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct At {
    pub doc_uid: u64,
    pub slide: usize,
    pub shown: usize,
}

static AT: Mutex<Option<At>> = Mutex::new(None);

/// An interactive code block of a slide.
struct Block {
    id: ShapeId,
    data: CodeData,
    /// Ranges before this block's on the slide.
    offset: usize,
}

fn blocks(doc: &Presentation, slide: usize) -> Vec<Block> {
    let mut out = Vec::new();
    let mut offset = 0;
    for shape in doc.slides.get(slide).map(|s| s.shapes.as_slice()).unwrap_or_default() {
        let Ok(Some(envelope)) = element::read(shape) else { continue };
        if envelope.kind != kind::KIND {
            continue;
        }
        let Ok(data) = serde_json::from_value::<CodeData>(envelope.data) else { continue };
        if data.interactive && !data.highlight.is_empty() {
            let n = data.highlight.len();
            out.push(Block { id: shape.id, data, offset });
            offset += n;
        }
    }
    out
}

/// The slide after `slide` in the show's order.
fn next_slide(doc: &Presentation, slide: usize) -> Option<usize> {
    let order = show_order(doc);
    order.iter().position(|&i| i == slide).and_then(|at| order.get(at + 1).copied())
}

/// Whether the show's move from `before` to `state` in one frame is taken by the ranges (then the
/// show stays on the slide and `at`, the step reached, moves instead).
pub fn decide(doc: &Presentation, doc_uid: u64, at: &mut Option<At>, before: &ShowState, state: &ShowState) -> bool {
    if before.ended {
        return false;
    }
    let slide = before.slide;
    let total: usize = blocks(doc, slide).iter().map(|b| b.data.highlight.len()).sum();
    let here = at.filter(|a| a.doc_uid == doc_uid && a.slide == slide);
    // Reached going back: the ranges count as shown, as the slide's own builds do.
    let mut now = here.unwrap_or(At { doc_uid, slide, shown: if before.backward { total } else { 0 } });
    now.shown = now.shown.min(total);
    *at = Some(now);
    if total == 0 || state == before {
        return false;
    }
    let left = state.slide != slide || state.ended;
    let forward = left && !state.backward && (state.ended || Some(state.slide) == next_slide(doc, slide));
    let back = (left && state.backward) || (!left && state.step < before.step);
    let shown = if forward && now.shown < total {
        now.shown + 1
    } else if back && now.shown > 0 {
        now.shown - 1
    } else {
        return false;
    };
    *at = Some(At { shown, ..now });
    true
}

pub(crate) fn step(step: &mut ShowStep<'_>) {
    crate::scroll::show_step(step);
    crate::show_console::show_step(step);
    let mut at = AT.lock().unwrap_or_else(PoisonError::into_inner);
    if decide(step.doc, step.doc_uid, &mut at, step.before, step.state) {
        *step.state = step.before.clone();
        step.actions.clear();
    }
}

/// Textures of block pictures drawn for the show, by what they show.
type Textures = HashMap<u64, egui::TextureHandle>;

pub(crate) fn overlay(ui: &mut egui::Ui, view: &CanvasView, f: &ShowFrame<'_>) {
    if f.transition || f.state.ended {
        return;
    }
    crate::launch::show_overlay(ui, view, f);
    crate::show_lessons::show_overlay(ui, view, f);
    crate::show_code::overlay(ui, view, f);
    crate::show_console::overlay(ui, view, f);
    crate::scroll::show_overlay(ui, view, f);
    crate::show_links::show_overlay(ui, view, f);
    crate::repl::show_overlay(ui, view, f);
    crate::programs::show_overlay(ui, view, f);
    crate::open_limit::show_overlay(ui, view, f);
    crate::console::paint_bands(ui, view, &crate::console::error_bands(f.doc, f.state.slide));
    let shown =
        AT.lock().unwrap_or_else(PoisonError::into_inner).filter(|a| a.doc_uid == f.doc_uid && a.slide == f.state.slide).map_or(0, |a| a.shown);
    let list = blocks(f.doc, f.state.slide);
    if list.is_empty() {
        return;
    }
    let Ok(cx) = Context::of(f.doc) else { return };
    let store = egui::Id::unique("edu.show.textures");
    let mut textures: Textures = ui.ctx().data(|d| d.get_temp(store)).unwrap_or_default();
    for b in &list {
        let Some(shape) = f.doc.slides.get(f.state.slide).and_then(|s| s.shapes.iter().find(|x| x.id == b.id)) else { continue };
        let Some(x) = shape.xfrm else { continue };
        let a = x.affine();
        let corners = [(0.0, 0.0), (x.w, 0.0), (0.0, x.h), (x.w, x.h)].map(|(px, py)| view.to_screen(a * Point::new(px, py)));
        let rect = egui::Rect::from_points(&corners);
        // The one range shown now, if it is this block's.
        let current =
            shown.checked_sub(1).filter(|i| (b.offset..b.offset + b.data.highlight.len()).contains(i)).map(|i| b.data.highlight[i - b.offset]);
        let px = (rect.width().max(rect.height()) * ui.ctx().pixels_per_point()).ceil().max(1.0) as u32;
        let mut key = std::collections::hash_map::DefaultHasher::new();
        (f.doc_uid, b.id.0, current, px, serde_json::to_string(&b.data).unwrap_or_default()).hash(&mut key);
        let key = key.finish();
        if !textures.contains_key(&key) {
            let data = CodeData { highlight: current.into_iter().collect(), ..b.data.clone() };
            let Ok((pictures, _)) = kind::fallback(&data, &cx) else { continue };
            let Some(img) = deckcraft_render::rasterize_svg(&pictures.svg, px) else { continue };
            let size = [img.width() as usize, img.height() as usize];
            let image = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
            if textures.len() > 64 {
                textures.clear();
            }
            textures.insert(key, ui.ctx().load_texture(format!("edu.show.{key}"), image, egui::TextureOptions::LINEAR));
        }
        if let Some(t) = textures.get(&key) {
            let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
            ui.painter().image(t.id(), rect, uv, egui::Color32::WHITE);
        }
    }
    ui.ctx().data_mut(|d| d.insert_temp(store, textures));
}
