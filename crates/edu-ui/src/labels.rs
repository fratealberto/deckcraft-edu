//! # labels — element labels in the panes and on the slide (F14c, D-066)
//!
//! ## What it does
//! - [`field`]: the **Label** field at the top of every Edu tab while one Edu element is selected;
//!   Enter or leaving the field renames the shape (`shape.rename`, one undo step). A label used by
//!   another shape of the deck is refused with a note. Below a code block's, **Used by** names the
//!   consoles and launch buttons that run it (their own tabs pick the block by label).
//! - [`canvas`]: a small tag with the label over the selected Edu element's top-left corner, in
//!   the editor only (theme accent, text that reads on it).
//! - [`label_of`] / [`blocks`]: labels for the panes' pickers (a block by its label and first line).
//!
//! ## Libraries used and why
//! - `craft::ui` `TextField` and the canvas `Draw` (theme roles), as upstream's panes and overlays.
//!
//! ## Upstream touch points
//! `shape.rename`, `CanvasSpace::paint_overlay`, `cmd::xfrm_of`.

use craft::i18n::Word;
use craft::ui::canvas::CanvasSpace;
use craft::ui::contract::{Bind, Props as _, Show as _, ShowContainer as _, Sizing};
use craft::ui::display::{Shade, Text};
use craft::ui::form::Field;
use craft::ui::primitives::{PaintShape, TextRun};
use craft::ui::style::{Ink, TypeRole};
use deckcraft_engine::model::{Shape, ShapeId};
use deckcraft_ui_egui::{SlideApp, tl};
use edu_core::element;
use egui::Ui;
use serde_json::json;

/// The label shown for `shape`: its name, or its kind's prefix when it has none.
pub(crate) fn label_of(shape: &Shape) -> String {
    if !shape.name.is_empty() {
        return shape.name.clone();
    }
    let kind = element::read(shape).ok().flatten().map(|e| e.kind).unwrap_or_default();
    edu_core::label::prefix(&kind).unwrap_or("?").to_string()
}

/// The code blocks of the current slide: id and "label · first line".
pub(crate) fn blocks(app: &SlideApp) -> Vec<(u32, String)> {
    let Some(slide) = app.session.active().and_then(|d| d.current_slide()) else { return vec![] };
    slide
        .shapes
        .iter()
        .filter_map(|s| {
            let e = element::read(s).ok().flatten().filter(|e| e.kind == edu_code::kind::KIND)?;
            let first = e.data["text"].as_str().unwrap_or_default().lines().find(|l| !l.trim().is_empty()).unwrap_or_default().trim().to_string();
            Some((s.id.0, format!("{} · {}", label_of(s), first)))
        })
        .collect()
}

/// The one selected Edu element with a label, and its kind.
fn selected(app: &SlideApp) -> Option<(Shape, String)> {
    let d = app.session.active()?;
    let [shape] = d.selected_shapes()[..] else { return None };
    // A captured figure is a plain picture with a tag (D-068).
    if element::figure_of(shape).is_some() {
        return Some((shape.clone(), "edu.figure".to_string()));
    }
    let e = element::read(shape).ok()??;
    edu_core::label::prefix(&e.kind)?;
    Some((shape.clone(), e.kind))
}

/// The labels of the current slide's elements of `kind` whose payload's `key` is `id`.
fn linking(app: &SlideApp, kind: &str, key: &str, id: u32) -> Vec<String> {
    let Some(slide) = app.session.active().and_then(|d| d.current_slide()) else { return vec![] };
    slide
        .shapes
        .iter()
        .filter(|s| element::read(s).ok().flatten().is_some_and(|e| e.kind == kind && e.data[key].as_u64() == Some(u64::from(id))))
        .map(label_of)
        .collect()
}

/// The labels of the current slide's figures captured from block `id`.
fn figures_of(app: &SlideApp, id: u32) -> Vec<String> {
    let Some(slide) = app.session.active().and_then(|d| d.current_slide()) else { return vec![] };
    slide.shapes.iter().filter(|s| element::figure_of(s) == Some(id)).map(label_of).collect()
}

