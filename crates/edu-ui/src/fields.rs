//! # fields — form pieces shared by the Edu panes (UX4–UX6)
//!
//! ## What it does
//! - [`editor`]: a multi-line source field with no side label, so it takes the pane's whole width;
//!   while empty it shows a dimmed placeholder. Its accessible name stays the label. It grows with
//!   its text up to about 40% of the window's height, then scrolls inside, so the controls under
//!   it stay in view.
//! - [`section`]: a titled section that folds (craft's `Section`, as upstream's Format pane),
//!   remembered per pane for the session (UX18b).
//! - [`font`]: upstream's font box (the Home tab's), with a group pinned above the catalogue:
//!   monospace families for code, or "the theme's fonts" (an empty value) for Markdown.
//! - [`size`]: the Home tab's font size box (type a size or pick a preset) with its Increase and
//!   Decrease Font Size buttons, stepping through the same sizes (UX28, D-075).
//!
//! ## Libraries used and why
//! `craft` `TextField` and `font_manager::picker::FontPicker` over the global font catalogue, the
//! widgets upstream uses, so the look, keyboard and screen-reader behaviour match.
//!
//! ## Rust concepts used here
//! - `static MONO: OnceLock<Vec<String>>`: the monospace families are found once (classifying
//!   reads each family's font tables) and kept for the life of the app.
//!
//! ## Upstream touch points
//! None (craft only).

use std::sync::OnceLock;

use craft::font_catalog::Catalog;
use craft::font_manager::picker::{FontClass, FontPicker, FontPickerKind, HostFontGroup, HostFontRow, NameClick};
use craft::i18n::Word;
use craft::ui::buttons::IconButton;
use craft::ui::contract::{Bind, Entry, Props as _, Show as _, ShowContainer as _, Sizing, clicked};
use craft::ui::form::Field;
use craft::ui::layout_components::Row;
use craft::ui::primitives::ColorRange;
use craft::ui::sections::Section;
use craft::ui::text::{NumberField, NumberPick, PresetClick, TextField};
use deckcraft_engine::cmd::format::SIZES;
use deckcraft_ui_egui::icons::Icon;
use deckcraft_ui_egui::tl;
use egui::Ui;

/// The share of the window's height a source field grows to before its text scrolls inside it.
const TALLEST: f32 = 0.4;

/// A multi-line monospace source field filling the pane's width, `label` as its accessible name
/// and `placeholder` shown while it is empty; `inks` colours its tokens. It shows `lines` lines
/// at least and grows with its text up to [`TALLEST`] of the window's height.
pub(crate) fn editor(
    ui: &mut Ui,
    label: &'static str,
    placeholder: &'static str,
    value: &mut String,
    lines: usize,
    inks: Option<fn(&str) -> Vec<ColorRange>>,
) {
    let row = ui.text_style_height(&egui::TextStyle::Monospace).max(1.0);
    // `as usize` truncates a non-negative float: the whole rows that fit.
    let most = ((ui.ctx().content_rect().height() * TALLEST / row) as usize).max(lines);
    let mut field = TextField::new(Word::plain(label), Bind::bound(value))
        .mono()
        .lines(lines)
        .max_lines(most)
        .placeholder(Word::plain(placeholder))
        .sizing(Sizing::FillWidth);
    if let Some(inks) = inks {
        field = field.color_ranges(inks);
    }
    field.show(ui);
}

/// A titled section that folds, open at first when `open`; `salt` keeps its state apart from the
/// other panes' sections.
pub(crate) fn section(ui: &mut Ui, title: &'static str, salt: &'static str, open: bool, mut body: impl FnMut(&mut Ui)) {
    Section::new(Word::plain(title)).id_salt(salt).initially_open(open).show(ui, |ui, _| body(ui));
}

/// What the font box lists above the catalogue.
#[derive(Clone, Copy)]
pub(crate) enum Pinned {
    /// The catalogue's monospace families (code).
    Monospace,
    /// An empty value meaning the theme's fonts (Markdown).
    Theme,
}

/// The catalogue's monospace families, found once.
pub(crate) fn monospace() -> &'static [String] {
    static MONO: OnceLock<Vec<String>> = OnceLock::new();
    MONO.get_or_init(|| {
        let catalog = Catalog::global();
        catalog.families().iter().filter(|f| FontClass::of(catalog, f) == Some(FontClass::Monospace)).cloned().collect()
    })
}

