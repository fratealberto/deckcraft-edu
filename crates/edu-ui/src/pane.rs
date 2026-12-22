//! # pane — the Code Block task pane
//!
//! ## What it does
//! With one code block selected, the pane shows its code and settings in a draft; **Apply** sends
//! the draft to `edu.updateCode`. With no code block selected, the same form inserts a new block
//! (`edu.insertCode`). The canvas context menu of a code block gets a "Code Block…" item that opens
//! the pane.
//!
//! ## Libraries used and why
//! `craft` widgets (text and number fields, select, checkbox, buttons) as in upstream's panes, so
//! the pane looks native, follows the theme and is keyboard and screen-reader accessible.
//!
//! ## Rust concepts used here
//! - `ui.data_mut(|d| d.get_temp_mut_or_default::<Draft>(id))` keeps the draft in egui's memory
//!   between frames; the type must be `Clone + Send + Sync + Default`.
//!
//! ## Upstream touch points
//! - `SlideApp::run` (commands), `SlideApp::session` (the selection), `view.pane`.

use craft::i18n::Word;
use craft::ui::buttons::Button;
use craft::ui::choice::Checkbox;
use craft::ui::contract::{Bind, Entry, Props as _, Show as _, ShowContainer as _, Sizing, TooltipSpec};
use craft::ui::display::{Shade, Text};
use craft::ui::form::{Field, FieldGroup};
use craft::ui::layout_components::Row;
use craft::ui::menu::MenuItem;
use craft::ui::pickers::Select;
use craft::ui::primitives::{ColorRange, RangeInk};
use craft::ui::runtime::commands::CommandRef;
use craft::ui::text::{NumberField, TextField};
use deckcraft_engine::model::Shape;
use deckcraft_ui_egui::{SlideApp, tl};
use edu_code::highlight;
use edu_code::kind::{self, CodeData, CodeStyle};
use edu_code::source::Select as Part;
use edu_core::element;
use edu_core::settings::Settings;
use egui::Ui;
use serde_json::{Value, json};

/// The pane's `view.pane` id.
pub(crate) const ID: &str = "edu.code";

/// The form's values, kept between frames.
#[derive(Clone, Debug, Default)]
struct Draft {
    /// The block the draft was read from (`None`: a new block), and whether it was read at all.
    loaded: Option<Option<u32>>,
    text: String,
    language: String,
    /// The deck preset (empty: none), the deck's presets, and the style as shown (element, then
    /// preset, then defaults) now and when the draft was read: only changed fields are sent, so
    /// a field the preset sets keeps following the preset.
    preset: String,
    presets: Vec<String>,
    look: Look,
    shown: (String, Look),
    highlight: String,
    interactive: bool,
    first_line: f64,
    /// The source file (empty: code typed on the slide) and selection as typed in the form.
    path: String,
    select: String,
    /// The same as stored in the block, to send them only when they change.
    stored: (String, String),
    /// The file's state, read when the draft was loaded, and whether the code was edited on the
    /// slide (it can then be written back).
    status: String,
    edited: bool,
    /// The changes a write-back would make, shown for confirmation.
    diff: Option<String>,
    /// The block as it was when the draft was read: a change made elsewhere (on the slide, Undo,
    /// a command) reloads the draft.
    seen: Option<CodeData>,
    /// The runner and environment that run the block (empty: by the language, the runner's
    /// default), and the names offered (UX2).
    runner: String,
    env: String,
    runners: Vec<String>,
    envs: Vec<String>,
    /// The time limit of its runs in seconds as typed (empty: until the show ends; 0: until its
    /// slide is left; D-073).
    timeout: String,
}

/// The style fields of the form.
#[derive(Clone, Debug, Default, PartialEq)]
struct Look {
    font: String,
    size: f64,
    theme: String,
    line_numbers: bool,
    wrap: bool,
    fit: bool,
}

