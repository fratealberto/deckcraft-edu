//! Integration tests of `edu-app`: `edu.check` and `edu.refresh` driven through the engine, after
//! the kinds of changes other apps make to an Edu element.

use std::sync::Once;

use deckcraft_engine::model::{Shape, ShapeKind};
use deckcraft_engine::{Session, sample};
use edu_code::kind::CodeData;
use edu_core::element;
use serde_json::{Value, json};

fn session() -> Session {
    static REGISTER: Once = Once::new();
    REGISTER.call_once(|| edu_app::register().expect("registered before the registry is built"));
    let mut s = Session::new();
    sample::open_sample(&mut s).expect("sample");
    s
}

fn insert(s: &mut Session, text: &str) -> Value {
    s.execute("edu.insertCode", &json!({"text": text, "language": "py", "rect": [40, 40, 200, 60]})).unwrap()["id"].clone()
}

fn shape(s: &Session, id: &Value) -> Shape {
    let id = id.as_u64().unwrap() as u32;
    s.doc().unwrap().current_slide().unwrap().shapes.iter().find(|x| x.id.0 == id).cloned().unwrap()
}

fn check(s: &mut Session) -> Value {
    s.execute("edu.check", &json!({})).unwrap()
}

/// Run `change` on shape `id` of the current slide, as another app would have saved it.
fn tamper(s: &mut Session, id: &Value, change: impl FnOnce(&mut Shape)) {
    let id = id.as_u64().unwrap() as u32;
    s.edit(|doc, sel| {
        let shapes = deckcraft_engine::shapes_mut(doc, sel).unwrap();
        change(shapes.iter_mut().find(|x| x.id.0 == id).unwrap());
        Ok(())
    })
    .unwrap();
}

#[test]
fn a_block_resized_and_cropped_outside_edu_is_found_redrawn_and_the_repair_undoes() {
    let mut s = session();
    let id = insert(&mut s, "a = 1\nb = 2\nc = 3\n");
    let fresh = check(&mut s);
    assert_eq!((fresh["elements"].as_u64(), fresh["repairable"].as_u64()), (Some(1), Some(0)));

    s.execute("shape.setBounds", &json!({"id": id, "x": 40, "y": 40, "w": 400, "h": 120})).unwrap();
    s.execute("picture.crop", &json!({"left": 0.2, "ids": [id]})).unwrap();
    let found = check(&mut s);
    assert_eq!(found["repairable"], 1);
    assert_eq!(found["findings"][0]["id"], id);
    let problems: Vec<&str> = found["findings"][0]["problems"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
    assert!(problems.contains(&"resized") && problems.contains(&"reshaped"), "{problems:?}");

    let r = s.execute("edu.refresh", &json!({})).unwrap();
    assert_eq!(r["repaired"], json!([id]));
    assert_eq!(check(&mut s)["repairable"], 0);
    let data: CodeData = serde_json::from_value(element::read(&shape(&s, &id)).unwrap().unwrap().data).unwrap();
    let view = data.view.unwrap();
    assert!(view.width_pt > 200.0 && view.height_pt > 60.0, "the window grew with the shape");

    s.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(check(&mut s)["repairable"], 1, "the repair was one undo step");
}

#[test]
fn a_lost_svg_is_rebuilt_and_an_unreadable_element_is_reported_but_left_alone() {
    let mut s = session();
    let lost = insert(&mut s, "x = 1");
    let broken = insert(&mut s, "y = 2");
    tamper(&mut s, &lost, |x| {
        if let ShapeKind::Picture { fill } = &mut x.kind {
            fill.svg = None;
        }
    });
    tamper(&mut s, &broken, |x| x.tags.retain(|(n, _)| n != element::TAG_PAYLOAD));
    let found = check(&mut s);
    assert_eq!((found["elements"].as_u64(), found["repairable"].as_u64()), (Some(2), Some(1)));
    let unreadable = found["findings"].as_array().unwrap().iter().find(|f| f["id"] == broken).unwrap();
    assert!(unreadable["error"].is_string());

    assert_eq!(s.execute("edu.refresh", &json!({"ids": [broken]})).unwrap()["repaired"], json!([]), "nothing to do for it");
    assert_eq!(s.execute("edu.refresh", &json!({})).unwrap()["repaired"], json!([lost]));
    let ShapeKind::Picture { fill } = shape(&s, &lost).kind else { panic!("a picture") };
    assert!(fill.svg.is_some());
    assert_eq!(check(&mut s)["repairable"], 0);
    assert!(s.execute("edu.refresh", &json!({"ids": "all"})).is_err());
}

#[test]
fn a_clean_deck_is_not_touched_by_a_refresh() {
    let mut s = session();
    insert(&mut s, "z = 3");
    let before = s.doc().unwrap().doc.clone();
    assert_eq!(s.execute("edu.refresh", &json!({})).unwrap()["repaired"], json!([]));
    assert_eq!(s.doc().unwrap().doc, before);
}

/// The picture's SVG of shape `id`.
fn svg(s: &Session, id: &Value) -> String {
    let ShapeKind::Picture { fill } = shape(s, id).kind else { panic!("not a picture") };
    let media = fill.svg.unwrap();
    let doc = &s.doc().unwrap().doc;
    String::from_utf8(doc.media.iter().find(|m| m.id == media).unwrap().data.to_vec()).unwrap()
}

#[test]
fn a_deck_preset_styles_its_blocks_and_a_change_to_it_redraws_them_in_one_step() {
    let mut s = session();
    s.execute("edu.setPreset", &json!({"name": "slide", "style": {"line_numbers": true}})).unwrap();
    let plain = insert(&mut s, "x = 1\n");
    let styled = s.execute("edu.insertCode", &json!({"text": "x = 1\n", "preset": "slide", "rect": [40, 140, 200, 60]})).unwrap()["id"].clone();
    let own = s.execute("edu.insertCode", &json!({"text": "x = 1\n", "preset": "slide", "line_numbers": false, "rect": [40, 240, 200, 60]})).unwrap()
        ["id"]
        .clone();
    let numbered = |s: &Session, id: &Value| svg(s, id).contains("width=\"0.6\"");
    assert!(!numbered(&s, &plain) && numbered(&s, &styled), "the preset gives line numbers");
    assert!(!numbered(&s, &own), "the element's own value wins over the preset");
    assert_eq!(s.execute("edu.presets", &json!({})).unwrap()["used"]["slide"], json!([styled, own]));

    let r = s.execute("edu.setPreset", &json!({"name": "slide", "style": {"line_numbers": false}})).unwrap();
    assert_eq!(r["redrawn"], json!([styled, own]));
    assert!(!numbered(&s, &styled), "a preset change redraws its blocks");
    s.execute("edit.undo", &json!({})).unwrap();
    assert!(numbered(&s, &styled), "one undo restores preset and pictures");

    let e = s.execute("edu.setPreset", &json!({"name": "slide", "style": null})).unwrap_err().to_string();
    assert!(e.contains("used"), "{e}");
    let e = s.execute("edu.setPreset", &json!({"name": "slide", "style": {"size_pt": 1000}})).unwrap_err().to_string();
    assert!(e.contains("size"), "a style its blocks can't use is refused: {e}");
    assert!(numbered(&s, &styled), "and nothing changed");
    let e = s.execute("edu.insertCode", &json!({"text": "x\n", "preset": "nope"})).unwrap_err().to_string();
    assert!(e.contains("slide"), "an unknown preset names the deck's: {e}");
}

#[test]
fn a_deck_themed_block_takes_the_new_theme_colours_when_redrawn() {
    let mut s = session();
    let id =
        s.execute("edu.insertCode", &json!({"text": "x = 1\n", "language": "py", "theme": "deck", "rect": [40, 40, 200, 60]})).unwrap()["id"].clone();
    let background = |s: &Session| {
        let c = s.doc().unwrap().doc.masters[0].theme.colors.colors[1];
        format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b)
    };
    assert!(svg(&s, &id).contains(&background(&s)), "drawn on the theme's light 1");
    s.edit(|doc, _| {
        let master = std::sync::Arc::make_mut(&mut doc.masters[0]);
        master.theme.colors.colors[1] = deckcraft_engine::model::Rgba { r: 20, g: 24, b: 32, a: 255 };
        Ok(())
    })
    .unwrap();
    assert!(!svg(&s, &id).contains("#141820"), "a theme change alone doesn't touch the picture");
    assert_eq!(s.execute("edu.redraw", &json!({"ids": [id]})).unwrap()["redrawn"], json!([id]));
    assert!(svg(&s, &id).contains("#141820"), "redrawn on the new background");
}

