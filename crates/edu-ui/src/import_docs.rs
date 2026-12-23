//! # import_docs — Import Documentation, in the Documentation pane (F6, P5.4, D-061, D-063)
//!
//! ## What it does
//! The user picks a source (a docset of the docsets folder, or a Python environment of
//! `tools.toml`), types a symbol and presses **Look Up** (`edu.docsLookup`): the pane lists the
//! page's sections, ticked, and shows the page. **Insert on Slide** puts the ticked sections on the
//! slide as an `edu.docs` element (`edu.importDocs`), with the words to highlight. Nothing is looked
//! up until the user presses a button: a Python lookup runs that environment's interpreter (C5).
//!
//! The page is editable before inserting (UX30), so the author cuts it where wanted: once edited,
//! Insert puts the edited text (`text` of `edu.importDocs`) and the section ticks no longer apply;
//! **Undo Edits** goes back to the page as looked up. The field grows up to a maximum height and
//! then scrolls, and Insert and Highlight sit above it, so they stay in view.
//!
//! With one documentation page selected, **Check the Source** (`edu.docsReimport` without
//! `confirm`) lists the lines that would change, and **Replace the Text** replaces it, hand edits
//! included.
//!
//! ## Libraries used and why
//! `craft` widgets, as the other Edu panes.
//!
//! ## Rust concepts used here
//! - The draft keeps the last lookup's answer, so a frame does not look up again.

use craft::i18n::Word;
use craft::ui::buttons::Button;
use craft::ui::choice::Checkbox;
use craft::ui::contract::{Bind, Entry, Props as _, Show as _, ShowContainer as _, Sizing};
use craft::ui::display::{Shade, Text};
use craft::ui::form::{Field, FieldGroup};
use craft::ui::layout_components::Row;
use craft::ui::menu::MenuItem;
use craft::ui::runtime::commands::CommandRef;
use craft::ui::text::TextField;
use deckcraft_ui_egui::{SlideApp, tl};
use edu_core::element;
use egui::Ui;
use serde_json::{Value, json};

#[derive(Clone, Debug, Default)]
pub(crate) struct Draft {
    /// `docset` or `python`, and the docset or environment chosen.
    source: String,
    tool: String,
    /// Docset names and environment names, read once.
    pub(crate) choices: Option<(Vec<String>, Vec<String>, Vec<String>)>,
    symbol: String,
    highlight: String,
    /// The last lookup (`None`: none yet) and each section's tick.
    page: Option<Result<Value, String>>,
    /// The page text as the user edits it, and as looked up.
    edited: String,
    looked: String,
    ticks: Vec<(String, bool)>,
    /// The selected page's reimport answer, and the id it is for.
    reimport: Option<(u32, Result<Value, String>)>,
    /// Docset names matching the typed symbol, and the (docset, text) they were found for.
    suggest_for: (String, String),
    suggestions: Vec<String>,
    /// Text size of the pages inserted (0: not chosen yet, [`PAGE_PT`]).
    size: f64,
}

/// A documentation page's text size until the user picks one: smaller than a slide's text, so a
/// page shows more of itself (D-096).
const PAGE_PT: f64 = 14.0;

/// Lines the page field grows to before it scrolls.
const PAGE_LINES: usize = 18;

/// Symbols offered under the field while typing.
const SUGGESTIONS: u64 = 8;

/// The one selected documentation page's id.
fn selected_page(app: &SlideApp) -> Option<u32> {
    let d = app.session.active()?;
    let [shape] = d.selected_shapes()[..] else { return None };
    let e = element::read(shape).ok()??;
    (e.kind == edu_markdown::kind::DOCS_KIND).then_some(shape.id.0)
}

fn words(text: &str) -> Vec<String> {
    text.split([' ', ',']).map(str::trim).filter(|w| !w.is_empty()).map(str::to_string).collect()
}

/// The lookup parameter that names the tool of `source`.
fn source_key(source: &str) -> &'static str {
    match source {
        "python" => "env",
        "command" => "provider",
        _ => "docset",
    }
}