impl Look {
    fn of(style: &CodeStyle) -> Self {
        Look {
            font: style.font.clone().unwrap_or_else(|| kind::DEFAULT_FONT.into()),
            size: style.size_pt.unwrap_or(kind::DEFAULT_SIZE_PT),
            theme: style.theme.clone().unwrap_or_else(|| highlight::DEFAULT_THEME.into()),
            line_numbers: style.line_numbers.unwrap_or(false),
            wrap: style.wrap.unwrap_or(false),
            fit: style.fit.unwrap_or(false),
        }
    }
}

impl Draft {
    fn from_block(id: Option<u32>, data: &CodeData, settings: &Settings) -> Self {
        let look = Look::of(&data.style.resolve(settings).unwrap_or_else(|_| data.style.clone()));
        let preset = data.style.preset.clone().unwrap_or_default();
        Draft {
            loaded: Some(id),
            text: data.text.clone(),
            language: highlight_name(&data.language),
            presets: settings.presets.keys().cloned().collect(),
            shown: (preset.clone(), look.clone()),
            preset,
            look,
            highlight: ranges_text(&data.highlight),
            interactive: data.interactive,
            first_line: data.view.map_or(1, |v| v.first_line) as f64,
            path: data.source.as_ref().map(|s| s.path.clone()).unwrap_or_default(),
            select: data.source.as_ref().map(|s| select_text(&s.select)).unwrap_or_default(),
            stored: data.source.as_ref().map(|s| (s.path.clone(), select_text(&s.select))).unwrap_or_default(),
            status: String::new(),
            edited: false,
            diff: None,
            seen: Some(data.clone()),
            runner: data.runner.clone(),
            env: data.env.clone(),
            runners: Vec::new(),
            envs: Vec::new(),
            timeout: data.timeout_s.map(|n| n.to_string()).unwrap_or_default(),
        }
    }

    /// The command parameters for these values; an error names a field the user must fix.
    fn params(&self) -> Result<Value, &'static str> {
        let highlight = parse_ranges(&self.highlight).ok_or("Highlighted lines must look like 3, 5-7")?;
        let path = self.path.trim();
        let relink = !path.is_empty() && (path, self.select.trim()) != (self.stored.0.as_str(), self.stored.1.trim());
        let select = parse_select(&self.select).ok_or("The selection must be empty (whole file), region NAME, symbol NAME or lines 3-9")?;
        let timeout = match self.timeout.trim() {
            "" => Value::Null,
            t => json!(t.parse::<u64>().ok().filter(|n| *n <= 86_400).ok_or("The time limit must be empty or 0–86400 seconds")?),
        };
        let mut params = json!({
            "timeout_s": timeout,
            "text": self.text,
            "language": self.language,
            "highlight": highlight,
            "interactive": self.interactive,
            "first_line": self.first_line.max(1.0).round() as u64,
            "runner": self.runner,
            "env": self.env,
        });
        let (preset, was) = (&self.shown.0, &self.shown.1);
        let now = &self.look;
        for (key, value, changed) in [
            ("preset", json!(self.preset), self.preset != *preset),
            ("font", json!(now.font), now.font != was.font),
            ("size", json!(now.size), now.size != was.size),
            ("theme", json!(now.theme), now.theme != was.theme),
            ("line_numbers", json!(now.line_numbers), now.line_numbers != was.line_numbers),
            ("wrap", json!(now.wrap), now.wrap != was.wrap),
            ("fit", json!(now.fit), now.fit != was.fit),
        ] {
            if changed {
                params[key] = value;
            }
        }
        if relink {
            // The file's code replaces the text.
            params["path"] = json!(path);
            params["select"] = select;
            if let Some(p) = params.as_object_mut() {
                p.remove("text");
            }
        }
        Ok(params)
    }
}

/// The selected code block: its id and data, when exactly one is selected on the current slide.
pub(crate) fn selected(app: &SlideApp) -> Option<(u32, CodeData)> {
    let d = app.session.active()?;
    let [shape] = d.selected_shapes()[..] else { return None };
    block(shape).map(|data| (shape.id.0, data))
}