#[test]
fn text_size_steps_from_the_shown_size_on_another_slide_and_stays_in_range() {
    let mut s = session();
    let md = s.execute("edu.insertMarkdown", &json!({"text": "Some *text*", "rect": [40, 40, 300, 100]})).unwrap()["id"].clone();
    let code = insert(&mut s, "x = 1");
    s.execute("slide.go", &json!({"index": 1})).unwrap();
    let smaller = s.execute("edu.textSize", &json!({"id": md, "by": -2})).unwrap()["size"].as_f64().unwrap();
    assert!(smaller < edu_markdown::kind::DEFAULT_SIZE_PT, "smaller than the default it showed");
    assert_eq!(s.doc().unwrap().selection.slide, 1, "the user stays on their slide");
    let tiny = s.execute("edu.textSize", &json!({"id": code, "by": -100})).unwrap()["size"].as_f64().unwrap();
    assert!(tiny > 0.0 && tiny < edu_code::kind::DEFAULT_SIZE_PT, "kept inside the range");
    s.execute("edit.undo", &json!({})).unwrap();
    s.execute("slide.go", &json!({"index": 0})).unwrap();
    let data: CodeData = serde_json::from_value(element::read(&shape(&s, &code)).unwrap().unwrap().data).unwrap();
    assert_eq!(data.style.size_pt, None, "one undo step brings the code block back");
}

#[test]
fn a_text_box_becomes_a_code_block_in_its_place_and_one_undo_brings_it_back() {
    let mut s = session();
    let made = s.execute("insert.textBox", &json!({"text": "x = 1\nprint(x)", "rect": [60, 80, 300, 90]})).unwrap();
    let before = s.doc().unwrap().current_slide().unwrap().shapes.len();
    let place = shape(&s, &made["id"]).xfrm.unwrap();
    let code = s.execute("edu.convert", &json!({"id": made["id"], "to": "code", "language": "python"})).unwrap();
    let block = shape(&s, &code["id"]);
    let data: CodeData = serde_json::from_value(element::read(&block).unwrap().unwrap().data).unwrap();
    assert_eq!((data.text.as_str(), data.language.as_str()), ("x = 1\nprint(x)", "python"));
    let at = block.xfrm.unwrap();
    assert!((at.x, at.y) == (place.x, place.y), "same place: {at:?} vs {place:?}");
    assert_eq!(s.doc().unwrap().current_slide().unwrap().shapes.len(), before, "the text box is gone");
    s.execute("edit.undo", &json!({})).unwrap();
    let shapes = &s.doc().unwrap().current_slide().unwrap().shapes;
    assert_eq!(shapes.len(), before);
    assert!(shapes.iter().any(|x| x.id.0 as u64 == made["id"].as_u64().unwrap()), "one undo restores the text box");
}

