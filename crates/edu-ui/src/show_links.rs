//! # show_links — links in Markdown text and documentation pages open in the slide show
//!
//! ## What it does
//! In the slide show, each piece of a link's text in a visible Markdown text or documentation page
//! is a link control: the pointer turns into a hand over it, a click (or Tab to it, then Enter)
//! opens the web page or mail address in the system's browser. Only `http`, `https` and `mailto`
//! links open (upstream's `safe_url`); the others get no control.
//!
//! ## Libraries used and why
//! egui for the hit areas (`Ui::interact`), the focus and opening the URL (`Context::open_url`).
//!
//! ## Rust concepts used here
//! - `HashMap` kept in egui's temporary memory: the link boxes are laid out once per text and
//!   window, not every frame.
//!
//! ## Upstream touch points
//! `Extension::show_overlay` (S5), `deckcraft_model::text::safe_url`.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};

use craft::behavior::CanvasView;
use craft::behavior::kurbo::Point;
use deckcraft_engine::model::text::safe_url;
use deckcraft_ui_egui::extensions::ShowFrame;
use deckcraft_ui_egui::tl;
use edu_core::element;
use edu_core::settings::Context;
use edu_markdown::kind::{self as md, MarkdownData};
use egui::{Rect, Sense, Ui};

/// Link boxes by a hash of the element's text and window.
type Boxes = HashMap<u64, Vec<(String, [f64; 4])>>;

pub(crate) fn show_overlay(ui: &mut Ui, view: &CanvasView, f: &ShowFrame<'_>) {
    let Some(slide) = f.doc.slides.get(f.state.slide) else { return };
    let timeline = deckcraft_anim::ShowState::timeline(f.doc, f.state.slide);
    let (plays, stamps) = (f.state.trigger_plays(), f.state.trigger_stamps());
    let store = egui::Id::unique("edu.show.links");
    let mut cache: Boxes = ui.ctx().data(|d| d.get_temp(store)).unwrap_or_default();
    let Ok(cx) = Context::of(f.doc) else { return };
    for shape in &slide.shapes {
        let Ok(Some(e)) = element::read(shape) else { continue };
        if e.kind != md::KIND && e.kind != md::DOCS_KIND || !e.data.to_string().contains("](") {
            continue;
        }
        let a = timeline.state_ordered(shape.id, None, f.state.step, 0.0, &plays, &stamps);
        let Some(x) = shape.xfrm.filter(|_| a.visible && a.opacity > 0.0) else { continue };
        let Ok(data) = serde_json::from_value::<MarkdownData>(e.data) else { continue };
        let Some(v) = data.view else { continue };
        let mut key = std::collections::hash_map::DefaultHasher::new();
        (&data.text, v.width_pt.to_bits(), serde_json::to_string(&data.style).unwrap_or_default()).hash(&mut key);
        let key = key.finish();
        let boxes = cache.entry(key).or_insert_with(|| md::links(&data, &cx).unwrap_or_default()).clone();
        let (kx, ky) = (x.w / v.width_pt.max(1.0), x.h / v.height_pt.max(1.0));
        let xa = x.affine();
        for (i, (url, [lx, ly, lw, lh])) in boxes.iter().enumerate() {
            // Other schemes (`javascript:`, files) never open: no control pretends they would.
            if !safe_url(url) {
                continue;
            }
            // Only the part of the box inside the window.
            let (top, bottom) = ((ly - v.scroll_pt).max(0.0), (ly + lh - v.scroll_pt).min(v.height_pt));
            if bottom <= top {
                continue;
            }
            let corners = [(*lx, top), (lx + lw, bottom)].map(|(px, py)| view.to_screen(xa * Point::new(px * kx, py * ky)));
            let rect = Rect::from_two_pos(corners[0], corners[1]);
            let id = egui::Id::unique(("edu.show.link", f.doc_uid, shape.id.0, i));
            let response = ui.interact(rect, id, Sense::click());
            let name = format!("{} {url}", tl!("Link"));
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, &name));
            let focused = ui.memory(|m| m.has_focus(id));
            if focused {
                ui.painter().rect_stroke(rect.expand(2.0), 2.0, egui::Stroke::new(2.0, ui.visuals().selection.bg_fill), egui::StrokeKind::Outside);
            }
            let enter = focused && ui.input_mut(|k| k.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
            let response = response.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(url.as_str());
            if response.clicked() || enter {
                ui.ctx().open_url(egui::OpenUrl::new_tab(url.trim()));
            }
        }
    }
    if cache.len() > 256 {
        cache.clear();
    }
    ui.ctx().data_mut(|d| d.insert_temp(store, cache));
}