fn block(shape: &Shape) -> Option<CodeData> {
    let envelope = element::read(shape).ok()??;
    (envelope.kind == kind::KIND).then(|| serde_json::from_value(envelope.data).ok())?
}

/// The grammar's display name for a stored language (`py` → `Python`); unknown names stay.
fn highlight_name(language: &str) -> String {
    highlight::highlight("", language, highlight::DEFAULT_THEME).map(|h| h.syntax).unwrap_or_else(|_| language.to_string())
}

/// A selection as the form shows it: `region gauss`, `symbol Shape.area`, `lines 3-9`, or empty.
fn select_text(select: &Part) -> String {
    match select {
        Part::Region { region } => format!("region {region}"),
        Part::Symbol { symbol } => format!("symbol {symbol}"),
        Part::Lines { lines: [a, b] } => format!("lines {a}-{b}"),
        Part::Whole {} => String::new(),
    }
}

/// The form's selection as the commands take it; `None` when it can't be read.
fn parse_select(text: &str) -> Option<Value> {
    let text = text.trim();
    if text.is_empty() {
        return Some(json!({}));
    }
    let (word, rest) = text.split_once(char::is_whitespace)?;
    let rest = rest.trim();
    match word {
        "region" => Some(json!({"region": rest})),
        "symbol" => Some(json!({"symbol": rest})),
        "lines" => {
            let (a, b) = rest.split_once('-').unwrap_or((rest, rest));
            let n = |s: &str| s.trim().parse::<u64>().ok().filter(|n| *n > 0);
            Some(json!({"lines": [n(a)?, n(b)?]}))
        }
        _ => None,
    }
}

/// The file state of block `id` in words (empty for code typed on the slide).
fn source_status(app: &mut SlideApp, id: u32) -> (String, bool) {
    let Ok(r) = app.session.execute("edu.sourceStatus", &json!({})) else { return Default::default() };
    let Some(b) = r["blocks"].as_array().and_then(|list| list.iter().find(|b| b["id"] == id)) else { return Default::default() };
    let detail = b["detail"].as_str().unwrap_or_default();
    let mut text = match b["file"].as_str().unwrap_or_default() {
        "ok" => tl!("The file has not changed.").to_string(),
        "changed" => tl!("The file has changed: Refresh shows the new code.").to_string(),
        "relinked" => format!("{} {detail}", tl!("The file moved; Refresh links the block to")),
        "missing" => format!("{} ({detail})", tl!("The file is missing: the block shows its saved copy.")),
        _ => format!("{} {detail}", tl!("The selection is not in the file:")),
    };
    let edited = b["edited"].as_bool().unwrap_or(false);
    if edited {
        text.push(' ');
        text.push_str(tl!("The code was edited on the slide."));
    }
    (text, edited)
}

/// `[[3, 3], [5, 7]]` → `3, 5-7`.
fn ranges_text(ranges: &[[usize; 2]]) -> String {
    ranges.iter().map(|[a, b]| if a == b { a.to_string() } else { format!("{a}-{b}") }).collect::<Vec<_>>().join(", ")
}

/// `3, 5-7` → `[3, [5, 7]]` for the commands; `None` when a part isn't a line or a range.
fn parse_ranges(text: &str) -> Option<Vec<Value>> {
    let line = |s: &str| s.trim().parse::<u64>().ok().filter(|n| *n > 0);
    text.split([',', ';'])
        .filter(|part| !part.trim().is_empty())
        .map(|part| match part.split_once('-') {
            Some((a, b)) => Some(json!([line(a)?, line(b)?])),
            None => line(part).map(|n| json!(n)),
        })
        .collect()
}

