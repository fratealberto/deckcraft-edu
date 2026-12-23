//! # import_export — the Edu tab's **Import/Export** menu (UX27, D-076)
//!
//! ## What it does
//! One drop-down for what comes in and goes out of a deck:
//! - **Import**: code from a file (a file-backed code block on the desktop, its text on the web),
//!   Markdown from a file, a picture (upstream's Insert Picture), a documentation page (the
//!   Documentation pane) and tools from a file (the Tools pane, which lists what they run first).
//! - **Export**: the selected element's source, or its picture as SVG or PNG
//!   (`edu.exportElement`, desktop), the presentation as PDF (upstream's export), and the
//!   lesson folder: the saved deck and the files its elements use (`edu.exportLessonFolder`, desktop),
//!   the lesson as a web page (`edu.exportLessonHtml`, desktop), and the lesson or the whole
//!   library as a book (PDF, Word or HTML by the file's type; `edu.exportBook`,
//!   `edu.exportLibraryBook`, desktop) in the language chosen under **Book Language** (D-093).
//!
//! ## Libraries used and why
//! `craft` menus and its host files service, the one upstream's Open and Export use.
//!
//! ## Rust concepts used here
//! - The picker answers in a later frame: each request's ticket waits in a `Mutex<Vec<…>>` (a
//!   `static`, shared by every frame) and [`frame`] asks for the answers.
//!
//! ## Upstream touch points
//! `SlideApp::export_as` (File ▸ Export's PDF), the `app.insertPictureDialog` command.

use std::path::Path;
use std::sync::Mutex;

use craft::host::{Host, PickId, PickRequest, Picked};
use craft::i18n::Word;
use craft::keymap::CommandRef;
use craft::ui::buttons::{Arrangement, Button};
use craft::ui::contract::{PopupKind, Props as _, Show as _, ShowContainer as _, Trigger};
use craft::ui::controls::disclosure::DisclosureGlyph;
use craft::ui::menu::{Menu, MenuItem};
use deckcraft_ui_egui::icons::Icon;
use deckcraft_ui_egui::{SlideApp, tl};
use edu_core::element;
use serde_json::{Value, json};

/// What a pick is for.
#[derive(Clone, Copy)]
enum Action {
    Code,
    Markdown,
    Export {
        id: u32,
        format: &'static str,
    },
    LessonFolder,
    LessonHtml,
    LessonBook,
    LibraryBook,
    /// `wide`: 16:9 slides (the lesson's canvas centred, its background across).
    Adoc {
        wide: bool,
    },
    AdocFolder {
        wide: bool,
    },
}

/// The importer's `aspect` for a pick.
fn aspect(wide: bool) -> &'static str {
    if wide { "16:9" } else { "canvas" }
}

/// Picks waiting for an answer, with the context whose host asked.
static PENDING: Mutex<Vec<(PickId, Action, egui::Context)>> = Mutex::new(Vec::new());

/// The language divs a book keeps (`None`: the first the notes use).
static BOOK_LANG: Mutex<Option<&'static str>> = Mutex::new(None);

fn book_lang() -> Option<&'static str> {
    BOOK_LANG.lock().map(|l| *l).unwrap_or(None)
}

/// Ask where to write a book: PDF, Word or a web page.
fn book_request(id: &'static str, stem: &str) -> PickRequest {
    PickRequest::save(id)
        .file_name(format!("{stem}.pdf"))
        .suggested_extension("pdf".to_string())
        .filter("PDF".to_string(), &["pdf"])
        .filter("Word".to_string(), &["docx"])
        .filter("HTML".to_string(), &["html"])
}