/// The section, at the top of the Documentation pane.
pub(crate) fn section(app: &mut SlideApp, ui: &mut Ui, d: &mut Draft) {
    if selected_page(app).is_some() {
        crate::fields::section(ui, tl!("Selected documentation page"), "edu.docs.selected", true, |ui| reimport(app, ui, d));
    } else {
        d.reimport = None;
    }
    crate::fields::section(ui, tl!("Import Documentation"), "edu.docs.import", true, |ui| import(app, ui, d));
}

/// Choose a source, look a symbol up, pick sections and insert the page.
fn import(app: &mut SlideApp, ui: &mut Ui, d: &mut Draft) {
    if d.page.is_none() {
        // The steps, until the first lookup shows them in action.
        for step in [
            tl!("1. Choose where to read from: a docset, a Python environment or a command (man)."),
            tl!("2. Type a name, e.g. numpy.mean or ls, and press Look Up."),
            tl!("3. Untick the sections you don't want, mark words to highlight."),
            tl!("4. Insert on Slide: the page becomes an editable documentation box."),
        ] {
            Text::new(step).shade(Shade::Muted).show(ui);
        }
    }
    if Button::new(tl!("Refresh Lists")).tooltip(tl!("Read the docsets folder and tools.toml again")).show(ui).clicked() {
        d.choices = None;
    }
    if d.choices.is_none() {
        let docsets: Vec<String> = app
            .run("edu.docsets", json!({}))
            .map(|v| v["docsets"].as_array().into_iter().flatten().filter_map(|x| x["name"].as_str().map(str::to_string)).collect())
            .unwrap_or_default();
        // Lookups use the user's tools.toml only: a deck's embedded envs are for its runs.
        let envs: Vec<String> = app
            .run("edu.runners", json!({}))
            .map(|v| {
                v["envs"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|e| e["from"] != "deck")
                    .filter_map(|e| e["name"].as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default();
        let providers: Vec<String> = app
            .run("edu.docsProviders", json!({}))
            .map(|v| v["providers"].as_array().into_iter().flatten().filter_map(|x| x["name"].as_str().map(str::to_string)).collect())
            .unwrap_or_default();
        if d.source.is_empty() {
            d.source = if docsets.is_empty() && !envs.is_empty() { "python".into() } else { "docset".into() };
        }
        d.choices = Some((docsets, envs, providers));
    }
    let (docsets, envs, providers) = d.choices.clone().unwrap_or_default();
    let mut look_up = false;
    FieldGroup::new(Word::plain(tl!("Import Documentation"))).show(ui, |ui, _| {
        let sources = [
            Entry::new("docset".to_string(), tl!("A docset")),
            Entry::new("python".to_string(), tl!("A Python environment")),
            Entry::new("command".to_string(), tl!("A command (man, --help)")),
        ];
        crate::pane::select(ui, tl!("Source"), &mut d.source, &sources);
        let (label, names) = match d.source.as_str() {
            "python" => (tl!("Environment"), &envs),
            "command" => (tl!("Command"), &providers),
            _ => (tl!("Docset"), &docsets),
        };
        if !names.contains(&d.tool) {
            d.tool = names.first().cloned().unwrap_or_default();
        }
        let entries: Vec<Entry<String>> = names.iter().map(|n| Entry::new(n.clone(), n.clone())).collect();
        crate::pane::select(ui, label, &mut d.tool, &entries);
        Field::new(Word::plain(tl!("Symbol"))).show(ui, |ui, _| {
            Row::new().show(ui, |ui, _| {
                let field = TextField::new(Word::plain(tl!("Symbol")), Bind::bound(&mut d.symbol)).mono().sizing(Sizing::FillWidth).show(ui);
                look_up = field.response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                look_up |= Button::new(tl!("Look Up")).enabled(!d.symbol.trim().is_empty() && !d.tool.is_empty()).show(ui).clicked();
            });
        });
    });
    look_up |= suggest(app, ui, d);
    if d.tool.is_empty() {
        let hint = match d.source.as_str() {
            "python" => tl!("No environment in tools.toml: add one in the Tools pane."),
            "command" => tl!("No documentation command in tools.toml: add a [docs.providers.man] entry (see the Edu user guide)."),
            _ => tl!("No docsets: set the docsets folder below."),
        };
        Text::new(hint).shade(Shade::Muted).show(ui);
    } else if d.source == "python" {
        Text::new(tl!("Look Up runs this environment's Python, which imports the symbol's module.")).shade(Shade::Muted).show(ui);
    } else if d.source == "command" {
        Text::new(tl!("Look Up runs this command of your tools.toml with the symbol.")).shade(Shade::Muted).show(ui);
    }
    if look_up && !d.symbol.trim().is_empty() {
        let key = source_key(&d.source);
        let mut p = json!({"source": d.source, "symbol": d.symbol.trim()});
        p[key] = json!(d.tool);
        let page = app.run("edu.docsLookup", p).map_err(|e| e.to_string());
        d.ticks = page
            .as_ref()
            .map(|v| v["sections"].as_array().into_iter().flatten().filter_map(Value::as_str).map(|t| (t.to_string(), true)).collect())
            .unwrap_or_default();
        d.looked = page.as_ref().ok().and_then(|v| v["text"].as_str()).unwrap_or_default().to_string();
        d.edited = d.looked.clone();
        d.page = Some(page);
    }
    let page = match d.page.clone() {
        None => return,
        Some(Err(e)) => {
            Text::new(e).shade(Shade::Muted).show(ui);
            return;
        }
        Some(Ok(page)) => page,
    };
    Text::new(format!("{} {}", page["symbol"].as_str().unwrap_or_default(), page["version"].as_str().unwrap_or_default()))
        .role(craft::ui::style::TypeRole::SectionCaption)
        .show(ui);
    let edited = d.edited != d.looked;
    let chosen: Vec<String> = d.ticks.iter().filter(|(_, on)| *on).map(|(t, _)| t.clone()).collect();
    let mut insert = false;
    let mut undo = false;
    Row::new().show(ui, |ui, _| {
        insert = Button::new(tl!("Insert on Slide"))
            .enabled((edited || !chosen.is_empty()) && app.session.active().is_some_and(|x| x.current_slide().is_some()))
            .show(ui)
            .clicked();
        undo = Button::new(tl!("Undo Edits")).tooltip(tl!("Put the page back as it was looked up")).enabled(edited).show(ui).clicked();
    });
    if d.size <= 0.0 {
        d.size = PAGE_PT;
    }
    crate::fields::size(ui, tl!("Text size (pt)"), &mut d.size);
    Field::new(Word::plain(tl!("Highlight"))).show(ui, |ui, _| {
        TextField::new(Word::plain(tl!("Highlight")), Bind::bound(&mut d.highlight))
            .placeholder(tl!("words to mark, e.g. ksize sigmaX"))
            .sizing(Sizing::FillWidth)
            .show(ui);
    });
    if edited {
        Text::new(tl!("The page was edited: Insert puts the text as edited, the section ticks no longer apply.")).shade(Shade::Muted).show(ui);
    } else {
        for (title, on) in &mut d.ticks {
            if let Some(v) = Checkbox::new(Bind::given(*on)).label(title.clone()).show(ui).events.committed() {
                *on = *v;
            }
        }
    }
    // The whole pane's width: a side label would leave the page too narrow.
    Text::new(tl!("Page (editable)")).shade(Shade::Muted).show(ui);
    TextField::new(Word::plain(tl!("Page (editable)")), Bind::bound(&mut d.edited))
        .mono()
        .lines(10)
        .max_lines(PAGE_LINES)
        .sizing(Sizing::FillWidth)
        .show(ui);
    if undo {
        d.edited = d.looked.clone();
    }
    if insert {
        let key = source_key(&d.source);
        let sections: Vec<String> = if edited || chosen.len() == d.ticks.len() { vec![] } else { chosen };
        let mut p = json!({"source": d.source, "symbol": d.symbol.trim(), "sections": sections, "highlight": words(&d.highlight), "size": d.size});
        p[key] = json!(d.tool);
        if edited {
            p["text"] = json!(d.edited);
        }
        match app.run("edu.importDocs", p) {
            Ok(r) => {
                let left: Vec<&str> = r["left_out"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
                if !left.is_empty() {
                    app.set_status(format!("{} {}", tl!("The page was cut to fit; left out:"), left.join(", ")));
                }
                crate::md_pane::warn_formulas(app, &r);
            }
            Err(e) => app.set_status(e),
        }
    }
}

/// A docset's names matching the symbol typed so far (`edu.docsetSearch`, only when the text
/// changes); a click takes one and looks it up. Python environments offer none: listing a module
/// would run its interpreter.
fn suggest(app: &mut SlideApp, ui: &mut Ui, d: &mut Draft) -> bool {
    let typed = d.symbol.trim().to_string();
    if d.source != "docset" || d.tool.is_empty() || typed.chars().count() < 2 {
        d.suggestions.clear();
        return false;
    }
    let want = (d.tool.clone(), typed.clone());
    if d.suggest_for != want {
        d.suggestions = app
            .run("edu.docsetSearch", json!({"docset": d.tool, "query": typed, "limit": SUGGESTIONS}))
            .map(|v| v["results"].as_array().into_iter().flatten().filter_map(|r| r["name"].as_str().map(str::to_string)).collect())
            .unwrap_or_default();
        d.suggest_for = want;
    }
    if d.suggestions.contains(&typed) {
        return false;
    }
    let mut picked = None;
    for name in &d.suggestions {
        if Button::new(name.clone()).sizing(Sizing::FillWidth).show(ui).clicked() {
            picked = Some(name.clone());
        }
    }
    match picked {
        Some(name) => {
            d.symbol = name;
            true
        }
        None => false,
    }
}

/// Check the selected page's source again, and replace its text on request.
fn reimport(app: &mut SlideApp, ui: &mut Ui, d: &mut Draft) {
    let Some(id) = selected_page(app) else {
        d.reimport = None;
        return;
    };
    text_size(app, ui, id);
    if Button::new(tl!("Check the Source")).tooltip(tl!("Look the page up again and list what changed")).show(ui).clicked() {
        d.reimport = Some((id, app.run("edu.docsReimport", json!({"id": id})).map_err(|e| e.to_string())));
    }
    let Some((for_id, answer)) = d.reimport.clone().filter(|(i, _)| *i == id) else { return };
    match answer {
        Err(e) => {
            Text::new(e).shade(Shade::Muted).show(ui);
        }
        Ok(v) if v["changed"] == false => {
            Text::new(tl!("The source has not changed.")).shade(Shade::Muted).show(ui);
        }
        Ok(v) => {
            for (sign, key) in [("+", "added"), ("−", "removed")] {
                for line in v[key].as_array().into_iter().flatten().filter_map(Value::as_str) {
                    Text::new(format!("{sign} {line}")).shade(Shade::Muted).show(ui);
                }
            }
            let replace = Button::new(tl!("Replace the Text")).tooltip(tl!("Your edits to this page are replaced")).show(ui).clicked();
            if replace {
                if let Err(e) = app.run("edu.docsReimport", json!({"id": for_id, "confirm": true})) {
                    app.set_status(e);
                }
                d.reimport = None;
            }
        }
    }
}

/// The selected page's text size: the number shown, and Smaller / Larger by one point
/// (`edu.textSize`, one undo step each).
fn text_size(app: &mut SlideApp, ui: &mut Ui, id: u32) {
    let shown = crate::md_pane::selected(app)
        .map(|(_, data)| data.style.size_pt.unwrap_or(edu_markdown::kind::DEFAULT_SIZE_PT))
        .unwrap_or(edu_markdown::kind::DEFAULT_SIZE_PT);
    let mut size = shown;
    crate::fields::size(ui, tl!("Text size (pt)"), &mut size);
    if (size - shown).abs() > f64::EPSILON
        && let Err(e) = app.run("edu.textSize", json!({"id": id, "by": size - shown}))
    {
        app.set_status(e);
    }
}

/// The context menu of a documentation page: open the pane, where Reimport is.
pub(crate) fn menu(app: &mut SlideApp, ui: &mut Ui) {
    if selected_page(app).is_some() {
        MenuItem::command(CommandRef::with_params("view.pane", json!({"pane": crate::docs_pane::ID}))).label(tl!("Reimport Documentation…")).show(ui);
    }
}