pub(crate) fn menu(app: &mut SlideApp, ui: &mut Ui) {
    if selected(app).is_some() {
        MenuItem::command(CommandRef::with_params("view.pane", json!({"pane": ID}))).label(tl!("Code Block…")).show(ui);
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
            Some((id, data)) => Draft::from_block(Some(*id), data, &settings),
            None => Draft::from_block(None, &CodeData::default(), &settings),
        };
        if let Some(block) = target.filter(|_| !draft.stored.0.is_empty()) {
            (draft.status, draft.edited) = source_status(app, block);
        }
        (draft.runners, draft.envs) = crate::launch::tool_names(app);
    }
    if target.is_none() {
        Text::new(Word::plain(tl!("No code block is selected: these settings insert a new one."))).shade(Shade::Muted).show(ui);
    }
    let base = crate::browse::deck_dir(app);
    form(ui, &mut draft, base.as_deref());
    let label = if target.is_some() { tl!("Apply") } else { tl!("Insert Code Block") };
    let mut submit = false;
    Row::new().show(ui, |ui, _| {
        submit = Button::new(label).show(ui).clicked();
        if target.is_some() && Button::new(tl!("Revert")).show(ui).clicked() {
            draft.loaded = None;
        }
    });
    if let Some(block) = target.filter(|_| !draft.stored.0.is_empty()) {
        Text::new(Word::plain(tl!("Source file"))).show(ui);
        Text::new(craft::ui::runtime::env::Label::from(draft.status.clone())).shade(Shade::Muted).show(ui);
        if Button::new(tl!("Refresh from File")).show(ui).clicked() {
            match app.run("edu.refreshSource", json!({"ids": [block]})) {
                Ok(r) => {
                    if let Some(reason) = r["skipped"].get(0).and_then(|s| s["reason"].as_str()) {
                        app.set_status(reason.to_string());
                    }
                    draft.loaded = None;
                }
                Err(e) => app.set_status(e),
            }
        }
        if draft.edited && draft.diff.is_none() && Button::new(tl!("Write to File…")).show(ui).clicked() {
            // A preview first: nothing is written until the user has seen the changes.
            match app.session.execute("edu.writeSource", &json!({"id": block})) {
                Ok(r) => draft.diff = r["diff"].as_str().map(str::to_string),
                Err(e) => app.set_status(e.to_string()),
            }
        }
        if let Some(diff) = draft.diff.clone() {
            write_back(app, ui, &mut draft, block, diff);
        }
    }
    if submit {
        match draft.params() {
            Err(problem) => app.set_status(tl!(problem)),
            Ok(mut params) => {
                let command = match target {
                    Some(block) => {
                        params["id"] = json!(block);
                        "edu.updateCode"
                    }
                    None => "edu.insertCode",
                };
                match app.run(command, params) {
                    // Read the block back: the command may have normalised a value.
                    Ok(_) => draft.loaded = None,
                    Err(e) => app.set_status(e),
                }
            }
        }
    }
    ui.data_mut(|d| d.insert_temp(id, draft));
}

/// The changes a write-back makes, with **Write** and **Cancel**.
fn write_back(app: &mut SlideApp, ui: &mut Ui, draft: &mut Draft, block: u32, mut diff: String) {
    Text::new(Word::plain(tl!("Changes to the file"))).show(ui);
    let lines = diff.lines().count().clamp(3, 16);
    TextField::new(Word::plain(tl!("Changes to the file")), Bind::bound(&mut diff))
        .mono()
        .lines(lines)
        .read_only(true)
        .color_ranges(diff_inks)
        .sizing(Sizing::FillWidth)
        .show(ui);
    Row::new().show(ui, |ui, _| {
        if Button::new(tl!("Write")).show(ui).clicked() {
            match app.run("edu.writeSource", json!({"id": block, "confirm": true})) {
                Ok(_) => draft.loaded = None,
                Err(e) => app.set_status(e),
            }
            draft.diff = None;
        }
        if Button::new(tl!("Cancel")).show(ui).clicked() {
            draft.diff = None;
        }
    });
}