#[test]
fn markdown_and_code_convert_through_a_fenced_block() {
    let mut s = session();
    let id = insert(&mut s, "def f():\n    return 1\n");
    let md = s.execute("edu.convert", &json!({"id": id, "to": "markdown"})).unwrap();
    let text = element::read(&shape(&s, &md["id"])).unwrap().unwrap().data["text"].as_str().unwrap().to_string();
    assert!(text.starts_with("```py\n") && text.ends_with("\n```"), "{text}");
    let back = s.execute("edu.convert", &json!({"id": md["id"], "to": "code"})).unwrap();
    let data: CodeData = serde_json::from_value(element::read(&shape(&s, &back["id"])).unwrap().unwrap().data).unwrap();
    assert_eq!((data.language.as_str(), data.text.as_str()), ("py", "def f():\n    return 1"));
}

/// A one-page docset with `lib.twice`, whose description is `what`.
#[cfg(not(target_arch = "wasm32"))]
fn docset(root: &std::path::Path, what: &str) {
    let res = root.join("Lib.docset/Contents/Resources");
    std::fs::create_dir_all(res.join("Documents")).unwrap();
    std::fs::write(root.join("Lib.docset/Contents/Info.plist"), "<plist><dict><key>CFBundleName</key><string>Lib</string></dict></plist>").unwrap();
    let page = format!(
        r#"<html><body><dl class="py function"><a class="dashAnchor" name="//apple_ref/Function/lib.twice"></a><dt id="lib.twice">lib.twice(x)</dt><dd><p>{what}</p></dd></dl></body></html>"#
    );
    std::fs::write(res.join("Documents/lib.html"), page).unwrap();
    let index = res.join("docSet.dsidx");
    if !index.exists() {
        let db = rusqlite::Connection::open(index).unwrap();
        db.execute_batch("CREATE TABLE searchIndex(id INTEGER PRIMARY KEY, name TEXT, type TEXT, path TEXT);").unwrap();
        db.execute("INSERT INTO searchIndex(name, type, path) VALUES ('lib.twice', 'Function', 'lib.html#//apple_ref/Function/lib.twice')", [])
            .unwrap();
    }
}

/// The tools override is process-wide: tests that set it take turns.
static TOOLS: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn an_imported_page_is_reimported_only_when_confirmed() {
    let _turn = TOOLS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut s = session();
    let root = std::env::temp_dir().join(format!("edu-app-docs-{}", std::process::id()));
    docset(&root, "Doubles a number.");
    edu_tools::config::set_override(Some(edu_tools::config::parse(&format!("[docs]\ndocsets = {:?}\n", root.to_string_lossy())).unwrap()));
    let before = s.doc().unwrap().current_slide().unwrap().shapes.len();
    let r = s.execute("edu.importDocs", &json!({"source": "docset", "docset": "Lib", "symbol": "lib.twice", "highlight": ["x"]})).unwrap();
    let text = |s: &Session, id: &Value| element::read(&shape(s, id)).unwrap().unwrap().data["text"].as_str().unwrap().to_string();
    assert!(text(&s, &r["id"]).contains("Doubles"));
    let unchanged = s.execute("edu.docsReimport", &json!({"id": r["id"]})).unwrap();
    assert_eq!(unchanged["changed"], false);
    docset(&root, "Triples a number.");
    let asked = s.execute("edu.docsReimport", &json!({"id": r["id"]})).unwrap();
    assert_eq!((asked["changed"].clone(), asked["replaced"].clone()), (json!(true), json!(false)));
    assert!(text(&s, &r["id"]).contains("Doubles"), "nothing replaced without confirm");
    s.execute("edu.docsReimport", &json!({"id": r["id"], "confirm": true})).unwrap();
    let data = element::read(&shape(&s, &r["id"])).unwrap().unwrap().data;
    assert!(data["text"].as_str().unwrap().contains("Triples"));
    assert_eq!(data["highlight"], json!(["x"]), "highlights stay");
    s.execute("edit.undo", &json!({})).unwrap();
    s.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(s.doc().unwrap().current_slide().unwrap().shapes.len(), before, "the import is one undo step");
    // A page edited before inserting goes in as edited, still knowing where it came from.
    let cut =
        s.execute("edu.importDocs", &json!({"source": "docset", "docset": "Lib", "symbol": "lib.twice", "text": "Only the part I kept."})).unwrap();
    let data = element::read(&shape(&s, &cut["id"])).unwrap().unwrap().data;
    assert!(data["text"].as_str().unwrap().contains("part I kept") && !data["text"].as_str().unwrap().contains("Triples"));
    assert_eq!(data["origin"]["symbol"], "lib.twice");
    edu_tools::config::set_override(None);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn new_elements_get_free_labels_and_only_automatic_names_are_relabelled() {
    let mut s = session();
    let a = insert(&mut s, "a = 1");
    let b = insert(&mut s, "b = 2");
    assert_ne!(shape(&s, &a).name, shape(&s, &b).name);
    assert!(shape(&s, &a).name.starts_with("code#") && shape(&s, &b).name.starts_with("code#"));
    tamper(&mut s, &a, |x| x.name = "Code 77".into());
    tamper(&mut s, &b, |x| x.name = "sorting".into());
    let r = s.execute("edu.labelElements", &json!({})).unwrap();
    assert_eq!(r["labelled"], json!([a]));
    assert!(shape(&s, &a).name.starts_with("code#"));
    assert_eq!(shape(&s, &b).name, "sorting");
    s.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(shape(&s, &a).name, "Code 77");
}

#[test]
fn an_element_gives_out_its_source_and_its_pictures_and_writes_them_to_a_file() {
    let mut s = session();
    let id = insert(&mut s, "print('hi')\n");
    let r = s.execute("edu.exportElement", &json!({"id": id})).unwrap();
    assert_eq!((r["text"].as_str(), r["ext"].as_str()), (Some("print('hi')\n"), Some("py")));
    let r = s.execute("edu.exportElement", &json!({"id": id, "format": "svg"})).unwrap();
    let svg = deckcraft_engine::cmd::base64_decode(r["base64"].as_str().unwrap()).unwrap();
    assert!(String::from_utf8_lossy(&svg).contains("<svg"));
    let r = s.execute("edu.exportElement", &json!({"id": id, "format": "png"})).unwrap();
    let png = deckcraft_engine::cmd::base64_decode(r["base64"].as_str().unwrap()).unwrap();
    assert!(png.starts_with(b"\x89PNG"));
    let path = std::env::temp_dir().join(format!("edu-export-{}.py", std::process::id()));
    let r = s.execute("edu.exportElement", &json!({"id": id, "path": path.to_string_lossy()})).unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "print('hi')\n", "{r}");
    let _ = std::fs::remove_file(&path);
    // A shape that is no Edu element, and a format that doesn't exist, are refused.
    let title = s.doc().unwrap().current_slide().unwrap().shapes[0].id.0;
    assert!(s.execute("edu.exportElement", &json!({"id": title})).is_err());
    assert!(s.execute("edu.exportElement", &json!({"id": id, "format": "gif"})).is_err());
}

