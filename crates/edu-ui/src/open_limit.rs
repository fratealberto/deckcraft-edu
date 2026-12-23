//! # open_limit — the slide number in the show and the most presentations open (D-106)
//!
//! Two Edu settings ([`crate::look`]): **Slide Number in the Show** paints "current / total" at
//! the bottom right of the shown slide (hidden slides are not counted, as the show skips them);
//! **Most Open Presentations** closes the presentations opened first when one more opens, through
//! `edu.closeOldest` (never the active one nor one with unsaved changes).
//!
//! ## Upstream touch points
//! `SlideApp::run`, the S5 `frame` and `show_overlay` hooks.

use std::sync::{Mutex, PoisonError};

use craft::behavior::CanvasView;
use craft::behavior::kurbo::Point;
use deckcraft_ui_egui::extensions::ShowFrame;
use deckcraft_ui_egui::{SlideApp, tl};
use egui::{Align2, FontId, Rect, Ui, vec2};
use serde_json::json;

/// The open count and the maximum last acted on, so a count kept above the maximum by unsaved
/// presentations is not tried again every frame.
static SEEN: Mutex<(usize, usize)> = Mutex::new((0, 0));

/// The `frame` hook: keep the open presentations within the maximum.
pub(crate) fn frame(app: &mut SlideApp) {
    let max = crate::look::current().max_open;
    let open = app.session.documents().len();
    {
        let mut seen = SEEN.lock().unwrap_or_else(PoisonError::into_inner);
        if max == 0 || open <= max || *seen == (open, max) {
            *seen = (open, max);
            return;
        }
    }
    let after = match app.run("edu.closeOldest", json!({"keep": max})) {
        Ok(r) => {
            let closed = r["closed"].as_array().map_or(0, Vec::len);
            let unsaved = r["unsaved"].as_u64().unwrap_or(0);
            if closed > 0 || unsaved > 0 {
                let mut text = format!("{} {closed} ({} {max})", tl!("Older presentations closed:"), tl!("most open"));
                if unsaved > 0 {
                    text.push_str(&format!("; {unsaved} {}", tl!("with unsaved changes kept open")));
                }
                app.set_status(text);
            }
            app.session.documents().len()
        }
        Err(e) => {
            app.set_status(e);
            open
        }
    };
    *SEEN.lock().unwrap_or_else(PoisonError::into_inner) = (after, max);
}

/// The position of slide `at` among the slides the show shows, and their number.
fn number(hidden: &[bool], at: usize) -> (usize, usize) {
    let total = hidden.iter().filter(|h| !**h).count();
    let current = hidden.iter().take(at + 1).filter(|h| !**h).count().max(1);
    (current.min(total.max(1)), total)
}

/// The show overlay: "current / total" at the bottom right of the slide, when chosen.
pub(crate) fn show_overlay(ui: &mut Ui, view: &CanvasView, f: &ShowFrame<'_>) {
    if !crate::look::current().slide_number {
        return;
    }
    let hidden: Vec<bool> = f.doc.slides.iter().map(|s| s.hidden).collect();
    let (current, total) = number(&hidden, f.state.slide);
    let size = &f.doc.slide_size;
    let area = Rect::from_two_pos(view.to_screen(Point::new(0.0, 0.0)), view.to_screen(Point::new(size.width, size.height))).intersect(ui.max_rect());
    let visuals = ui.visuals().clone();
    let font = FontId::proportional((area.height() * 0.022).clamp(12.0, 28.0));
    let text = format!("{current} / {total}");
    let galley = ui.painter().layout_no_wrap(text.clone(), font.clone(), visuals.text_color());
    let pad = vec2(8.0, 4.0);
    let at = area.right_bottom() - vec2(12.0, 12.0);
    let rect = Rect::from_min_max(at - galley.size() - pad * 2.0, at);
    let painter = ui.painter();
    painter.rect_filled(rect, 4.0, visuals.extreme_bg_color.gamma_multiply(0.85));
    painter.text(rect.center(), Align2::CENTER_CENTER, text, font, visuals.text_color());
    let label = format!("{} {current} {} {total}", tl!("Slide"), tl!("of"));
    ui.interact(rect, egui::Id::unique("edu.show.slideNumber"), egui::Sense::hover())
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &label));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hidden_slides_are_not_counted_and_the_number_stays_within_the_total() {
        let hidden = [false, true, false, false];
        assert_eq!(number(&hidden, 0), (1, 3));
        assert_eq!(number(&hidden, 2), (2, 3));
        assert_eq!(number(&hidden, 3), (3, 3));
        let (current, total) = number(&hidden, 1);
        assert!(current >= 1 && current <= total);
    }
}
