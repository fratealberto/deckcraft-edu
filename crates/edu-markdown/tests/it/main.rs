//! Integration tests of `edu-markdown`: the commands driven through the engine, as the GUI,
//! `deckcraft-cli run` and MCP `run_command` drive them.

use std::sync::Once;

use deckcraft_engine::model::{Shape, ShapeKind};
use deckcraft_engine::{Session, sample};
use edu_core::element;
use edu_markdown::kind::{self, MarkdownData};
use serde_json::{Value, json};

fn session() -> Session {
    static REGISTER: Once = Once::new();
    REGISTER.call_once(|| edu_markdown::register().expect("registered before the registry is built"));
    let mut s = Session::new();
    sample::open_sample(&mut s).expect("sample");
    s
}

fn shape(s: &Session, id: &Value) -> Shape {
    let id = id.as_u64().expect("id") as u32;
    s.doc().unwrap().current_slide().unwrap().shapes.iter().find(|x| x.id.0 == id).cloned().expect("shape on the slide")
}

fn data(x: &Shape) -> MarkdownData {
    let envelope = element::read(x).unwrap().expect("an Edu element");
    assert_eq!(envelope.kind, kind::KIND);
    serde_json::from_value(envelope.data).unwrap()
}

#[test]
fn insert_adds_a_picture_sized_to_its_text_in_one_undo_step() {
    let mut s = session();
    let before = s.doc().unwrap().current_slide().unwrap().shapes.len();
    let r = s.execute("edu.insertMarkdown", &json!({"text": "# Title\n\nSome *text*.\n\n- a\n- b\n"})).unwrap();
    assert_eq!(r["formulas"], 0);
    assert!(r.get("warning").is_none());
    let x = shape(&s, &r["id"]);
    let ShapeKind::Picture { fill } = &x.kind else { panic!("a picture") };
    let doc = &s.doc().unwrap().doc;
    assert!(fill.svg.and_then(|id| doc.media(id)).is_some(), "SVG picture");
    let rect = x.xfrm.unwrap();
    let view = data(&x).view.expect("a window");
    assert_eq!((view.width_pt, view.height_pt), (rect.w, rect.h), "the picture has the shape's size");
    assert!(rect.w <= doc.slide_size.width * 0.8 + 0.01);
    s.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(s.doc().unwrap().current_slide().unwrap().shapes.len(), before);
}

#[test]
fn typeset_formulas_pass_quietly_and_refused_ones_are_reported_with_their_reason() {
    let mut s = session();
    let r = s.execute("edu.insertMarkdown", &json!({"text": "Area $pi r^2$ and $$x^2$$"})).unwrap();
    assert_eq!(r["formulas"], 2);
    assert!(r.get("warning").is_none(), "{r}");
    let r = s.execute("edu.updateMarkdown", &json!({"id": r["id"], "text": "Area $pi r^2$ and $nosuchname(x)$"})).unwrap();
    assert_eq!(r["unset"].as_array().map(Vec::len), Some(1), "{r}");
    assert_eq!(r["unset"][0]["source"], "nosuchname(x)");
    assert!(r["warning"].as_str().is_some_and(|w| w.contains("nosuchname")), "{r}");
}

#[test]
fn the_height_follows_new_text_until_the_author_sets_it() {
    let mut s = session();
    let r = s.execute("edu.insertMarkdown", &json!({"text": "One line", "rect": [50, 50, 400, 10]})).unwrap();
    let id = r["id"].clone();
    // A height of its own: kept when the text changes.
    s.execute("edu.updateMarkdown", &json!({"id": id, "text": "One\n\nTwo\n\nThree"})).unwrap();
    assert_eq!(shape(&s, &id).xfrm.unwrap().h, 10.0);
    // Fit to the text once; from then on the height follows it.
    let one = s.execute("edu.insertMarkdown", &json!({"text": "One line"})).unwrap()["id"].clone();
    let h1 = shape(&s, &one).xfrm.unwrap().h;
    s.execute("edu.updateMarkdown", &json!({"id": one, "text": "One\n\nTwo\n\nThree"})).unwrap();
    let h3 = shape(&s, &one).xfrm.unwrap().h;
    assert!(h3 > h1 * 2.0, "{h1} → {h3}");
    let w = shape(&s, &one).xfrm.unwrap().w;
    let d = data(&shape(&s, &one)).view.unwrap();
    assert_eq!((d.width_pt, d.height_pt), (w, h3));
}

#[test]
fn bad_parameters_are_refused_and_nothing_changes() {
    let mut s = session();
    let before = s.doc().unwrap().current_slide().unwrap().shapes.len();
    for p in [
        json!({}),
        json!({"text": 3}),
        json!({"text": "x", "size": "big"}),
        json!({"text": "x", "size": 0}),
        json!({"text": "x", "rect": [0, 0, 0, 10]}),
        json!({"text": "x", "preset": "nope"}),
    ] {
        assert!(s.execute("edu.insertMarkdown", &p).is_err(), "{p}");
    }
    assert_eq!(s.doc().unwrap().current_slide().unwrap().shapes.len(), before);
    assert!(s.execute("edu.updateMarkdown", &json!({"id": 999_999, "text": "x"})).is_err());
}

#[test]
fn a_documentation_page_keeps_its_kind_and_origin_through_an_update() {
    let mut s = session();
    let origin = json!({"source": "python", "tool": "devel", "symbol": "math.sqrt"});
    let id = s.execute("edu.insertDocs", &json!({"text": "## Signature\n\nsqrt(x)", "origin": origin})).unwrap()["id"].clone();
    s.execute("edu.updateMarkdown", &json!({"id": id, "text": "## Signature\n\nsqrt(x, /)", "highlight": ["x"]})).unwrap();
    let envelope = element::read(&shape(&s, &id)).unwrap().unwrap();
    assert_eq!(envelope.kind, kind::DOCS_KIND);
    assert_eq!(envelope.data["origin"], origin, "the origin survives the edit, for Reimport");
    assert_eq!(envelope.data["highlight"], json!(["x"]));
    assert!(s.execute("edu.insertMarkdown", &json!({"text": "x", "origin": origin})).is_err(), "plain text has no origin");
}

#[test]
fn a_long_text_scrolls_in_its_window_and_never_past_its_end() {
    let mut s = session();
    let text: String = (1..=60).map(|i| format!("Paragraph {i} of a long text.\n\n")).collect();
    let id = s.execute("edu.insertMarkdown", &json!({"text": text, "rect": [40, 40, 300, 120]})).unwrap()["id"].clone();
    let top = s.execute("edu.updateMarkdown", &json!({"id": id})).unwrap();
    let content = top["content_pt"].as_f64().unwrap();
    assert!(content > 120.0 && top["scroll_pt"] == 0.0, "{top}");
    let end = s.execute("edu.updateMarkdown", &json!({"id": id, "scroll_pt": 1e6})).unwrap();
    let scrolled = end["scroll_pt"].as_f64().unwrap();
    assert!(scrolled > 0.0 && scrolled <= content - 120.0 + 0.5, "the last line stops at the window's bottom: {end}");
    assert_eq!(data(&shape(&s, &id)).view.map(|v| v.scroll_pt), Some(scrolled), "the position is saved");
    let back = s.execute("edu.updateMarkdown", &json!({"id": id, "scroll_pt": -5})).unwrap();
    assert_eq!(back["scroll_pt"], 0.0);
}