pub(crate) fn menu(app: &mut SlideApp, ui: &mut egui::Ui) {
    let has_slide = app.session.active().is_some_and(|d| d.current_slide().is_some());
    let element = selected_element(app);
    let desktop = !cfg!(target_arch = "wasm32");
    let opener = Button::new(tl!("Import/Export"))
        .icon(Icon::Export.id())
        .arrangement(Arrangement::Stacked)
        .trailing_icon(DisclosureGlyph::menu_button())
        .popup(PopupKind::Menu)
        .tooltip(tl!("Import code, Markdown, pictures, documentation or tools; export an element or the presentation"))
        .show(ui);
    Menu::new(tl!("Import/Export")).opened_by(&opener.response, Trigger::Click).show(ui, |ui, cx| {
        MenuItem::heading(tl!("Import")).show(ui);
        if item(ui, tl!("Code from File…"), has_slide) {
            pick(ui, PickRequest::open("edu.importCode"), Action::Code);
            cx.request_close();
        }
        if item(ui, tl!("Markdown from File…"), has_slide) {
            pick(ui, PickRequest::open("edu.importMarkdown").filter(tl!("Markdown"), &["md", "markdown", "txt"]), Action::Markdown);
            cx.request_close();
        }
        // A lesson becomes a new deck beside it; a folder, a deck beside each lesson (F11c).
        // reveal.js fits the lesson's canvas to any screen; 16:9 slides do the same on a wide one.
        for (label, wide) in [(tl!("AsciiDoc Lesson…"), false), (tl!("AsciiDoc Lesson as 16:9 Slides…"), true)] {
            if item(ui, label, desktop) {
                pick(ui, PickRequest::open("edu.importAsciidoc").filter(tl!("AsciiDoc"), &["adoc", "asciidoc"]), Action::Adoc { wide });
                cx.request_close();
            }
        }
        for (label, wide) in [(tl!("AsciiDoc Lessons in a Folder…"), false), (tl!("AsciiDoc Lessons in a Folder as 16:9 Slides…"), true)] {
            if item(ui, label, desktop) {
                pick(ui, PickRequest::folder("edu.importAsciidocFolder"), Action::AdocFolder { wide });
                cx.request_close();
            }
        }
        let commands = [
            (CommandRef::new("app.insertPictureDialog"), tl!("Picture from File…")),
            (CommandRef::with_params("view.pane", json!({"pane": crate::docs_pane::ID})), tl!("Documentation Page…")),
            (CommandRef::with_params("view.pane", json!({"pane": crate::tools_pane::ID})), tl!("Tools from File…")),
        ];
        for (command, label) in commands {
            if MenuItem::command(command).label(label).show(ui).ran {
                cx.request_close();
            }
        }
        MenuItem::heading(tl!("Export")).show(ui);
        // Disabled without one selected element (and on the web, which has no file to write).
        for (label, format) in [(tl!("Element Source…"), "source"), (tl!("Element as SVG…"), "svg"), (tl!("Element as PNG…"), "png")] {
            if item(ui, label, desktop && element.is_some())
                && let Some((id, name)) = &element
            {
                save(app, ui, *id, format, name);
                cx.request_close();
            }
        }
        if item(ui, tl!("Presentation as PDF…"), app.session.active().is_some()) {
            app.export_as("pdf", json!({}));
            cx.request_close();
        }
        // The lesson's files are found from the deck's folder: only a saved deck has one.
        let saved = app.session.active().is_some_and(|d| d.path.is_some());
        if item(ui, tl!("Lesson Folder…"), desktop && saved) {
            pick(ui, PickRequest::folder("edu.exportLessonFolder"), Action::LessonFolder);
            cx.request_close();
        }
        if item(ui, tl!("Lesson as Web Page…"), desktop && app.session.active().is_some()) {
            pick(ui, PickRequest::folder("edu.exportLessonHtml"), Action::LessonHtml);
            cx.request_close();
        }
        if item(ui, tl!("Lesson as Book…"), desktop && app.session.active().is_some()) {
            let stem = app.session.active().map(|d| d.title()).unwrap_or_default();
            pick(ui, book_request("edu.exportBook", &stem), Action::LessonBook);
            cx.request_close();
        }
        let library = edu_library::library_root().ok();
        if item(ui, tl!("Library as Book…"), desktop && library.is_some()) {
            let stem = library.as_ref().and_then(|r| r.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            pick(ui, book_request("edu.exportLibraryBook", &stem), Action::LibraryBook);
            cx.request_close();
        }
        let now = book_lang();
        Menu::submenu_row(ui, Word::plain(tl!("Book Language")), |ui, _| {
            for (lang, label) in [(None, tl!("As the Notes Say")), (Some("it"), tl!("Italian")), (Some("en"), tl!("English"))] {
                if MenuItem::new(Word::plain(label)).radio_mark(now == lang).show(ui).response.clicked()
                    && let Ok(mut l) = BOOK_LANG.lock()
                {
                    *l = lang;
                }
            }
        });
    });
}

/// A plain menu row; whether it was clicked.
fn item(ui: &mut egui::Ui, label: &'static str, enabled: bool) -> bool {
    MenuItem::new(Word::plain(label)).enabled(enabled).show(ui).response.clicked()
}

/// The one selected Edu element: its id and a file name stem.
fn selected_element(app: &SlideApp) -> Option<(u32, String)> {
    let d = app.session.active()?;
    let [shape] = d.selected_shapes()[..] else { return None };
    element::read(shape).ok().flatten().map(|_| (shape.id.0, shape.name.clone()))
}

/// Ask the picker; the answer is handled in [`frame`].
fn pick(ui: &egui::Ui, request: PickRequest, action: Action) {
    let Some(host) = Host::try_of(ui) else { return };
    // Ask first, store after: the picker may run a modal loop that repaints.
    let ticket = host.files().pick(request);
    if let Ok(mut pending) = PENDING.lock() {
        pending.push((ticket, action, ui.ctx().clone()));
    }
}

/// Ask where to save the element's `format`, named after it.
fn save(app: &mut SlideApp, ui: &egui::Ui, id: u32, format: &'static str, name: &str) {
    // The command knows the extension (a code block's language): ask it without a path first.
    let ext = match app.run("edu.exportElement", json!({"id": id, "format": format})) {
        Ok(r) => r["ext"].as_str().unwrap_or("txt").to_string(),
        Err(e) => return app.set_status(e),
    };
    let stem: String = name.chars().map(|c| if c.is_alphanumeric() || matches!(c, '-' | '_') { c } else { '-' }).collect();
    let stem = stem.trim_matches('-');
    let file = format!("{}.{ext}", if stem.is_empty() { "element" } else { stem });
    let request = PickRequest::save("edu.exportElement").file_name(file).suggested_extension(ext.clone()).filter(ext.clone(), &[ext.as_str()]);
    pick(ui, request, Action::Export { id, format });
}

/// Handle the picks answered since the last frame.
pub(crate) fn frame(app: &mut SlideApp) {
    let answered: Vec<(Action, Picked, egui::Context)> = match PENDING.lock() {
        Ok(mut pending) => {
            let mut out = Vec::new();
            pending.retain(|(ticket, action, ctx)| {
                let answer = Host::try_of_ctx(ctx).and_then(|host| host.files().take_answer(*ticket));
                match answer {
                    Some(picked) => {
                        out.push((*action, picked, ctx.clone()));
                        false
                    }
                    None => true,
                }
            });
            out
        }
        Err(_) => return,
    };
    for (action, picked, ctx) in answered {
        answer(app, action, picked, &ctx);
    }
}

fn answer(app: &mut SlideApp, action: Action, picked: Picked, ctx: &egui::Context) {
    match (&picked, action) {
        (Picked::Unavailable(why) | Picked::Failed(why), _) => app.set_status(why.clone()),
        (Picked::Paths(paths), Action::Code) => {
            if let Some(path) = paths.first() {
                report(app, "edu.insertCode", json!({"path": path.to_string_lossy()}));
            }
        }
        (Picked::Contents(files), Action::Code) => {
            if let Some((name, bytes)) = files.first() {
                let language = Path::new(name).extension().map(|e| e.to_string_lossy().to_string()).unwrap_or_default();
                report(app, "edu.insertCode", json!({"text": String::from_utf8_lossy(bytes), "language": language}));
            }
        }
        (Picked::Paths(paths), Action::Markdown) => {
            let Some(path) = paths.first() else { return };
            match Host::try_of_ctx(ctx).map(|host| host.files().read(path)) {
                Some(Ok(bytes)) => report(app, "edu.insertMarkdown", json!({"text": String::from_utf8_lossy(&bytes)})),
                Some(Err(e)) => app.set_status(e.to_string()),
                None => {}
            }
        }
        (Picked::Contents(files), Action::Markdown) => {
            if let Some((_, bytes)) = files.first() {
                report(app, "edu.insertMarkdown", json!({"text": String::from_utf8_lossy(bytes)}));
            }
        }
        (Picked::Saved { path, .. }, Action::Export { id, format }) => {
            let path = path.to_string_lossy().to_string();
            match app.run("edu.exportElement", json!({"id": id, "format": format, "path": path})) {
                Ok(_) => app.set_status(format!("{} {path}", tl!("Exported to"))),
                Err(e) => app.set_status(e),
            }
        }
        (Picked::Paths(paths), Action::LessonFolder) => {
            let Some(path) = paths.first() else { return };
            match app.run("edu.exportLessonFolder", json!({"path": path.to_string_lossy()})) {
                Ok(r) => app.set_status(lesson_status(&r)),
                Err(e) => app.set_status(e),
            }
        }
        (Picked::Paths(paths), Action::LessonHtml) => {
            let Some(path) = paths.first() else { return };
            match app.run("edu.exportLessonHtml", json!({"path": path.to_string_lossy()})) {
                Ok(r) => match r["warning"].as_str() {
                    Some(w) => app.set_status(w.to_string()),
                    None => app.set_status(format!("{} {}", tl!("Web page written:"), r["index"].as_str().unwrap_or_default())),
                },
                Err(e) => app.set_status(e),
            }
        }
        (Picked::Saved { path, .. }, Action::LessonBook | Action::LibraryBook) => {
            let id = if matches!(action, Action::LessonBook) { "edu.exportBook" } else { "edu.exportLibraryBook" };
            match app.run(id, json!({"path": path.to_string_lossy(), "lang": book_lang()})) {
                Ok(r) => match r["warning"].as_str() {
                    Some(w) => app.set_status(w.to_string()),
                    None => app.set_status(format!(
                        "{} {} ({} {}, {} {})",
                        tl!("Book written:"),
                        r["path"].as_str().unwrap_or_default(),
                        r["headings"],
                        tl!("headings"),
                        r["floats"],
                        tl!("figures and listings")
                    )),
                },
                Err(e) => app.set_status(e),
            }
        }
        (Picked::Paths(paths), Action::Adoc { wide }) => {
            let Some(path) = paths.first() else { return };
            match app.run("edu.importAsciidoc", json!({"path": path.to_string_lossy(), "aspect": aspect(wide)})) {
                Ok(r) => app.set_status(adoc_status(&r)),
                Err(e) => app.set_status(e),
            }
        }
        (Picked::Paths(paths), Action::AdocFolder { wide }) => {
            let Some(path) = paths.first() else { return };
            let folder = path.to_string_lossy();
            match app.run("edu.importAsciidocFolder", json!({"source": folder, "target": folder, "aspect": aspect(wide)})) {
                Ok(r) => {
                    let n = |k: &str| r[k].as_array().map_or(0, Vec::len);
                    app.set_status(format!(
                        "{} {} · {} {} · {} {}",
                        tl!("Lessons imported:"),
                        n("decks"),
                        tl!("already there, left alone:"),
                        n("existing"),
                        tl!("failed:"),
                        n("errors")
                    ));
                }
                Err(e) => app.set_status(e),
            }
        }
        _ => {}
    }
}

/// What a lesson import did: slides, and what it left out or could not find.
fn adoc_status(r: &Value) -> String {
    let n = |k: &str| r[k].as_array().map_or(0, Vec::len);
    let mut status = format!("{} {} ({} {})", tl!("Lesson imported:"), r["path"].as_str().unwrap_or_default(), r["slides"], tl!("slides"));
    for (key, label) in [("skipped", tl!("left out:")), ("missing", tl!("files not found:")), ("failed", tl!("steps failed:"))] {
        if n(key) > 0 {
            status.push_str(&format!("; {label} {}", n(key)));
        }
    }
    status
}

/// What a lesson folder export did, with the files it could not take along.
fn lesson_status(r: &Value) -> String {
    let list = |key: &str| r[key].as_array().map(|a| a.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", ")).unwrap_or_default();
    let copied = r["copied"].as_array().map_or(0, Vec::len);
    let mut status = format!("{} {} ({copied} {})", tl!("Lesson folder written:"), r["folder"].as_str().unwrap_or_default(), tl!("files"));
    for (key, label) in [("missing", tl!("missing:")), ("outside", tl!("outside the deck's folder, not copied:"))] {
        let names = list(key);
        if !names.is_empty() {
            status.push_str(&format!("; {label} {names}"));
        }
    }
    status
}

/// Run an insert; a failure, or formulas shown as source, goes to the status line.
fn report(app: &mut SlideApp, command: &str, params: Value) {
    match app.run(command, params) {
        Ok(r) => crate::md_pane::warn_formulas(app, &r),
        Err(e) => app.set_status(e),
    }
}
