//! Integration tests of `edu-code`: the `edu.insertCode` command driven through the engine, as
//! the GUI, `deckcraft-cli run` and MCP `run_command` drive it.

use std::sync::Once;

use deckcraft_engine::model::{Shape, ShapeKind};
use deckcraft_engine::{Session, sample};
use edu_code::kind::{self, CodeData};
use edu_core::element;
use serde_json::{Value, json};

/// A session on the sample deck, with the Edu commands registered before any command runs.
fn session() -> Session {
    static REGISTER: Once = Once::new();
    REGISTER.call_once(|| edu_code::register().expect("registered before the registry is built"));
    let mut s = Session::new();
    sample::open_sample(&mut s).expect("sample");
    s
}

fn shape(s: &Session, id: &Value) -> Shape {
    let id = id.as_u64().expect("id") as u32;
    s.doc().unwrap().current_slide().unwrap().shapes.iter().find(|x| x.id.0 == id).cloned().expect("shape on the slide")
}

#[test]
fn insert_code_adds_a_selected_element_with_both_pictures_in_one_undo_step() {
    let mut s = session();
    let before = s.doc().unwrap().current_slide().unwrap().shapes.len();
    let r = s.execute("edu.insertCode", &json!({"text": "def f():\n    return 1\n", "language": "py", "size": 18})).unwrap();
    assert_eq!(r["syntax"], "Python");
    let x = shape(&s, &r["id"]);
    assert_eq!(s.doc().unwrap().selection.shapes, vec![x.id]);
    let envelope = element::read(&x).unwrap().expect("an Edu element");
    assert_eq!(envelope.kind, kind::KIND);
    let data: CodeData = serde_json::from_value(envelope.data).unwrap();
    assert_eq!((data.text.as_str(), data.language.as_str(), data.style.size_pt), ("def f():\n    return 1\n", "py", Some(18.0)));
    let ShapeKind::Picture { fill } = &x.kind else { panic!("a picture") };
    let doc = &s.doc().unwrap().doc;
    assert_eq!(doc.media(fill.media).map(|m| m.content_type.as_str()), Some("image/png"));
    assert_eq!(fill.svg.and_then(|id| doc.media(id)).map(|m| m.content_type.as_str()), Some("image/svg+xml"));
    let slide = doc.slide_size;
    let rect = x.xfrm.expect("placed");
    assert!(rect.x >= 0.0 && rect.y >= 0.0 && rect.x + rect.w <= slide.width && rect.y + rect.h <= slide.height, "on the slide");
    s.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(s.doc().unwrap().current_slide().unwrap().shapes.len(), before);
}

#[test]
fn a_given_rect_is_kept_and_long_code_is_cut_to_the_slide_at_its_own_size() {
    let mut s = session();
    let r = s.execute("edu.insertCode", &json!({"text": "x = 1", "rect": [10, 20, 300, 40]})).unwrap();
    let rect = shape(&s, &r["id"]).xfrm.unwrap();
    assert_eq!((rect.x, rect.y, rect.w, rect.h), (10.0, 20.0, 300.0, 40.0));
    let long: String = (0..200).map(|i| format!("print({i})\n")).collect();
    let r = s.execute("edu.insertCode", &json!({"text": long, "language": "python"})).unwrap();
    let x = shape(&s, &r["id"]);
    let rect = x.xfrm.unwrap();
    assert!(rect.h <= s.doc().unwrap().doc.slide_size.height, "{rect:?}");
    assert_eq!(view_of(&x), (rect.w, rect.h), "the pictures have the shape's size: nothing is stretched");
    assert_eq!(code(&x).style.size_pt, None, "the default type size is kept");
}

fn code(x: &Shape) -> CodeData {
    serde_json::from_value(element::read(x).unwrap().unwrap().data).unwrap()
}

fn view_of(x: &Shape) -> (f64, f64) {
    let v = code(x).view.expect("a window");
    (v.width_pt, v.height_pt)
}

