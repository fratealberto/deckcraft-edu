//! # md_pane — the Markdown Text task pane
//!
//! ## What it does
//! With one Markdown text selected, the pane shows its text and style in a draft; **Apply** sends
//! the draft to `edu.updateMarkdown`. With none selected, the same form inserts a new one
//! (`edu.insertMarkdown`). The canvas context menu of a Markdown text gets "Markdown Text…".
//! Formulas are typeset; one the math engine refuses is shown as source, and the status line
//! says which and why (D-074).
//!
//! ## Libraries used and why
//! `craft` widgets, as the Code Block pane (`crate::pane`), whose pickers it reuses.
//!
//! ## Rust concepts used here
//! The draft lives in egui's memory between frames, as in `crate::pane`.
//!
//! ## Upstream touch points
//! - `SlideApp::run` (commands), `SlideApp::session` (the selection), `view.pane`.

use craft::i18n::Word;
use craft::ui::buttons::Button;
use craft::ui::contract::{Entry, Props as _, Show as _, ShowContainer as _};
use craft::ui::display::{Shade, Text};
use craft::ui::form::FieldGroup;
use craft::ui::layout_components::Row;
use craft::ui::menu::MenuItem;
use craft::ui::runtime::commands::CommandRef;
use deckcraft_ui_egui::{SlideApp, tl};
use edu_code::highlight;
use edu_core::element;
use edu_core::settings::Settings;
use edu_markdown::kind::{self, MarkdownData, MarkdownStyle};
use egui::Ui;
use serde_json::{Value, json};

/// The pane's `view.pane` id.
pub(crate) const ID: &str = "edu.markdown";

/// The style fields of the form.
#[derive(Clone, Debug, Default, PartialEq)]
struct Look {
    font: String,
    size: f64,
    theme: String,
    /// Formula notation: "" (automatic) or a [`kind::MATH`] name.
    math: String,
    /// Paragraph alignment: "" (left) or a [`kind::ALIGN`] name.
    align: String,
}

impl Look {
    fn of(style: &MarkdownStyle) -> Self {
        Look {
            font: style.font.clone().unwrap_or_default(),
            size: style.size_pt.unwrap_or(kind::DEFAULT_SIZE_PT),
            theme: style.theme.clone().unwrap_or_else(|| highlight::DEFAULT_THEME.into()),
            math: style.math.clone().unwrap_or_default(),
            align: style.align.clone().unwrap_or_default(),
        }
    }
}

/// The form's values, kept between frames.
#[derive(Clone, Debug, Default)]
struct Draft {
    /// The element the draft was read from (`None`: a new one), and whether it was read at all.
    loaded: Option<Option<u32>>,
    text: String,
    preset: String,
    presets: Vec<String>,
    look: Look,
    /// The preset and style as read: only changed fields are sent (see `crate::pane`).
    shown: (String, Look),
    /// The element as read: a change made elsewhere reloads the draft.
    seen: Option<MarkdownData>,
}

impl Draft {
    fn from(id: Option<u32>, data: &MarkdownData, settings: &Settings) -> Self {
        let look = Look::of(&data.style.resolve(settings).unwrap_or_else(|_| data.style.clone()));
        let preset = data.style.preset.clone().unwrap_or_default();
        Draft {
            loaded: Some(id),
            text: data.text.clone(),
            presets: settings.presets.keys().cloned().collect(),
            shown: (preset.clone(), look.clone()),
            preset,
            look,
            seen: Some(data.clone()),
        }
    }

    fn params(&self) -> Value {
        let mut params = json!({"text": self.text});
        let (preset, was) = (&self.shown.0, &self.shown.1);
        let now = &self.look;
        for (key, value, changed) in [
            ("preset", json!(self.preset), self.preset != *preset),
            ("font", json!(now.font), now.font != was.font),
            ("size", json!(now.size), now.size != was.size),
            ("theme", json!(now.theme), now.theme != was.theme),
            ("math", json!(now.math), now.math != was.math),
            ("align", json!(now.align), now.align != was.align),
        ] {
            if changed {
                params[key] = value;
            }
        }
        params
    }
}

/// The selected Markdown text (or documentation page, the same payload): its id and data, when
/// exactly one is selected.
pub(crate) fn selected(app: &SlideApp) -> Option<(u32, MarkdownData)> {
    let d = app.session.active()?;
    let [shape] = d.selected_shapes()[..] else { return None };
    let envelope = element::read(shape).ok()??;
    if envelope.kind != kind::KIND && envelope.kind != kind::DOCS_KIND {
        return None;
    }
    serde_json::from_value(envelope.data).ok().map(|data| (shape.id.0, data))
}

