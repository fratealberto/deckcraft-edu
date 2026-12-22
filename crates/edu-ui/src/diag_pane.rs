//! # diag_pane — the Diagram task pane
//!
//! ## What it does
//! With one diagram selected, the pane shows its source, language and renderer in a draft;
//! **Render** sends the draft to `edu.updateDiagram`, which draws it again. With none selected,
//! the same form inserts a new one (`edu.insertDiagram`). Renderers come from the user's
//! `tools.toml` (`edu.renderers`); with none, the pane says where to add one and inserts nothing.
//! A render waits for the renderer, so it only runs on a click (C5).
//!
//! Under the source, **Templates** (UX31) offers example diagrams in two steps, language then
//! example (`edu_diagram::templates`, also `edu.diagramTemplates`); **Use Template** puts the
//! example in the source and sets the language, after a confirmation when the source holds text
//! of the author's own.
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
use edu_core::element;
use edu_diagram::kind::{self, DiagramData};
use edu_diagram::templates;
use egui::Ui;
use serde_json::json;

/// The pane's `view.pane` id.
pub(crate) const ID: &str = "edu.diagram";

/// Languages offered in the picker; a deck's own language is added when it is not here.
const LANGUAGES: [&str; 16] = [
    "graphviz",
    "mermaid",
    "plantuml",
    "c4plantuml",
    "d2",
    "ditaa",
    "erd",
    "nomnoml",
    "pikchr",
    "svgbob",
    "wavedrom",
    "blockdiag",
    "seqdiag",
    "bpmn",
    "dbml",
    "structurizr",
];

/// The form's values, kept between frames.
#[derive(Clone, Debug, Default)]
struct Draft {
    /// The element the draft was read from (`None`: a new one), and whether it was read at all.
    loaded: Option<Option<u32>>,
    source: String,
    language: String,
    renderer: String,
    /// Renderer names from `tools.toml`, read with the draft.
    renderers: Vec<String>,
    /// The element as read: a change made elsewhere reloads the draft.
    seen: Option<DiagramData>,
    /// The template chosen (language, example) and whether replacing the source waits for a yes.
    template: (String, String),
    confirm: bool,
}

impl Draft {
    fn from(app: &mut SlideApp, id: Option<u32>, data: &DiagramData) -> Self {
        let renderers = match app.run("edu.renderers", json!({})) {
            Ok(list) => list["renderers"].as_array().into_iter().flatten().filter_map(|r| r["name"].as_str().map(str::to_string)).collect(),
            Err(e) => {
                app.set_status(e);
                Vec::new()
            }
        };
        let language = if data.language.is_empty() { LANGUAGES[0].to_string() } else { data.language.clone() };
        let renderer = if data.renderer.is_empty() { renderers.first().cloned().unwrap_or_default() } else { data.renderer.clone() };
        Draft { loaded: Some(id), source: data.source.clone(), language, renderer, renderers, seen: Some(data.clone()), ..Draft::default() }
    }
}

/// The selected diagram: its id and data, when exactly one is selected.
pub(crate) fn selected(app: &SlideApp) -> Option<(u32, DiagramData)> {
    let d = app.session.active()?;
    let [shape] = d.selected_shapes()[..] else { return None };
    let envelope = element::read(shape).ok()??;
    if envelope.kind != kind::KIND {
        return None;
    }
    serde_json::from_value(envelope.data).ok().map(|data| (shape.id.0, data))
}

pub(crate) fn menu(app: &mut SlideApp, ui: &mut Ui) {
    if selected(app).is_some() {
        MenuItem::command(CommandRef::with_params("view.pane", json!({"pane": ID}))).label(tl!("Diagram…")).show(ui);
    }
}

pub(crate) fn body(app: &mut SlideApp, ui: &mut Ui) {
    let current = selected(app);
    let id = egui::Id::unique(ID);
    let mut draft = ui.data_mut(|d| d.get_temp_mut_or_default::<Draft>(id).clone());
    let target = current.as_ref().map(|(id, _)| *id);
    if draft.loaded != Some(target) || current.as_ref().is_some_and(|(_, data)| draft.seen.as_ref() != Some(data)) {
        draft = match &current {
            Some((id, data)) => Draft::from(app, Some(*id), data),
            None => Draft::from(app, None, &DiagramData::default()),
        };
    }
    if draft.renderers.is_empty() {
        Text::new(Word::plain(tl!("No diagram renderer is configured: add a [renderers.<name>] section to tools.toml (see the Edu user guide).")))
            .shade(Shade::Muted)
            .show(ui);
    } else if target.is_none() {
        Text::new(Word::plain(tl!("No diagram is selected: this source inserts a new one."))).shade(Shade::Muted).show(ui);
    }
    form(ui, &mut draft);
    let label = if target.is_some() { tl!("Render") } else { tl!("Insert Diagram") };
    let mut submit = false;
    Row::new().show(ui, |ui, _| {
        submit = Button::new(label).enabled(!draft.renderers.is_empty()).show(ui).clicked();
        if target.is_some() && Button::new(tl!("Revert")).show(ui).clicked() {
            draft.loaded = None;
        }
    });
    if submit {
        let mut params = json!({"source": draft.source, "language": draft.language, "renderer": draft.renderer});
        let command = match target {
            Some(element) => {
                params["id"] = json!(element);
                params["render"] = json!(true);
                "edu.updateDiagram"
            }
            None => "edu.insertDiagram",
        };
        match app.run(command, params) {
            Ok(_) => draft.loaded = None,
            Err(e) => app.set_status(e),
        }
    }
    ui.data_mut(|d| d.insert_temp(id, draft));
}