fn svg_of(s: &Session, x: &Shape) -> String {
    let ShapeKind::Picture { fill } = &x.kind else { panic!("a picture") };
    String::from_utf8_lossy(&s.doc().unwrap().doc.media(fill.svg.unwrap()).unwrap().data).into_owned()
}

#[test]
fn update_redraws_at_the_new_size_with_the_same_type_and_undoes_in_one_step() {
    let mut s = session();
    let text: String = (1..=40).map(|i| format!("value_{i} = {i} * 2\n")).collect();
    let r = s.execute("edu.insertCode", &json!({"text": text, "language": "py", "size": 16, "rect": [20, 20, 200, 80]})).unwrap();
    let small = shape(&s, &r["id"]);
    s.execute("edu.updateCode", &json!({"id": r["id"], "rect": [20, 20, 600, 400]})).unwrap();
    let big = shape(&s, &r["id"]);
    assert_eq!(view_of(&big), (600.0, 400.0));
    assert_eq!(code(&big).style.size_pt, Some(16.0), "the type size does not follow the window");
    assert!(svg_of(&s, &big).matches("<path").count() > svg_of(&s, &small).matches("<path").count(), "a bigger window shows more code");
    s.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(shape(&s, &r["id"]).xfrm, small.xfrm);
}

#[test]
fn update_without_a_rect_follows_a_resize_made_by_any_command() {
    let mut s = session();
    let r = s.execute("edu.insertCode", &json!({"text": "a = 1\nb = 2\n", "rect": [20, 20, 200, 80]})).unwrap();
    s.edit(|doc, sel| {
        let list = deckcraft_engine::shapes_mut(doc, sel).unwrap();
        let x = list.iter_mut().find(|x| Some(x.id.0 as u64) == r["id"].as_u64()).unwrap();
        x.xfrm.as_mut().unwrap().w = 320.0;
        Ok(())
    })
    .unwrap();
    s.execute("edu.updateCode", &json!({"id": r["id"]})).unwrap();
    assert_eq!(view_of(&shape(&s, &r["id"])), (320.0, 80.0));
}

#[test]
fn line_numbers_and_highlighted_lines_are_stored_and_drawn() {
    let mut s = session();
    let text: String = (1..=6).map(|i| format!("line {i}\n")).collect();
    let r = s.execute("edu.insertCode", &json!({"text": text, "line_numbers": true, "highlight": [2, [4, 5]]})).unwrap();
    let x = shape(&s, &r["id"]);
    let data = code(&x);
    assert_eq!((data.style.line_numbers, data.highlight.clone()), (Some(true), vec![[2, 2], [4, 5]]));
    let band = |svg: &str| svg.matches("#ffeeaa").count();
    assert_eq!(band(&svg_of(&s, &x)), 3, "one band per highlighted line");
    s.execute("edu.updateCode", &json!({"id": r["id"], "highlight": [], "first_line": 3})).unwrap();
    let x = shape(&s, &r["id"]);
    assert_eq!((band(&svg_of(&s, &x)), code(&x).view.unwrap().first_line), (0, 3));
}

#[test]
fn update_refuses_other_shapes_and_bad_parameters_without_changing_anything() {
    let mut s = session();
    let r = s.execute("edu.insertCode", &json!({"text": "x"})).unwrap();
    let doc = s.doc().unwrap().doc.clone();
    let other = s.doc().unwrap().current_slide().unwrap().shapes[0].id.0;
    for p in [
        json!({}),
        json!({"id": other}),
        json!({"id": 999_999}),
        json!({"id": -1}),
        json!({"id": r["id"], "size": 0}),
        json!({"id": r["id"], "highlight": [0]}),
        json!({"id": r["id"], "highlight": [[5, 2]]}),
        json!({"id": r["id"], "highlight": "1-3"}),
        json!({"id": r["id"], "first_line": 0}),
        json!({"id": r["id"], "line_numbers": "yes"}),
        json!({"id": r["id"], "wrap": 1}),
        json!({"id": r["id"], "rect": [0, 0, 1e6, 10]}),
    ] {
        assert!(s.execute("edu.updateCode", &p).is_err(), "{p}");
    }
    assert!(std::sync::Arc::ptr_eq(&doc, &s.doc().unwrap().doc), "nothing changed");
}