/// Tell the user when formulas are shown as their source (a command's `unset` list).
pub(crate) fn warn_formulas(app: &mut SlideApp, answer: &Value) {
    let Some(unset) = answer["unset"].as_array().filter(|u| !u.is_empty()) else { return };
    let first = &unset[0];
    let detail = format!("{} — ${}$: {}", unset.len(), first["source"].as_str().unwrap_or(""), first["reason"].as_str().unwrap_or(""));
    app.set_status(format!("{} {detail}", tl!("Formulas shown as their source:")));
}

pub(crate) fn menu(app: &mut SlideApp, ui: &mut Ui) {
    if selected(app).is_some() {
        MenuItem::command(CommandRef::with_params("view.pane", json!({"pane": ID}))).label(tl!("Markdown Text…")).show(ui);
    }
}

pub(crate) fn body(app: &mut SlideApp, ui: &mut Ui) {
    let current = selected(app);
    let id = egui::Id::unique(ID);
    let mut draft = ui.data_mut(|d| d.get_temp_mut_or_default::<Draft>(id).clone());
    let target = current.as_ref().map(|(id, _)| *id);
    if draft.loaded != Some(target) || current.as_ref().is_some_and(|(_, data)| draft.seen.as_ref() != Some(data)) {
        let settings = app.session.active().and_then(|d| Settings::read(&d.doc).ok()).unwrap_or_default();
        draft = match &current {
            Some((id, data)) => Draft::from(Some(*id), data, &settings),
            None => Draft::from(None, &MarkdownData::default(), &settings),
        };
    }
    if target.is_none() {
        Text::new(Word::plain(tl!("No Markdown text is selected: these settings insert a new one."))).shade(Shade::Muted).show(ui);
    }
    form(ui, &mut draft);
    let label = if target.is_some() { tl!("Apply") } else { tl!("Insert Markdown Text") };
    let mut submit = false;
    Row::new().show(ui, |ui, _| {
        submit = Button::new(label).show(ui).clicked();
        if target.is_some() && Button::new(tl!("Revert")).show(ui).clicked() {
            draft.loaded = None;
        }
    });
    if submit {
        let mut params = draft.params();
        let command = match target {
            Some(element) => {
                params["id"] = json!(element);
                "edu.updateMarkdown"
            }
            None => "edu.insertMarkdown",
        };
        match app.run(command, params) {
            Ok(r) => {
                warn_formulas(app, &r);
                draft.loaded = None;
            }
            Err(e) => app.set_status(e),
        }
    }
    ui.data_mut(|d| d.insert_temp(id, draft));
}

fn form(ui: &mut Ui, draft: &mut Draft) {
    crate::fields::section(ui, tl!("Markdown"), "edu.markdown.text", true, |ui| {
        crate::fields::editor(
            ui,
            tl!("Markdown"),
            tl!("Type Markdown here"),
            &mut draft.text,
            14,
            Some(|text| crate::overlay::inks(text, "markdown")),
        );
    });
    crate::fields::section(ui, tl!("Markdown Text"), "edu.markdown.style", true, |ui| {
        FieldGroup::new(Word::plain(tl!("Markdown Text"))).show(ui, |ui, _| {
            crate::pane::preset_select(ui, &mut draft.preset, &draft.presets);
            crate::fields::font(ui, tl!("Font"), crate::fields::Pinned::Theme, &mut draft.look.font);
            crate::fields::size(ui, tl!("Size (pt)"), &mut draft.look.size);
            let themes: Vec<Entry<String>> =
                highlight::theme_names().into_iter().map(|name| Entry::new(name.to_string(), Word::plain(tl!(name)))).collect();
            crate::pane::select(ui, tl!("Code theme"), &mut draft.look.theme, &themes);
            let notations = [
                Entry::new(String::new(), Word::plain(tl!("Automatic"))),
                Entry::new("typst".to_string(), Word::plain(tl!("Typst"))),
                Entry::new("latex".to_string(), Word::plain(tl!("LaTeX"))),
                Entry::new("asciimath".to_string(), Word::plain(tl!("AsciiMath"))),
            ];
            crate::pane::select(ui, tl!("Formulas"), &mut draft.look.math, &notations);
            let aligns = [
                Entry::new(String::new(), Word::plain(tl!("Left"))),
                Entry::new("center".to_string(), Word::plain(tl!("Center"))),
                Entry::new("right".to_string(), Word::plain(tl!("Right"))),
                Entry::new("justify".to_string(), Word::plain(tl!("Justify"))),
            ];
            crate::pane::select(ui, tl!("Paragraphs"), &mut draft.look.align, &aligns);
        });
    });
}
