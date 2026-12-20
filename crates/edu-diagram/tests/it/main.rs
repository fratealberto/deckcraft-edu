//! Integration tests of `edu-diagram`: the commands driven through the engine with a stand-in
//! renderer (`cat` echoes an SVG source back), so no network or diagram tool is needed.
#![cfg(unix)]

use std::sync::Once;

use deckcraft_engine::{Session, sample};
use edu_core::element;
use edu_diagram::kind::{self, DiagramData};
use edu_tools::config::{Renderer, Tools, set_override};
use serde_json::{Value, json};

fn svg(w: u32, h: u32) -> String {
    format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\"><rect width=\"{w}\" height=\"{h}\" fill=\"#36c\"/></svg>")
}

fn session() -> Session {
    static REGISTER: Once = Once::new();
    REGISTER.call_once(|| {
        edu_diagram::register().expect("registered before the registry is built");
        let mut tools = Tools::default();
        tools.renderers.insert("echo".into(), Renderer { cmd: Some("cat".into()), timeout_s: Some(5), ..Default::default() });
        set_override(Some(tools));
    });
    let mut s = Session::new();
    sample::open_sample(&mut s).expect("sample");
    s
}

fn data(s: &Session, id: &Value) -> (DiagramData, f64, f64) {
    let n = id.as_u64().unwrap() as u32;
    let shape = s.doc().unwrap().current_slide().unwrap().shapes.iter().find(|x| x.id.0 == n).cloned().unwrap();
    let envelope = element::read(&shape).unwrap().unwrap();
    assert_eq!(envelope.kind, kind::KIND);
    let x = shape.xfrm.unwrap();
    (serde_json::from_value(envelope.data).unwrap(), x.w, x.h)
}

#[test]
fn insert_renders_with_the_only_renderer_and_keeps_the_svg() {
    let mut s = session();
    let r = s.execute("edu.insertDiagram", &json!({"language": "graphviz", "source": svg(300, 100)})).unwrap();
    assert_eq!(r["by"], "cat");
    let (d, w, h) = data(&s, &r["id"]);
    assert_eq!(d.renderer, "echo");
    assert!(d.svg.contains("<svg"));
    assert!((w / h - 3.0).abs() < 0.05, "the shape has the diagram's aspect: {w} x {h}");
    let listed = s.execute("edu.renderers", &json!({})).unwrap();
    assert_eq!(listed["renderers"][0]["name"], "echo");
    assert_eq!(listed["renderers"][0]["kind"], "program");
}

#[test]
fn a_new_source_renders_again_and_takes_its_aspect_at_the_same_width() {
    let mut s = session();
    let id =
        s.execute("edu.insertDiagram", &json!({"language": "graphviz", "source": svg(300, 100), "rect": [10, 10, 300, 100]})).unwrap()["id"].clone();
    let r = s.execute("edu.updateDiagram", &json!({"id": id, "source": svg(100, 100)})).unwrap();
    assert_eq!(r["by"], "cat");
    let (d, w, h) = data(&s, &id);
    assert!(d.svg.contains("width=\"100\""));
    assert_eq!((w, h), (300.0, 300.0));
    // Nothing changed: no render.
    assert!(s.execute("edu.updateDiagram", &json!({"id": id})).unwrap()["by"].is_null());
}

#[test]
fn bad_input_and_failed_renders_change_nothing() {
    let mut s = session();
    let before = s.doc().unwrap().current_slide().unwrap().shapes.len();
    for p in [
        json!({"source": "x"}),
        json!({"language": "graphviz"}),
        json!({"language": "../etc", "source": "x"}),
        json!({"language": "graphviz", "source": "x", "renderer": "nope"}),
        // The stand-in echoes text that is not an SVG.
        json!({"language": "graphviz", "source": "digraph { a -> b }"}),
    ] {
        assert!(s.execute("edu.insertDiagram", &p).is_err(), "{p}");
    }
    assert_eq!(s.doc().unwrap().current_slide().unwrap().shapes.len(), before);
}