#[test]
fn bad_parameters_are_refused_and_change_nothing() {
    let mut s = session();
    let doc = s.doc().unwrap().doc.clone();
    for p in [
        json!({}),
        json!(null),
        json!([1, 2]),
        json!({"text": 5}),
        json!({"text": "x", "size": "big"}),
        json!({"text": "x", "size": 1e308}),
        json!({"text": "x", "theme": "nope"}),
        json!({"text": "x", "rect": "bad"}),
        json!({"text": "x", "rect": [0, 0, 0, 10]}),
        json!({"text": "x".repeat(kind::MAX_TEXT + 1)}),
    ] {
        assert!(s.execute("edu.insertCode", &p).is_err(), "{p}");
    }
    assert!(std::sync::Arc::ptr_eq(&doc, &s.doc().unwrap().doc), "nothing changed");
    assert!(Session::new().execute("edu.insertCode", &json!({"text": "x"})).is_err(), "no presentation open");
}

#[test]
fn the_registered_kind_rebuilds_the_same_picture_from_the_payload() {
    let mut s = session();
    let r = s.execute("edu.insertCode", &json!({"text": "let x = 1;", "language": "rs", "theme": "dark"})).unwrap();
    let x = shape(&s, &r["id"]);
    let envelope = element::read(&x).unwrap().unwrap();
    let rebuilt = edu_core::registry::get(kind::KIND).unwrap().fallback(&envelope, &edu_core::settings::Context::default()).unwrap();
    let ShapeKind::Picture { fill } = &x.kind else { panic!("a picture") };
    let stored = s.doc().unwrap().doc.media(fill.svg.unwrap()).unwrap().data.clone();
    assert_eq!(stored.as_slice(), rebuilt.svg.as_slice());
}

/// The Edu elements of the active presentation, on any slide.
fn elements(s: &Session) -> Vec<Shape> {
    s.doc().unwrap().doc.slides.iter().flat_map(|slide| slide.shapes.iter()).filter(|x| element::is_element(x)).cloned().collect()
}

/// Save the active presentation as `format` and open the bytes as a new document.
fn reopen(s: &mut Session, format: &str) {
    let saved = s.execute("file.saveBytes", &json!({"format": format})).unwrap();
    s.execute("file.openBytes", &json!({"name": format!("lesson.{format}"), "data": saved["data"]})).unwrap();
}

#[test]
fn a_code_block_survives_native_and_pptx_round_trips_and_stays_editable() {
    for format in ["deckcraft", "pptx"] {
        let mut s = session();
        let r = s
            .execute(
                "edu.insertCode",
                &json!({"text": "def f(x):\n    return x * 2\n", "language": "py", "line_numbers": true, "highlight": [2], "rect": [40, 60, 300, 90]}),
            )
            .unwrap();
        let before = shape(&s, &r["id"]);
        let svg_before = svg_of(&s, &before);
        reopen(&mut s, format);
        let back = elements(&s);
        assert_eq!(back.len(), 1, "{format}: one Edu element");
        let back = &back[0];
        assert_eq!(element::read(back).unwrap(), element::read(&before).unwrap(), "{format}: same envelope");
        for tag in [element::TAG_KIND, element::TAG_VERSION, element::TAG_PAYLOAD] {
            assert!(back.tags.iter().any(|(n, _)| n == tag), "{format}: {tag} kept");
        }
        let ShapeKind::Picture { fill } = &back.kind else { panic!("{format}: still a picture") };
        let doc = &s.doc().unwrap().doc;
        assert_eq!(doc.media(fill.media).map(|m| m.content_type.as_str()), Some("image/png"), "{format}: PNG kept");
        assert_eq!(svg_of(&s, back), svg_before, "{format}: SVG kept unchanged");
        let (b, a) = (before.xfrm.unwrap(), back.xfrm.unwrap());
        assert!((a.w - b.w).abs() < 0.01 && (a.h - b.h).abs() < 0.01, "{format}: same size {a:?} vs {b:?}");
        // Still an Edu element for the commands: it can be updated after reopening.
        let id = back.id.0;
        let on_slide = s.doc().unwrap().current_slide().is_some_and(|sl| sl.shapes.iter().any(|x| x.id.0 == id));
        assert!(on_slide, "{format}: the element is on the current slide after reopening");
        s.execute("edu.updateCode", &json!({"id": id, "highlight": [1]})).unwrap();
        assert_eq!(code(&elements(&s)[0]).highlight, vec![[1, 1]], "{format}");
    }
}