#[test]
fn a_lesson_has_chapters_from_sections_and_its_folder_holds_the_files_its_elements_use() {
    let mut s = session();
    let root = std::env::temp_dir().join(format!("edu-lesson-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let dir = root.join("week1");
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(dir.join("src/a.py"), "print('a')\n").unwrap();
    std::fs::write(root.join("shared.py"), "print('shared')\n").unwrap();
    s.execute("file.save", &json!({"path": dir.join("lesson.deckcraft").to_str().unwrap()})).unwrap();
    s.execute("edu.insertCode", &json!({"path": "src/a.py", "rect": [40, 40, 200, 60]})).unwrap();
    s.execute("edu.insertCode", &json!({"path": "../shared.py", "rect": [40, 140, 200, 60]})).unwrap();

    let model = s.execute("edu.lessonModel", &json!({})).unwrap();
    let chapters = model["chapters"].as_array().unwrap();
    let sections = s.doc().unwrap().doc.sections.len();
    assert!(sections > 1 && chapters.len() >= sections, "the sample's sections are chapters");
    let slides: usize = chapters.iter().map(|c| c["slides"].as_array().unwrap().len()).sum();
    assert_eq!(slides, s.doc().unwrap().doc.slides.len(), "every slide once");
    assert_eq!(model["files"], json!(["../shared.py", "src/a.py"]));

    let out = root.join("packed");
    let packed = s.execute("edu.exportLessonFolder", &json!({"path": out.to_str().unwrap()})).unwrap();
    assert_eq!((packed["copied"].clone(), packed["outside"].clone()), (json!(["src/a.py"]), json!(["../shared.py"])));
    assert!(out.join("lesson.deckcraft").is_file() && out.join("src/a.py").is_file());
    let mut copy = Session::new();
    copy.execute("file.open", &json!({"path": out.join("lesson.deckcraft").to_str().unwrap()})).unwrap();
    assert_eq!(copy.execute("edu.lessonModel", &json!({})).unwrap()["files"], model["files"], "the copy names the same files");
    assert!(s.execute("edu.exportLessonFolder", &json!({"path": out.to_str().unwrap()})).is_err(), "a folder in use is refused");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_lesson_book_puts_a_cited_element_after_its_paragraph_and_a_slide_without_citations_before_its_notes() {
    let mut s = session();
    let dir = std::env::temp_dir().join(format!("edu-lesson-book-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let code = insert(&mut s, "print(1)\n");
    let label = shape(&s, &code).name;
    s.execute("slide.notes", &json!({"index": 0, "text": format!("First the idea.\n\nThen run {label} and look.")})).unwrap();
    s.execute("slide.notes", &json!({"index": 1, "text": "Plain notes."})).unwrap();
    let (pdf, deck) = (dir.join("book.pdf"), dir.join("book.deckcraft"));
    let r = s.execute("edu.exportLessonPdf", &json!({"path": pdf.to_str().unwrap(), "deck": deck.to_str().unwrap()})).unwrap();
    assert_eq!(r["cited"], 1, "{r}");
    assert!(std::fs::read(&pdf).unwrap().starts_with(b"%PDF"));
    let book = deckcraft_engine::cmd::file::read_presentation_file(deck.to_str().unwrap()).unwrap().doc;
    // Every page's blocks top to bottom: (y, name, Markdown text).
    let pages: Vec<Vec<(f64, String, String)>> = book
        .slides
        .iter()
        .map(|p| {
            let mut v: Vec<_> = p
                .shapes
                .iter()
                .filter(|x| x.ph_type().is_none())
                .map(|x| {
                    let text =
                        edu_core::element::read(x).ok().flatten().and_then(|e| e.data["text"].as_str().map(str::to_string)).unwrap_or_default();
                    (x.xfrm.unwrap().y, x.name.clone(), text)
                })
                .collect();
            v.sort_by(|a, b| a.0.total_cmp(&b.0));
            v
        })
        .collect();
    let flat: Vec<&(f64, String, String)> = pages.iter().flatten().collect();
    let at = |f: &dyn Fn(&(f64, String, String)) -> bool| flat.iter().position(|b| f(b)).unwrap_or_else(|| panic!("{flat:?}"));
    let cited = at(&|b| b.1 == label);
    let paragraph = at(&|b| b.2.contains(&label));
    assert_eq!(cited, paragraph + 1, "the element right after the paragraph naming it");
    assert!(!flat.iter().any(|b| b.1 == "Slide 1"), "a slide whose notes cite shows no picture of itself");
    let picture = at(&|b| b.1 == "Slide 2");
    assert!(at(&|b| b.2.contains("Plain notes.")) > picture, "a slide's picture comes before its notes");
    for page in &pages {
        assert!(!page.last().is_some_and(|b| b.2.starts_with('#')), "no page ends with a heading: {page:?}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_book_runs_a_long_listing_over_pages_inside_them() {
    let mut s = session();
    let dir = std::env::temp_dir().join(format!("edu-long-book-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let code: String = (0..150).map(|i| format!("x{i} = {i}\n")).collect();
    let id = insert(&mut s, &code);
    let label = shape(&s, &id).name;
    let notes: String = (0..60).map(|i| format!("{i}. step {i}\n")).collect();
    s.execute("slide.notes", &json!({"index": 0, "text": format!("Run {label}.\n\n{notes}")})).unwrap();
    let (pdf, deck) = (dir.join("book.pdf"), dir.join("book.deckcraft"));
    s.execute("edu.exportLessonPdf", &json!({"path": pdf.to_str().unwrap(), "deck": deck.to_str().unwrap()})).unwrap();
    let book = deckcraft_engine::cmd::file::read_presentation_file(deck.to_str().unwrap()).unwrap().doc;
    let height = book.slide_size.height;
    let mut pieces = Vec::new();
    let mut all = String::new();
    for page in &book.slides {
        for x in page.shapes.iter().filter(|x| x.ph_type().is_none()) {
            let r = x.xfrm.unwrap();
            assert!(r.y + r.h <= height, "{} ends inside its page", x.name);
            let text = edu_core::element::read(x).ok().flatten().and_then(|e| e.data["text"].as_str().map(str::to_string)).unwrap_or_default();
            if x.name == label {
                assert!(text.starts_with("```") && text.trim_end().ends_with("```"), "each piece is a whole fence: {text}");
                pieces.push(text.clone());
            }
            all.push_str(&text);
        }
    }
    assert!(pieces.len() > 1, "the listing is split: {pieces:?}");
    assert!(all.contains("x0 = 0") && all.contains("x149 = 149") && all.contains("step 59"), "nothing is lost");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn book_notes_number_placed_and_cited_elements_and_keep_one_language() {
    use edu_export::model::{Block, FloatKind, Options, build};
    let mut s = session();
    let code = insert(&mut s, "print(1)\n");
    let code = shape(&s, &code).name;
    let md = s.execute("edu.insertMarkdown", &json!({"text": "| a | b |\n|---|---|\n| 1 | 2 |", "rect": [40, 200, 200, 80]})).unwrap()["id"].clone();
    let table = shape(&s, &md).name;
    let notes = format!(
        "# Colours\nAs @{table} shows, and later @{code}.\n\n![Values](@{table})\n\n::: it\nTesto italiano.\n:::\n::: en\nEnglish text.\n:::\n::: speaker\nNot exported.\n:::\n\nThe end, see @nope#9."
    );
    s.execute("slide.notes", &json!({"index": 0, "text": notes})).unwrap();
    let book = {
        let d = s.doc().unwrap();
        let lesson = edu_export::lesson::lesson(&d.doc, "L");
        build(&d.doc, &lesson, &Options { lang: Some("it".into()), ..Options::default() })
    };
    let first: Vec<&Block> = book.blocks.iter().take_while(|b| !matches!(b, Block::Heading { level: 2, .. })).collect();
    assert!(matches!(first[0], Block::Heading { level: 1, number, text, .. } if number == "1" && text == "Colours"));
    let Block::Text(t) = first[1] else { panic!("{first:?}") };
    assert!(t.contains("[Tabella 1.1](#table-1-1)") && t.contains("[Listato 1.1](#listing-1-1)"), "references, forward too: {t}");
    let floats: Vec<(FloatKind, &str, &str)> =
        first.iter().filter_map(|b| if let Block::Float(f) = b { Some((f.kind, f.number.as_str(), f.name.as_str())) } else { None }).collect();
    assert_eq!(
        floats,
        [(FloatKind::Listing, "1.1", code.as_str()), (FloatKind::Table, "1.1", table.as_str())],
        "cited code placed after its paragraph, the table where placed"
    );
    let text: String = first.iter().filter_map(|b| if let Block::Text(t) = b { Some(t.as_str()) } else { None }).collect();
    assert!(text.contains("Testo italiano") && !text.contains("English text") && !text.contains("Not exported"));
    assert_eq!(book.missing, ["nope#9"]);
    let dir = std::env::temp_dir().join(format!("edu-book-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let page = dir.join("book.html");
    let r = s.execute("edu.exportBook", &json!({"path": page.to_str().unwrap(), "lang": "en"})).unwrap();
    let html = std::fs::read_to_string(&page).unwrap();
    assert!(html.contains("id=\"table-1-1\"") && html.contains("href=\"#table-1-1\""), "a reference links to its float");
    assert!(html.contains("English text") && !html.contains("Testo italiano"), "the language asked for");
    assert!(r["warning"].as_str().is_some_and(|w| w.contains("nope#9")), "{r}");
    let word = dir.join("book.docx");
    s.execute("edu.exportBook", &json!({"path": word.to_str().unwrap()})).unwrap();
    assert!(std::fs::read(&word).unwrap().starts_with(b"PK"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_lesson_web_page_shows_every_visible_slide_with_its_notes_code_and_formulas() {
    let mut s = session();
    let root = std::env::temp_dir().join(format!("edu-lesson-html-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    insert(&mut s, "if a < b:\n    print(\"<tag>\")\n");
    let notes =
        "Explain **why**: $sum_(i=1)^n i$ and $frobnicate(x)$, [see](https://example.org/a) [not](javascript:alert(1)).\n\n- first <b>point</b>";
    s.execute("slide.notes", &json!({"index": 0, "text": notes})).unwrap();
    s.execute("slide.hide", &json!({"index": 1, "hidden": true})).unwrap();
    let hidden = s.doc().unwrap().doc.slides.iter().filter(|x| x.hidden).count();
    assert!(hidden >= 1);
    let visible = s.doc().unwrap().doc.slides.len() - hidden;

    let r = s.execute("edu.exportLessonHtml", &json!({"path": root.to_str().unwrap(), "scale": 0.5})).unwrap();
    assert_eq!(r["slides"], visible);
    assert_eq!(r["unset"][0]["source"], "frobnicate(x)", "a formula that can't be typeset is reported");
    let html = std::fs::read_to_string(root.join("index.html")).unwrap();
    assert_eq!(html.matches("<article").count(), visible, "hidden slides are left out");
    assert!(html.contains("<strong>why</strong>") && html.contains("<svg class=\"math\""), "notes keep Markdown and draw formulas");
    assert!(html.contains("&lt;tag&gt;") && html.contains("&lt;b&gt;") && !html.contains("<b>point"), "code and notes are escaped, not markup");
    assert!(html.contains("desktop app"), "the page says code does not run there");
    assert!(html.contains("<a href=\"https://example.org/a\">see</a>") && !html.contains("javascript:"), "web links only");
    let pictures = std::fs::read_dir(root.join("slides")).unwrap().count();
    assert_eq!(pictures, visible);
    assert!(s.execute("edu.exportLessonHtml", &json!({"path": root.to_str().unwrap()})).is_err(), "a folder in use is refused");
    let _ = std::fs::remove_dir_all(&root);
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn an_asciidoc_lesson_becomes_a_deck_with_sections_notes_and_file_backed_code_and_is_never_overwritten() {
    let mut s = session();
    let dir = std::env::temp_dir().join(format!("edu-app-adoc-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("Demo")).unwrap();
    std::fs::write(dir.join("Demo/blur.py"), "import os\n\ndef main():\n    print('blur')\n\ndef other():\n    pass\n").unwrap();
    let lesson = "= Filters\n:course_title: Vision\n\n== Basics\n\n=== Kernels\nA *kernel* is small.\n\n[.notes]\n--\nExplain kernels.\n--\n\n=== Demo\npycode::Demo/blur.py[fname=main]\n\npyexe::Demo/blur.py[title=\"Run Blur\"]\n\n=== Arrow\narrow::[width=150,height=100,rotate=90,color=green]\n\n== Next\nimage::nowhere.png[]\n";
    std::fs::write(dir.join("lesson.adoc"), lesson).unwrap();
    let path = dir.join("lesson.adoc").to_string_lossy().to_string();
    let r = s.execute("edu.importAsciidoc", &json!({"path": path})).unwrap();
    assert_eq!(r["failed"], json!([]), "{r}");
    assert_eq!(r["missing"], json!(["nowhere.png"]));
    let d = s.doc().unwrap();
    assert_eq!(d.path.as_deref().map(|p| p.ends_with("lesson.deckcraft")), Some(true));
    let names: Vec<&str> = d.doc.sections.iter().map(|x| x.name.as_str()).collect();
    assert_eq!(names, ["Basics", "Next"]);
    let kernels = &d.doc.slides[2];
    assert_eq!(kernels.title(), "Kernels");
    assert!(kernels.notes_text().contains("Explain kernels"));
    let code: Vec<CodeData> = d.doc.slides[3]
        .shapes
        .iter()
        .filter_map(|x| element::read(x).ok().flatten())
        .filter(|e| e.kind == edu_code::kind::KIND)
        .map(|e| serde_json::from_value(e.data).unwrap())
        .collect();
    assert_eq!(code.len(), 1);
    assert!(code[0].text.contains("def main") && !code[0].text.contains("def other"), "only the function: {}", code[0].text);
    // The course's arrow macro: a square arrow (its SVG keeps a square viewBox), turned.
    let arrow = d.doc.slides[4]
        .shapes
        .iter()
        .find(|x| matches!(&x.geom, deckcraft_engine::model::Geom::Preset { name, .. } if name == "rightArrow"))
        .unwrap();
    let x = arrow.xfrm.unwrap();
    assert!((x.w - x.h).abs() < 0.01 && x.rot != 0.0, "{x:?}");
    // A second import never overwrites the deck written by the first.
    let again = s.execute("edu.importAsciidoc", &json!({"path": path})).unwrap_err();
    assert!(again.to_string().contains("exists"), "{again}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A slide file with an Italian chapter beside it: the chapter's sections land in the notes of
/// the slides that show their pictures, as book text that exports with numbered figures.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_chapter_beside_a_lesson_becomes_book_notes_aligned_by_pictures() {
    let mut s = session();
    let dir = std::env::temp_dir().join(format!("edu-app-chapter-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("imgs")).unwrap();
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20"><rect width="40" height="20" fill="red"/></svg>"#;
    std::fs::write(dir.join("imgs/cube.svg"), svg).unwrap();
    std::fs::write(dir.join("imgs/extra.svg"), svg).unwrap();
    let pres = "= Colours\n:imagesdir: imgs\n\n== Intro\nHello.\n\n[.notes]\n--\nSmile.\n--\n\n== Cube\nimage::cube.svg[]\n";
    let ita = "= Colori\n:imagesdir: imgs\n\n== I colori\nTesto introduttivo.\n\n=== Il cubo\nIl cubo in @img#1.\n\n.Il cubo RGB\nimage::cube.svg[]\n\n.Altro\nimage::extra.svg[]\n";
    std::fs::write(dir.join("pres.adoc"), pres).unwrap();
    std::fs::write(dir.join("ita.adoc"), ita).unwrap();
    let r = s.execute("edu.importAsciidoc", &json!({"path": dir.join("pres.adoc").to_string_lossy()})).unwrap();
    assert_eq!(r["chapters"][0]["lang"], "it", "{r}");
    let d = s.doc().unwrap();
    let cube = d.doc.slides.iter().position(|x| x.title() == "Cube").unwrap();
    let notes = d.doc.slides[cube].notes_text();
    assert!(notes.contains("::: it") && notes.contains("## Il cubo") && notes.contains("![Il cubo RGB](@img#1)"), "{notes}");
    assert!(notes.contains("![Altro](imgs/extra.svg)"), "a picture only the chapter has is placed from its file: {notes}");
    let intro = d.doc.slides.iter().find(|x| x.title() == "Intro").map(|x| x.notes_text()).unwrap();
    assert!(!intro.contains("Testo"), "nothing aligns to a slide before the first match: {intro}");

    let out = dir.join("book.html");
    let b = s.execute("edu.exportBook", &json!({"path": out.to_string_lossy()})).unwrap();
    let html = std::fs::read_to_string(&out).unwrap();
    assert!(html.contains("Figura 1.1") && html.contains("Il cubo RGB") && !html.contains(">Cube<"), "{b}");
    assert!(!html.contains("Smile"), "the speaker's notes stay out of the book");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A course manifest builds a library: the lesson's folders copied beside its deck (so its
/// launch buttons point inside the library), `library.toml` in the manifest's order, a re-run
/// keeping what exists, and nothing written into the sources.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_course_manifest_builds_a_self_contained_library() {
    let mut s = session();
    let root = std::env::temp_dir().join(format!("edu-app-course-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let src = root.join("src/CV_1");
    std::fs::create_dir_all(src.join("demo")).unwrap();
    std::fs::write(src.join("demo/run.py"), "print('hi')\n").unwrap();
    std::fs::write(src.join("pres.adoc"), "= Light\n\n== Demo\npyexe::demo/run.py[title=Run]\n\npyexe::demo/old.py[title=Old]\n").unwrap();
    std::fs::create_dir_all(root.join("old/Demo")).unwrap();
    std::fs::write(root.join("old/Demo/old.py"), "print('old')\n").unwrap();
    std::fs::write(
        root.join("src/course.toml"),
        "version = 1\n[[lesson]]\nout = \"02.Vision/CV_1.Light\"\nslides = \"CV_1/pres.adoc\"\nassets = [\"demo\"]\nenv = \"opencv\"\nsearch = [\"../old/Demo\"]\n",
    )
    .unwrap();
    let before = std::fs::read_dir(&src).unwrap().count();
    let lib = root.join("lib");
    let p = json!({"manifest": root.join("src/course.toml").to_string_lossy(), "target": lib.to_string_lossy(), "docs": false});
    let r = s.execute("edu.importCourse", &p).unwrap();
    assert_eq!(r["errors"], json!([]), "{r}");
    assert!(lib.join("02.Vision/CV_1.Light/demo/run.py").is_file() && lib.join("02.Vision/CV_1.Light/CV_1.Light.deckcraft").is_file());
    let tree = std::fs::read_to_string(lib.join("library.toml")).unwrap();
    assert!(tree.contains("02.Vision/CV_1.Light/CV_1.Light.deckcraft"), "{tree}");
    let launch = s
        .execute("file.open", &json!({"path": lib.join("02.Vision/CV_1.Light/CV_1.Light.deckcraft").to_string_lossy()}))
        .and_then(|_| {
            s.doc().map(|d| {
                d.doc
                    .slides
                    .iter()
                    .flat_map(|x| &x.shapes)
                    .filter_map(|x| element::read(x).ok().flatten())
                    .filter(|e| e.kind == "edu.launch")
                    .collect::<Vec<_>>()
            })
        })
        .unwrap();
    assert!(launch[1].data["file"].as_str().unwrap().ends_with("old/Demo/old.py"), "a program found in a search folder is used where it is");
    let launch = &launch[0];
    assert_eq!(launch.data["file"], "demo/run.py", "the button runs the library's copy");
    assert_eq!(launch.data["env"], "opencv", "the lesson's logical environment");
    assert_eq!(std::fs::read_dir(&src).unwrap().count(), before, "nothing written into the sources");
    let again = s.execute("edu.importCourse", &p).unwrap();
    assert_eq!(again["existing"].as_array().map(Vec::len), Some(1));
    // A link asked for later reaches the kept deck: the shared media are seen, not copied.
    #[cfg(unix)]
    {
        std::fs::create_dir_all(root.join("src/media")).unwrap();
        std::fs::write(root.join("src/media/clip.txt"), "frame").unwrap();
        let manifest = std::fs::read_to_string(root.join("src/course.toml")).unwrap();
        let linked = manifest.replace("assets = [\"demo\"]", "assets = [\"demo\", { from = \"media\", to = \"media\", link = true }]");
        std::fs::write(root.join("src/course.toml"), linked).unwrap();
        let third = s.execute("edu.importCourse", &p).unwrap();
        assert_eq!(third["existing"][0]["linked"], 1, "{third}");
        let seen = lib.join("02.Vision/CV_1.Light/media");
        assert!(seen.symlink_metadata().unwrap().file_type().is_symlink());
        assert_eq!(std::fs::read_to_string(seen.join("clip.txt")).unwrap(), "frame");
    }
    let _ = std::fs::remove_dir_all(&root);
}

/// A lesson's documentation block becomes a page looked up with the environment marked Default
/// Python; without one (or with `docs: false`) a note names the symbol instead.
#[cfg(unix)]
#[test]
fn an_asciidoc_help_block_is_looked_up_with_a_python_of_the_user_or_left_as_a_note() {
    if std::process::Command::new("python3").arg("--version").output().is_err() {
        return; // no Python on this machine: nothing to check
    }
    let _turn = TOOLS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = std::env::temp_dir().join(format!("edu-app-adoc-docs-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("lesson.adoc"), "= Text\n\n== Tools\n\n=== Dedent\npyhelp::[textwrap dedent]\n").unwrap();
    let path = dir.join("lesson.adoc").to_string_lossy().to_string();
    let kinds = |s: &Session| -> Vec<(String, String)> {
        let d = s.doc().unwrap();
        d.doc
            .slides
            .iter()
            .flat_map(|sl| sl.shapes.iter())
            .filter_map(|x| element::read(x).ok().flatten())
            .map(|e| (e.kind, e.data["text"].as_str().unwrap_or_default().to_string()))
            .collect()
    };
    for (marked, docs, target) in [(true, json!(true), "a.deckcraft"), (true, json!(false), "b.deckcraft"), (false, json!(true), "c.deckcraft")] {
        let tools = format!("[envs.sys]\npython = \"python3\"\ndefault = {marked}\n");
        edu_tools::config::set_override(Some(edu_tools::config::parse(&tools).unwrap()));
        let mut s = session();
        let target = dir.join(target).to_string_lossy().to_string();
        let r = s.execute("edu.importAsciidoc", &json!({"path": path, "target": target, "docs": docs})).unwrap();
        assert_eq!(r["failed"], json!([]), "{r}");
        // Unmarked, the user's only Python serves the lookup too (D-101).
        let looked_up = docs == json!(true);
        let found = kinds(&s);
        let page = found.iter().find(|(k, _)| k == edu_markdown::kind::DOCS_KIND);
        assert_eq!(page.is_some(), looked_up, "{found:?}");
        if let Some((_, text)) = page {
            assert!(text.contains("dedent("), "{text}");
        } else {
            assert!(found.iter().any(|(_, t)| t.contains("textwrap.dedent") && t.contains("not imported")), "{found:?}");
        }
    }
    edu_tools::config::set_override(None);
    let _ = std::fs::remove_dir_all(&dir);
}

/// `aspect` makes wider slides with the lesson's content centred, as reveal.js shows it on a wide
/// screen; a shape that is no screen's is refused.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn an_asciidoc_lesson_can_be_made_into_wide_slides_with_its_content_centred() {
    let dir = std::env::temp_dir().join(format!("edu-app-adoc-wide-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("lesson.adoc"), "= Wide\n\n== Part\n\n=== Text\nSome words in the middle.\n").unwrap();
    let path = dir.join("lesson.adoc").to_string_lossy().to_string();
    // The slide's width over height, and how far the text's centre is from the slide's, as a share.
    let shape_of = |aspect: &str, name: &str| {
        let mut s = session();
        let target = dir.join(name).to_string_lossy().to_string();
        s.execute("edu.importAsciidoc", &json!({"path": path, "target": target, "aspect": aspect, "docs": false})).unwrap();
        let d = s.doc().unwrap();
        let size = d.doc.slide_size;
        let text = d.doc.slides[2].shapes.iter().find(|x| element::read(x).ok().flatten().is_some()).and_then(|x| x.xfrm).unwrap();
        let off = ((text.x + text.w / 2.0) - size.width / 2.0).abs() / size.width;
        (size.width / size.height, off)
    };
    let (canvas, _) = shape_of("canvas", "a.deckcraft");
    let (wide, off) = shape_of("16:9", "b.deckcraft");
    assert!(canvas < 1.5 && (wide - 16.0 / 9.0).abs() < 0.01, "{canvas} {wide}");
    assert!(off < 0.05, "the content stays in the middle: {off}");
    let mut s = session();
    let bad = s.execute("edu.importAsciidoc", &json!({"path": path, "target": dir.join("c.deckcraft").to_string_lossy(), "aspect": "9:1"}));
    assert!(bad.is_err());
    let _ = std::fs::remove_dir_all(&dir);
}