/// A **Font** field: upstream's font box with `pinned` families first. `value` changes when the
/// user picks or types a family.
pub(crate) fn font(ui: &mut Ui, label: &'static str, pinned: Pinned, value: &mut String) {
    let rows: Vec<HostFontRow> = match pinned {
        Pinned::Monospace => monospace().iter().map(|f| HostFontRow::face(f.clone(), f.clone(), None)).collect(),
        Pinned::Theme => vec![HostFontRow::face(String::new(), tl!("The theme's fonts"), None)],
    };
    let heading = match pinned {
        Pinned::Monospace => Some(tl!("Monospace").into()),
        Pinned::Theme => None,
    };
    let groups = [HostFontGroup::new(heading, &rows)];
    Field::new(Word::plain(label)).show(ui, |ui, _| {
        let mut picker = FontPicker::new(Word::plain(label), Bind::given(value.clone()), Catalog::global())
            .kind(FontPickerKind::Plain)
            .name_click(NameClick::OpensList)
            .host(&groups)
            .compact(true)
            .sizing(Sizing::FillWidth);
        // An empty Markdown font shows as the theme's row.
        if matches!(pinned, Pinned::Theme) && value.is_empty() {
            picker = picker.current_host(String::new());
        }
        let picked = picker.show(ui);
        if let Some(family) = picked.host_picked.as_ref().or(picked.picked.as_ref()).or_else(|| picked.edit.events.committed()) {
            value.clone_from(family);
        }
    });
}

/// A **Size** field as the Home tab's: type a size or pick one of its presets, or step with the
/// Increase / Decrease Font Size buttons. `value` changes when the user commits one.
pub(crate) fn size(ui: &mut Ui, label: &'static str, value: &mut f64) {
    let presets: Vec<Entry<NumberPick>> = SIZES.iter().map(|s| Entry::new(NumberPick::Number(*s), s.to_string())).collect();
    let mut field = Field::new(Word::plain(label)).show(ui, |ui, _| {
        Row::new()
            .show(ui, |ui, _| {
                let mut next = NumberField::new(Word::plain(label), Bind::given(Some(*value)))
                    .presets(&presets)
                    .preset_click(PresetClick::OpensList)
                    .show(ui)
                    .events
                    .committed()
                    .copied()
                    .flatten();
                for (up, name, icon) in [(true, tl!("Increase Font Size"), Icon::FontGrow), (false, tl!("Decrease Font Size"), Icon::FontShrink)] {
                    if clicked(&IconButton::new(icon.id()).label(Word::plain(name)).show(ui)) {
                        next = Some(step(*value, up));
                    }
                }
                next
            })
            .inner
            .flatten()
    });
    if let Some(v) = field.settle(|_, v| v.take()).flatten() {
        *value = v;
    }
}

/// The next preset size up or down from `size`, as the Home tab's buttons step (upstream's
/// `format.grow` / `format.shrink` keep theirs private): beyond the presets, 8 points at a time.
fn step(size: f64, up: bool) -> f64 {
    let top = SIZES[SIZES.len() - 1];
    if up {
        SIZES.iter().copied().find(|v| *v > size + 0.01).unwrap_or((size + 8.0).min(4000.0))
    } else if size - 0.01 > top {
        (size - 8.0).max(top)
    } else {
        SIZES.iter().rev().copied().find(|v| *v < size - 0.01).unwrap_or((size - 1.0).max(1.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The height `editor` takes in a window `window` points tall, holding `rows` lines of text.
    fn editor_height(window: f32, rows: usize) -> f32 {
        let ctx = egui::Context::default();
        let mut text = (0..rows).map(|i| format!("line {i}")).collect::<Vec<_>>().join("\n");
        let input = || egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, window))),
            max_texture_side: Some(4096),
            ..Default::default()
        };
        let mut height = 0.0;
        // Two frames: the first one measures, the second lays out with what it learnt.
        for _ in 0..2 {
            let mut out = ctx.run_ui(input(), |ui| {
                let top = ui.cursor().top();
                editor(ui, "Code", "", &mut text, 12, None);
                height = ui.cursor().top() - top;
            });
            // No renderer takes the font textures here; egui asks to drop them knowingly.
            out.textures_delta.clear();
        }
        height
    }

    #[test]
    fn a_long_source_stops_growing_well_inside_the_window_but_a_short_one_still_grows() {
        let window = 700.0;
        let long = editor_height(window, 400);
        assert!(long < window * 0.5, "a 400-line source took {long} of {window}");
        assert!(editor_height(window, 20) > editor_height(window, 1), "a field grows with its text below the cap");
        assert!(editor_height(window * 2.0, 400) > long, "a taller window gives the field more room");
    }
}
