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