#[derive(Clone, Default)]
struct Draft {
    /// The element and its name when the field was filled: a rename elsewhere (undo, the
    /// Selection pane) fills it again.
    for_id: Option<(ShapeId, String)>,
    name: String,
    note: Option<String>,
}

/// The Label field and the element's links, at the top of an Edu tab.
pub(crate) fn field(app: &mut SlideApp, ui: &mut Ui) {
    let Some((shape, kind)) = selected(app) else { return };
    let key = egui::Id::unique("edu.label.draft");
    let mut d: Draft = ui.data_mut(|m| m.get_temp(key)).unwrap_or_default();
    let seen = Some((shape.id, shape.name.clone()));
    if d.for_id != seen {
        d = Draft { for_id: seen, name: label_of(&shape), note: None };
    }
    let mut commit = false;
    Field::new(Word::plain(tl!("Label"))).show(ui, |ui, _| {
        let out =
            craft::ui::text::TextField::new(Word::plain(tl!("Label")), Bind::bound(&mut d.name)).mono().submits().sizing(Sizing::FillWidth).show(ui);
        commit = out.submitted || out.text_lost_focus;
    });
    let name = d.name.trim().to_string();
    if commit && !name.is_empty() && name != shape.name {
        let taken = app.session.active().is_some_and(|doc| edu_core::label::taken(&doc.doc).contains(&name));
        if taken {
            d.note = Some(tl!("This label is already used in the presentation.").to_string());
        } else {
            match app.run("shape.rename", json!({"id": shape.id.0, "name": name})) {
                Ok(_) => d.note = None,
                Err(e) => d.note = Some(e.to_string()),
            }
        }
    }
    if let Some(note) = &d.note {
        Text::new(note.clone()).shade(Shade::Muted).show(ui);
    }
    let links: Option<(&str, Vec<String>)> = match kind.as_str() {
        edu_code::kind::KIND => {
            let mut used = linking(app, edu_console::kind::KIND, "source", shape.id.0);
            used.extend(linking(app, edu_console::launch::KIND, "block", shape.id.0));
            used.extend(figures_of(app, shape.id.0));
            Some((tl!("Used by:"), used))
        }
        "edu.figure" => element::figure_of(&shape).and_then(|b| {
            let slide = app.session.active()?.current_slide()?;
            slide.shapes.iter().find(|x| x.id.0 == b).map(|x| (tl!("Made by:"), vec![label_of(x)]))
        }),
        _ => None,
    };
    if let Some((title, names)) = links.filter(|(_, n)| !n.is_empty()) {
        Text::new(format!("{title} {}", names.join(", "))).shade(Shade::Muted).show(ui);
    }
    ui.data_mut(|m| m.insert_temp(key, d));
}

/// The label tag over the selected Edu element (editor only).
pub(crate) fn canvas(app: &SlideApp, ui: &mut Ui, space: &CanvasSpace) {
    let Some((shape, ..)) = selected(app) else { return };
    let Some(d) = app.session.active() else { return };
    let x = deckcraft_engine::cmd::xfrm_of(&d.doc, &d.selection, &shape);
    let corner = space.view.to_screen(x.affine() * craft::behavior::kurbo::Point::new(0.0, 0.0));
    let text = label_of(&shape);
    space.paint_overlay(ui, |draw, style| {
        let run = TextRun::new(text.as_str()).role(TypeRole::Caption).color(style.ink(Ink::OnDark));
        let layout = draw.layout(&run, 240.0);
        let pad = egui::vec2(5.0, 1.0);
        let size = layout.size() + pad * 2.0;
        // Above the box's corner, clear of the selection handles.
        let rect = egui::Rect::from_min_size(corner - egui::vec2(0.0, size.y + 6.0), size);
        draw.fill(&PaintShape::Rect(rect, egui::CornerRadius::same(3)), draw.role(|c| c.accent.solid));
        draw.text(rect.shrink2(pad), &run);
    });
}
