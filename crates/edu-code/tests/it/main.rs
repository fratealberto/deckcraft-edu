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
fn a_given_rect_is_kept_and_long_code_is_shrunk_onto_the_slide() {
    let mut s = session();
    let r = s.execute("edu.insertCode", &json!({"text": "x = 1", "rect": [10, 20, 300, 40]})).unwrap();
    let rect = shape(&s, &r["id"]).xfrm.unwrap();
    assert_eq!((rect.x, rect.y, rect.w, rect.h), (10.0, 20.0, 300.0, 40.0));
    let long: String = (0..200).map(|i| format!("print({i})\n")).collect();
    let r = s.execute("edu.insertCode", &json!({"text": long, "language": "python"})).unwrap();
    let rect = shape(&s, &r["id"]).xfrm.unwrap();
    assert!(rect.h <= s.doc().unwrap().doc.slide_size.height, "{rect:?}");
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
    let rebuilt = edu_core::registry::get(kind::KIND).unwrap().fallback(&envelope).unwrap();
    let ShapeKind::Picture { fill } = &x.kind else { panic!("a picture") };
    let stored = s.doc().unwrap().doc.media(fill.svg.unwrap()).unwrap().data.clone();
    assert_eq!(stored.as_slice(), rebuilt.svg.as_slice());
}