/// A temporary lesson folder with `src/demo.py`, removed when dropped.
struct Lesson(std::path::PathBuf);

impl Lesson {
    fn new(tag: &str) -> Self {
        let root = std::env::temp_dir().join(format!("edu-lesson-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(root.join("src/demo.py"), "import math\n\n# region: core\ndef area(r):\n    return math.pi * r * r\n# endregion\n").unwrap();
        Lesson(root)
    }
    fn deck(&self) -> String {
        self.0.join("lesson.deckcraft").display().to_string()
    }
}

impl Drop for Lesson {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn data_of(s: &Session, id: &Value) -> CodeData {
    serde_json::from_value(element::read(&shape(s, id)).unwrap().unwrap().data).unwrap()
}

fn file_state(s: &mut Session) -> (String, bool) {
    let r = s.execute("edu.sourceStatus", &json!({})).unwrap();
    let b = &r["blocks"][0];
    (b["file"].as_str().unwrap().to_string(), b["edited"].as_bool().unwrap())
}

#[test]
fn a_file_backed_block_follows_its_file_and_never_loses_slide_edits_silently() {
    let lesson = Lesson::new("cycle");
    let mut s = session();
    s.active_mut().unwrap().path = Some(lesson.deck());
    let id =
        s.execute("edu.insertCode", &json!({"path": "src/demo.py", "select": {"region": "core"}, "rect": [40, 40, 400, 120]})).unwrap()["id"].clone();
    let data = data_of(&s, &id);
    assert_eq!(data.text, "def area(r):\n    return math.pi * r * r\n");
    assert_eq!(data.language, "py", "the language comes from the file");
    assert_eq!(data.source.as_ref().map(|s| s.path.as_str()), Some("src/demo.py"));
    assert_eq!(file_state(&mut s), ("ok".into(), false));

    // The file changes: drift, then a refresh that one Undo reverts.
    std::fs::write(lesson.0.join("src/demo.py"), "# region: core\ndef area(r):\n    return 3.14 * r ** 2\n# endregion\n").unwrap();
    assert_eq!(file_state(&mut s).0, "changed");
    assert_eq!(s.execute("edu.refreshSource", &json!({})).unwrap()["refreshed"], json!([id]));
    assert!(data_of(&s, &id).text.contains("3.14"));
    assert_eq!(file_state(&mut s).0, "ok");
    assert_eq!(s.execute("edu.refreshSource", &json!({})).unwrap()["unchanged"], json!([id]));
    s.execute("edit.undo", &json!({})).unwrap();
    assert!(data_of(&s, &id).text.contains("math.pi"));
    s.execute("edit.redo", &json!({})).unwrap();

    // Edited on the slide: a refresh keeps the edit unless forced.
    s.execute("edu.updateCode", &json!({"id": id, "text": "def area(r):\n    return 0\n"})).unwrap();
    assert_eq!(file_state(&mut s), ("ok".into(), true));
    let r = s.execute("edu.refreshSource", &json!({})).unwrap();
    assert_eq!((r["refreshed"].as_array().unwrap().len(), r["skipped"].as_array().unwrap().len()), (0, 1));
    assert!(data_of(&s, &id).text.contains("return 0"));
    s.execute("edu.refreshSource", &json!({"force": true})).unwrap();
    assert!(data_of(&s, &id).text.contains("3.14"));

    // Moved under the lesson folder: relinked; gone: the snapshot stays.
    std::fs::create_dir_all(lesson.0.join("src/old")).unwrap();
    std::fs::rename(lesson.0.join("src/demo.py"), lesson.0.join("src/old/demo.py")).unwrap();
    assert_eq!(file_state(&mut s).0, "relinked");
    s.execute("edu.refreshSource", &json!({})).unwrap();
    assert_eq!(data_of(&s, &id).source.map(|s| s.path), Some("src/old/demo.py".into()));
    std::fs::remove_file(lesson.0.join("src/old/demo.py")).unwrap();
    assert_eq!(file_state(&mut s).0, "missing");
    assert_eq!(s.execute("edu.refreshSource", &json!({})).unwrap()["skipped"].as_array().unwrap().len(), 1);
    assert!(data_of(&s, &id).text.contains("3.14"), "the snapshot is kept");
}

#[test]
fn bad_sources_are_refused_with_the_reason() {
    let lesson = Lesson::new("bad");
    let mut s = session();
    s.active_mut().unwrap().path = Some(lesson.deck());
    for (p, want) in [
        (json!({"path": "src/nothing.py"}), "nothing.py"),
        (json!({"path": "src/demo.py", "select": {"region": "nope"}}), "core"),
        (json!({"path": "src/demo.py", "select": {"symbol": "missing"}}), "missing"),
        (json!({"path": "src/demo.py", "select": "core"}), "select"),
        (json!({"select": {"region": "core"}}), "path"),
    ] {
        let e = s.execute("edu.insertCode", &p).unwrap_err().to_string();
        assert!(e.contains(want), "{p}: {e}");
    }
}

#[test]
fn code_edited_on_the_slide_goes_back_to_its_file_only_when_confirmed_and_safe() {
    let lesson = Lesson::new("write");
    let file = lesson.0.join("src/demo.py");
    let mut s = session();
    s.active_mut().unwrap().path = Some(lesson.deck());
    let id = s.execute("edu.insertCode", &json!({"path": "src/demo.py", "select": {"region": "core"}})).unwrap()["id"].clone();
    s.execute("edu.updateCode", &json!({"id": id, "text": "def area(r):\n    return 3 * r * r\n"})).unwrap();
    let before = std::fs::read_to_string(&file).unwrap();

    // A preview shows the change and writes nothing.
    let preview = s.execute("edu.writeSource", &json!({"id": id})).unwrap();
    let diff = preview["diff"].as_str().unwrap();
    assert!(diff.contains("-    return math.pi * r * r") && diff.contains("+    return 3 * r * r"), "{diff}");
    assert_eq!((preview["changed"].as_bool(), preview["written"].as_bool()), (Some(true), Some(false)));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), before);

    // Confirmed: the region's lines change, markers and the rest stay; the block is in step again.
    assert_eq!(s.execute("edu.writeSource", &json!({"id": id, "confirm": true})).unwrap()["written"], json!(true));
    let after = std::fs::read_to_string(&file).unwrap();
    assert_eq!(after, before.replace("math.pi * r * r", "3 * r * r"));
    assert_eq!(file_state(&mut s), ("ok".into(), false));
    assert_eq!(s.execute("edu.writeSource", &json!({"id": id})).unwrap()["changed"], json!(false));

    // A read-only file is refused.
    s.execute("edu.updateCode", &json!({"id": id, "text": "def area(r):\n    return 0\n"})).unwrap();
    let writable = std::fs::metadata(&file).unwrap().permissions();
    let mut locked = writable.clone();
    locked.set_readonly(true);
    std::fs::set_permissions(&file, locked).unwrap();
    let e = s.execute("edu.writeSource", &json!({"id": id, "confirm": true})).unwrap_err().to_string();
    assert!(e.contains("read-only"), "{e}");
    std::fs::set_permissions(&file, writable).unwrap();

    // Changed by someone else since the block read it: refused, file untouched.
    std::fs::write(&file, after.replace("3 * r", "4 * r")).unwrap();
    let e = s.execute("edu.writeSource", &json!({"id": id, "confirm": true})).unwrap_err().to_string();
    assert!(e.contains("changed"), "{e}");
    assert!(std::fs::read_to_string(&file).unwrap().contains("4 * r"));

    // A plain code block has no file to write to.
    let plain = s.execute("edu.insertCode", &json!({"text": "x = 1\n"})).unwrap()["id"].clone();
    assert!(s.execute("edu.writeSource", &json!({"id": plain})).is_err());
}

#[test]
fn a_wrapped_block_shows_its_long_line_on_more_rows_in_the_same_window() {
    let mut s = session();
    let text = "values = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15]\n";
    let r = s.execute("edu.insertCode", &json!({"text": text, "highlight": [1], "rect": [40, 40, 160, 120]})).unwrap();
    let band = |s: &Session| svg_of(s, &shape(s, &r["id"])).matches("#ffeeaa").count();
    assert_eq!(band(&s), 1);
    s.execute("edu.updateCode", &json!({"id": r["id"], "wrap": true})).unwrap();
    assert_eq!(code(&shape(&s, &r["id"])).style.wrap, Some(true));
    assert!(band(&s) > 1, "the line's rows all carry its band");
}

fn text_of(s: &Session, id: &Value) -> String {
    let data: CodeData = serde_json::from_value(element::read(&shape(s, id)).unwrap().unwrap().data).unwrap();
    data.text
}

#[test]
fn reindent_rewrites_the_code_in_one_undo_step_and_reports_no_change_when_clean() {
    let mut s = session();
    let messy = "fn main() {\nlet x = 1;\n        if x > 0 {\nprintln!(\"{}\", x);\n}\n}\n";
    let r = s.execute("edu.insertCode", &json!({"text": messy, "language": "rust"})).unwrap();
    let id = r["id"].clone();
    let done = s.execute("edu.reindentCode", &json!({"id": id, "width": 2})).unwrap();
    assert_eq!(done["changed"], true);
    let clean = text_of(&s, &id);
    assert!(clean.contains("\n  if x > 0 {\n    println!"), "{clean}");
    let again = s.execute("edu.reindentCode", &json!({"id": id, "width": 2})).unwrap();
    assert_eq!(again["changed"], false);
    s.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(text_of(&s, &id), messy);
    assert!(s.execute("edu.reindentCode", &json!({"id": id, "width": 0})).is_err());
}

#[test]
fn a_long_listing_scrolls_by_lines_and_never_past_its_end() {
    let mut s = session();
    let text: String = (1..=80).map(|i| format!("line_{i} = {i}\n")).collect();
    let id = s.execute("edu.insertCode", &json!({"text": text, "language": "python", "rect": [40, 40, 300, 150]})).unwrap()["id"].clone();
    let r = s.execute("edu.updateCode", &json!({"id": id, "first_line": 10_000})).unwrap();
    let first = r["first_line"].as_u64().unwrap() as usize;
    let cx = edu_core::settings::Context::of(&s.doc().unwrap().doc).unwrap();
    let window = kind::lines(&code(&shape(&s, &id)), &cx);
    assert_eq!(first, 80, "the window starts at the last line at most: {r}");
    assert!(
        window.last_first() > 1 && window.last_first() + window.visible - 1 == 80,
        "a scroll bar's end puts the last line at the bottom: {window:?}"
    );
    let r = s.execute("edu.updateCode", &json!({"id": id, "first_line": 5})).unwrap();
    assert_eq!(r["first_line"], 5);
}