/// Removed lines in the "bad" ink, added ones in the "good" ink, hunk headers muted; the `-`
/// and `+` signs say the same without colour.
fn diff_inks(text: &str) -> Vec<ColorRange> {
    let mut at = 0;
    let mut out = Vec::new();
    for line in text.split_inclusive('\n') {
        let ink = match line.as_bytes().first() {
            Some(b'-') => Some(RangeInk::Bad),
            Some(b'+') => Some(RangeInk::Good),
            Some(b'@') => Some(RangeInk::Muted),
            _ => None,
        };
        if let Some(ink) = ink {
            out.push(ColorRange::new(at..at + line.trim_end().len(), ink));
        }
        at += line.len();
    }
    out
}

fn form(ui: &mut Ui, draft: &mut Draft, base: Option<&std::path::Path>) {
    crate::fields::section(ui, tl!("Code"), "edu.code.text", true, |ui| {
        crate::fields::editor(ui, tl!("Code"), tl!("Type or paste code here"), &mut draft.text, 12, None);
        // Rewrites the draft only: the change shows in the field and is applied with Apply (D-050).
        if Button::new(tl!("Reindent"))
            .tooltip(TooltipSpec::new(tl!("Indent by nesting (brace languages) or rescale to 4 spaces per level")))
            .show(ui)
            .clicked()
        {
            draft.text = edu_code::indent::reindent(&draft.text, &draft.language, 4);
        }
    });
    crate::fields::section(ui, tl!("Code Block"), "edu.code.style", true, |ui| {
        FieldGroup::new(Word::plain(tl!("Code Block"))).show(ui, |ui, _| settings(ui, draft, base));
    });
}

/// The block's settings, in one group so their labels line up (UX4).
fn settings(ui: &mut Ui, draft: &mut Draft, base: Option<&std::path::Path>) {
    let languages: Vec<Entry<String>> = std::iter::once(("", tl!("Plain text")))
        .chain(highlight::language_names().into_iter().map(|name| (name, name)))
        .map(|(value, label)| Entry::new(value.to_string(), Word::plain(label)))
        .collect();
    select(ui, tl!("Language"), &mut draft.language, &languages);
    crate::launch::tool_selects(ui, tl!("By the language"), &draft.runners, &draft.envs, &mut draft.runner, &mut draft.env);
    Field::new(Word::plain(tl!("Time limit (s)"))).show(ui, |ui, _| {
        TextField::new(Word::plain(tl!("Time limit (s)")), Bind::bound(&mut draft.timeout))
            .placeholder(Word::plain(tl!("Until the show ends · 0: until the slide changes")))
            .sizing(Sizing::FillWidth)
            .show(ui);
    });
    let themes: Vec<Entry<String>> = highlight::theme_names().into_iter().map(|name| Entry::new(name.to_string(), Word::plain(tl!(name)))).collect();
    preset_select(ui, &mut draft.preset, &draft.presets);
    select(ui, tl!("Theme"), &mut draft.look.theme, &themes);
    crate::fields::font(ui, tl!("Font"), crate::fields::Pinned::Monospace, &mut draft.look.font);
    crate::fields::size(ui, tl!("Size (pt)"), &mut draft.look.size);
    if let Some(on) = Checkbox::new(Bind::given(draft.look.line_numbers)).label(Word::plain(tl!("Line numbers"))).show(ui).events.committed() {
        draft.look.line_numbers = *on;
    }
    if let Some(on) = Checkbox::new(Bind::given(draft.look.wrap)).label(Word::plain(tl!("Wrap long lines"))).show(ui).events.committed() {
        draft.look.wrap = *on;
    }
    // The size above is then the largest the font gets.
    if let Some(on) = Checkbox::new(Bind::given(draft.look.fit)).label(Word::plain(tl!("Shrink text to fit"))).show(ui).events.committed() {
        draft.look.fit = *on;
    }
    Field::new(Word::plain(tl!("Highlighted lines"))).show(ui, |ui, _| {
        TextField::new(Word::plain(tl!("Highlighted lines")), Bind::bound(&mut draft.highlight))
            .placeholder(Word::plain(tl!("e.g. 3, 5-7")))
            .sizing(Sizing::FillWidth)
            .show(ui);
    });
    if let Some(on) = Checkbox::new(Bind::given(draft.interactive)).label(Word::plain(tl!("Animate highlights"))).show(ui).events.committed() {
        draft.interactive = *on;
    }
    number(ui, tl!("First line shown"), &mut draft.first_line);
    Field::new(Word::plain(tl!("File"))).show(ui, |ui, _| {
        Row::new().show(ui, |ui, _| {
            TextField::new(Word::plain(tl!("File")), Bind::bound(&mut draft.path))
                .placeholder(Word::plain(tl!("Code typed on the slide")))
                .sizing(Sizing::FillWidth)
                .show(ui);
            crate::browse::button(ui, tl!("File"), crate::browse::Pick::File, base, &mut draft.path);
        });
    });
    Field::new(Word::plain(tl!("Part of the file"))).show(ui, |ui, _| {
        TextField::new(Word::plain(tl!("Part of the file")), Bind::bound(&mut draft.select))
            .placeholder(Word::plain("region NAME · symbol NAME · lines 3-9"))
            .sizing(Sizing::FillWidth)
            .show(ui);
    });
}

