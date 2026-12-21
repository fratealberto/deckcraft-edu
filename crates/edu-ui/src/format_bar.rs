//! # format_bar — colour, font and format of a selection in Markdown on the slide (UX20 = P5.6)
//!
//! ## What it does
//! While text is selected in the on-slide field of a Markdown text or a documentation page
//! ([`crate::overlay`]), a small bar floats over the field: bold, italic, underline, strike,
//! code, highlight, clear formatting, the deck's theme colours (text 1–2, accents 1–6) and a font
//! list. A button writes Markdown marks round the selection with `edu_markdown::markup::apply`
//! (pressing it again removes them); the slide shows the result when the field is left, like
//! any edit in it. The source stays Markdown (D-061, D-069).
//!
//! The buttons keep the keyboard focus in the field (`PressFocus::Keep`), so the selection stays;
//! the font list takes it while open, and the field takes it back with the selection after the
//! change ([`crate::overlay`]).
//!
//! ## Libraries used and why
//! `craft` `Bar`, `IconButton` and `Select` and upstream's icons, as in the Home tab's Font group;
//! a colour button is the font-colour glyph over a bar of the deck's colour (`IconMark::bar`).
//!
//! ## Rust concepts used here
//! - The bar is craft's `Bar` (a toolbar: its role, name and arrow-key navigation) on the popup
//!   surface, so it follows every theme without colour constants.
//!
//! ## Upstream touch points
//! `deckcraft_ui_egui::icons::Icon` (the Font group's glyphs).

use craft::i18n::Word;
use craft::ui::bars::{Bar, BarKind};
use craft::ui::buttons::{IconButton, PressFocus};
use craft::ui::contract::{Bind, Entry, Props as _, Show as _, ShowContainer as _, clicked};
use craft::ui::pickers::{Select, SelectLook};
use craft::ui::primitives::{IconMark, IconSpec};
use craft::ui::style::{DataColor, SurfaceKind};
use deckcraft_ui_egui::icons::Icon;
use deckcraft_ui_egui::{SlideApp, tl};
use edu_markdown::markup::{Format, SLOTS};
use egui::{Rect, Ui};

/// What the bar did in this frame.
pub(crate) struct BarOut {
    /// The format picked.
    pub format: Option<Format>,
    /// The pointer is over the bar, or one of its lists is open: a focus change is the bar's.
    pub busy: bool,
}

/// The slots offered as colours, with their names.
fn slots() -> [(usize, &'static str); 8] {
    [
        (0, tl!("Text 1")),
        (2, tl!("Text 2")),
        (4, tl!("Accent 1")),
        (5, tl!("Accent 2")),
        (6, tl!("Accent 3")),
        (7, tl!("Accent 4")),
        (8, tl!("Accent 5")),
        (9, tl!("Accent 6")),
    ]
}

/// The deck's theme colours, or `None` without a theme.
fn deck_colors(app: &SlideApp) -> Option<[[u8; 3]; 12]> {
    let doc = &app.session.active()?.doc;
    edu_core::settings::Context::of(doc).ok()?.colors
}

/// The fonts offered: the theme's fonts (no font mark), the deck's heading and body fonts, then
/// the monospace families.
fn fonts(app: &SlideApp) -> Vec<Entry<String>> {
    let mut out = vec![Entry::new(String::new(), tl!("The theme's fonts"))];
    let mut add = |family: &str| {
        if !family.is_empty() && !out.iter().any(|e| e.value().is_some_and(|v| v == family)) {
            out.push(Entry::new(family.to_string(), family.to_string()));
        }
    };
    if let Some(doc) = app.session.active().map(|d| &d.doc)
        && let Ok(cx) = edu_core::settings::Context::of(doc)
    {
        cx.fonts.iter().flatten().for_each(|f| add(f));
    }
    crate::fields::monospace().iter().for_each(|f| add(f));
    out
}

/// Show the bar over `field` (the on-slide field's rect, on the screen), clear of the label tag.
pub(crate) fn show(app: &SlideApp, ui: &mut Ui, field: Rect) -> BarOut {
    let height = 40.0;
    let above = field.top() - height - 22.0;
    let top = if above >= ui.clip_rect().top() { above } else { field.bottom() + 4.0 };
    let width = (ui.clip_rect().right() - field.left()).max(200.0);
    let rect = Rect::from_min_size(egui::pos2(field.left(), top), egui::vec2(width, height));
    let mut format = None;
    // A layer of its own above the canvas, so a click on the bar never reaches the slide.
    let area = egui::Area::new(egui::Id::unique("edu.format_bar")).order(egui::Order::Foreground).fixed_pos(rect.min);
    let inner = area.show(ui.ctx(), |ui| {
        ui.set_max_width(rect.width());
        Bar::new(Word::plain(tl!("Text Format")), BarKind::Tool).compact().surface(SurfaceKind::Popup).show(ui, |ui, _| {
            let buttons = [
                (Icon::Bold, tl!("Bold"), Format::Bold),
                (Icon::Italic, tl!("Italic"), Format::Italic),
                (Icon::Underline, tl!("Underline"), Format::Underline),
                (Icon::Strikethrough, tl!("Strikethrough"), Format::Strike),
                (Icon::Macros, tl!("Code"), Format::Code),
                (Icon::Highlight, tl!("Highlight"), Format::Highlight),
                (Icon::ClearFormatting, tl!("Clear Formatting"), Format::Clear),
            ];
            for (icon, name, f) in buttons {
                let b = IconButton::new(icon.id()).label(name).tooltip(name).press_focus(PressFocus::Keep);
                if clicked(&b.show(ui)) {
                    format = Some(f);
                }
            }
            if let Some(f) = swatches(app, ui) {
                format = Some(f);
            }
            let list = fonts(app);
            let font = Select::new(Word::plain(tl!("Font")), Bind::given(String::from("\u{1}")), &list)
                .look(SelectLook::Quiet)
                .placeholder(Word::plain(tl!("Font")))
                .show(ui);
            if let Some(family) = font.events.committed() {
                format = Some(Format::Font(family.clone()));
            }
        });
    });
    let over = ui.ctx().pointer_hover_pos().is_some_and(|p| inner.response.rect.expand(2.0).contains(p));
    BarOut { format, busy: over || egui::Popup::is_any_open(ui.ctx()) }
}

/// The colour buttons ("A" over a bar of the colour) and "Automatic Colour"; the picked colour
/// as a format.
fn swatches(app: &SlideApp, ui: &mut Ui) -> Option<Format> {
    let colors = deck_colors(app);
    let mut picked = None;
    for (slot, name) in slots() {
        let label = format!("{}: {name}", tl!("Font Colour"));
        let fill = colors.map_or(ui.visuals().text_color(), |c| {
            let [r, g, b] = c[slot];
            egui::Color32::from_rgb(r, g, b)
        });
        let icon = IconSpec::svg(Icon::FontColor.id()).with_mark(IconMark::bar(DataColor::new(fill)));
        let b = IconButton::new(icon).label(label.clone()).tooltip(label).press_focus(PressFocus::Keep);
        if clicked(&b.show(ui)) {
            picked = Some(Format::Color(SLOTS[slot].to_string()));
        }
    }
    let none = tl!("Automatic Colour");
    let b = IconButton::new(Icon::FontColor.id()).label(none).tooltip(none).press_focus(PressFocus::Keep);
    if clicked(&b.show(ui)) {
        picked = Some(Format::Color(String::new()));
    }
    picked
}