fn form(ui: &mut Ui, draft: &mut Draft) {
    crate::fields::section(ui, tl!("Diagram"), "edu.diagram.style", true, |ui| {
        FieldGroup::new(Word::plain(tl!("Diagram"))).show(ui, |ui, _| choices(ui, draft));
    });
    crate::fields::section(ui, tl!("Diagram source"), "edu.diagram.text", true, |ui| {
        crate::fields::editor(ui, tl!("Diagram source"), tl!("Type the diagram's source here"), &mut draft.source, 14, None);
    });
    crate::fields::section(ui, tl!("Templates"), "edu.diagram.templates", true, |ui| templates(ui, draft));
}

/// Two selects (language, example) and Use Template, which fills the source.
fn templates(ui: &mut Ui, draft: &mut Draft) {
    let languages = templates::languages();
    if !languages.contains(&draft.template.0.as_str()) {
        // Start from the diagram's own language when it has examples.
        let own = languages.iter().find(|l| **l == draft.language).or(languages.first());
        draft.template.0 = own.map(|l| l.to_string()).unwrap_or_default();
    }
    let names: Vec<&str> = templates::of(&draft.template.0).map(|t| t.name).collect();
    if !names.contains(&draft.template.1.as_str()) {
        draft.template.1 = names.first().map(|n| n.to_string()).unwrap_or_default();
    }
    FieldGroup::new(Word::plain(tl!("Templates"))).show(ui, |ui, _| {
        let entries: Vec<Entry<String>> = languages.iter().map(|l| Entry::new(l.to_string(), *l)).collect();
        crate::pane::select(ui, tl!("Template language"), &mut draft.template.0, &entries);
        let entries: Vec<Entry<String>> = names.iter().map(|n| Entry::new(n.to_string(), *n)).collect();
        crate::pane::select(ui, tl!("Example"), &mut draft.template.1, &entries);
    });
    let Some(chosen) = templates::find(&draft.template.0, &draft.template.1) else { return };
    let own_text = !draft.source.trim().is_empty() && !templates::is_template(&draft.source);
    let mut take = false;
    if draft.confirm {
        Text::new(Word::plain(tl!("Replace the source you typed with the example?"))).show(ui);
        Row::new().show(ui, |ui, _| {
            take = Button::new(tl!("Replace")).show(ui).clicked();
            if Button::new(tl!("Cancel")).show(ui).clicked() {
                draft.confirm = false;
            }
        });
    } else if Button::new(tl!("Use Template")).tooltip(tl!("Put the example in the source, to edit it")).show(ui).clicked() {
        if own_text {
            draft.confirm = true;
        } else {
            take = true;
        }
    }
    if take {
        draft.source = chosen.source.to_string();
        draft.language = chosen.language.to_string();
        draft.confirm = false;
    }
}

/// Language and renderer, in one group so their labels line up.
fn choices(ui: &mut Ui, draft: &mut Draft) {
    let mut languages: Vec<Entry<String>> = LANGUAGES.iter().map(|l| Entry::new(l.to_string(), *l)).collect();
    if !LANGUAGES.contains(&draft.language.as_str()) {
        languages.insert(0, Entry::new(draft.language.clone(), draft.language.clone()));
    }
    crate::pane::select(ui, tl!("Language"), &mut draft.language, &languages);
    if !draft.renderers.is_empty() {
        let renderers: Vec<Entry<String>> = draft.renderers.iter().map(|r| Entry::new(r.clone(), r.clone())).collect();
        crate::pane::select(ui, tl!("Renderer"), &mut draft.renderer, &renderers);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_template_language_is_offered_by_the_language_picker() {
        for language in templates::languages() {
            assert!(LANGUAGES.contains(&language), "{language} has templates but is not in the picker");
        }
    }
}