/// The deck preset picker ("None" first), shown when the deck has presets or one is set.
pub(crate) fn preset_select(ui: &mut Ui, value: &mut String, presets: &[String]) {
    if presets.is_empty() && value.is_empty() {
        return;
    }
    let entries: Vec<Entry<String>> = std::iter::once(String::new())
        .chain(presets.iter().cloned())
        .map(|name| {
            let label = if name.is_empty() {
                craft::ui::runtime::env::Label::from(tl!("None").to_string())
            } else {
                craft::ui::runtime::env::Label::from(name.clone())
            };
            Entry::new(name, label)
        })
        .collect();
    select(ui, tl!("Style preset"), value, &entries);
}

pub(crate) fn select(ui: &mut Ui, label: &'static str, value: &mut String, entries: &[Entry<String>]) {
    let current = entries.iter().find(|e| e.value() == Some(&*value)).or(entries.first()).and_then(|e| e.value().cloned()).unwrap_or_default();
    let mut field = Field::new(Word::plain(label))
        .show(ui, |ui, _| Select::new(Word::plain(label), Bind::given(current.clone()), entries).show(ui).events.committed().cloned());
    if let Some(chosen) = field.settle(|_, v| v.take()).flatten() {
        *value = chosen;
    }
}

pub(crate) fn number(ui: &mut Ui, label: &'static str, value: &mut f64) {
    let mut field = Field::new(Word::plain(label))
        .show(ui, |ui, _| NumberField::new(Word::plain(label), Bind::given(Some(*value))).show(ui).events.committed().copied().flatten());
    if let Some(v) = field.settle(|_, v| v.take()).flatten() {
        *value = v;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selections_read_back_as_written() {
        for text in ["", "region core", "symbol Shape.area", "lines 3-9"] {
            let select: Part = serde_json::from_value(parse_select(text).unwrap()).unwrap();
            assert_eq!(select_text(&select), text);
        }
        assert_eq!(parse_select("lines 4").unwrap(), json!({"lines": [4, 4]}));
        for bad in ["region", "part x", "lines a-b", "lines 0-2"] {
            assert!(parse_select(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn highlighted_lines_read_back_as_written() {
        for text in ["3", "3, 5-7", "1-2, 10"] {
            let parsed = parse_ranges(text).unwrap();
            let ranges: Vec<[usize; 2]> = parsed
                .iter()
                .map(|v| match v {
                    Value::Array(pair) => [pair[0].as_u64().unwrap() as usize, pair[1].as_u64().unwrap() as usize],
                    n => [n.as_u64().unwrap() as usize; 2],
                })
                .collect();
            assert_eq!(ranges_text(&ranges), text);
        }
        assert_eq!(parse_ranges(" ").unwrap(), Vec::<Value>::new(), "empty clears");
        for bad in ["x", "0", "3-", "-4", "2-a"] {
            assert!(parse_ranges(bad).is_none(), "{bad}");
        }
    }
}
