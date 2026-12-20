//! Integration tests of `edu-ui`: the redraw at the end of a handle drag, driven through the
//! engine's pointer path as the canvas drives it, one `after_gesture` call per frame.
//! Also the slide-show steps of an interactive block (`show::decide`), one call per frame.

use std::sync::Once;

use deckcraft_engine::tools::{Mods, PointerEvent, PointerKind};
use deckcraft_engine::{Session, sample};
use edu_code::kind::CodeData;
use edu_core::element;
use serde_json::{Value, json};

fn session() -> Session {
    static REGISTER: Once = Once::new();
    REGISTER.call_once(|| edu_ui::register().expect("registered before the registry is built"));
    let mut s = Session::new();
    sample::open_sample(&mut s).expect("sample");
    s.prefs.snap_to_grid = false;
    s.prefs.smart_guides = false;
    s
}

/// The block's shape width and the width its picture was drawn for.
fn widths(s: &Session, id: &Value) -> (f64, f64) {
    let id = id.as_u64().unwrap() as u32;
    let shape = s.doc().unwrap().current_slide().unwrap().shapes.iter().find(|x| x.id.0 == id).cloned().unwrap();
    let data: CodeData = serde_json::from_value(element::read(&shape).unwrap().unwrap().data).unwrap();
    (shape.xfrm.unwrap().w, data.view.unwrap().width_pt)
}

#[test]
fn a_handle_drag_redraws_the_block_at_its_new_size_in_the_same_undo_step() {
    let mut s = session();
    let text: String = (1..=20).map(|i| format!("value_{i} = {i} * 2  # a long line to cut\n")).collect();
    let id = s.execute("edu.insertCode", &json!({"text": text, "language": "py", "rect": [100, 100, 200, 80]})).unwrap()["id"].clone();
    let mut seen = None;
    edu_ui::fit::after_edit(&mut s, &mut seen).unwrap();
    let steps = s.doc().unwrap().history.undo.len();
    let ev = |kind, x, y| PointerEvent { kind, x, y, mods: Mods::default(), tol: 3.0, pressure: None };
    // Frames: press on the bottom-right handle, drag, release.
    for (kind, x, y) in [(PointerKind::Down, 300.0, 180.0), (PointerKind::Drag, 420.0, 260.0), (PointerKind::Up, 420.0, 260.0)] {
        s.pointer(ev(kind, x, y)).unwrap();
        let redrawn = edu_ui::fit::after_edit(&mut s, &mut seen).unwrap();
        assert_eq!(redrawn.is_empty(), kind != PointerKind::Up, "redrawn only when the drag ends");
    }
    let (shape, picture) = widths(&s, &id);
    assert!(shape > 200.0, "the drag resized the block");
    assert!((shape - picture).abs() < 0.5, "the picture was drawn for the new size");
    assert_eq!(s.doc().unwrap().history.undo.len(), steps + 1, "resize and redraw are one step");

    s.execute("edit.undo", &json!({})).unwrap();
    assert!(edu_ui::fit::after_edit(&mut s, &mut seen).unwrap().is_empty(), "an undo is not an edit");
    assert_eq!(widths(&s, &id), (200.0, 200.0), "one Undo puts back size and picture");
    s.execute("edit.redo", &json!({})).unwrap();
    assert!(edu_ui::fit::after_edit(&mut s, &mut seen).unwrap().is_empty(), "nor is a redo");
    assert!((widths(&s, &id).0 - widths(&s, &id).1).abs() < 0.5, "the redone state is consistent");
}

#[test]
fn a_resize_by_command_is_redrawn_too_but_a_stretched_block_left_alone_is_not() {
    let mut s = session();
    let id = s.execute("edu.insertCode", &json!({"text": "x = 1\ny = 2\n", "rect": [100, 100, 200, 80]})).unwrap()["id"].clone();
    let mut seen = None;
    edu_ui::fit::after_edit(&mut s, &mut seen).unwrap();
    s.execute("shape.setBounds", &json!({"id": id, "x": 100, "y": 100, "w": 300, "h": 120})).unwrap();
    assert_eq!(edu_ui::fit::after_edit(&mut s, &mut seen).unwrap().len(), 1);
    assert_eq!(widths(&s, &id), (300.0, 300.0));

    // Another document: its stretched block (repair declined) stays as it is.
    let saved = s.execute("file.saveBytes", &json!({"format": "deckcraft"})).unwrap();
    s.execute("file.openBytes", &json!({"name": "a.deckcraft", "data": saved["data"]})).unwrap();
    s.execute("slide.go", &json!({"index": 0})).unwrap();
    s.execute("edit.select", &json!({"ids": [id]})).unwrap();
    s.edit(|doc, sel| {
        let shapes = deckcraft_engine::shapes_mut(doc, sel).unwrap();
        shapes.iter_mut().find(|x| Some(u64::from(x.id.0)) == id.as_u64()).unwrap().xfrm.as_mut().unwrap().w = 500.0;
        Ok(())
    })
    .unwrap();
    for _ in 0..3 {
        assert!(edu_ui::fit::after_edit(&mut s, &mut seen).unwrap().is_empty());
    }
}

#[test]
fn a_resized_markdown_text_reflows_at_its_new_width() {
    let mut s = session();
    let text = "Words enough to wrap onto several lines when the column is narrow.";
    let id = s.execute("edu.insertMarkdown", &json!({"text": text, "rect": [100, 100, 500, 200]})).unwrap()["id"].clone();
    let mut seen = None;
    edu_ui::fit::after_edit(&mut s, &mut seen).unwrap();
    s.execute("shape.setBounds", &json!({"id": id, "x": 100, "y": 100, "w": 150, "h": 200})).unwrap();
    assert_eq!(edu_ui::fit::after_edit(&mut s, &mut seen).unwrap().len(), 1);
    let n = id.as_u64().unwrap() as u32;
    let shape = s.doc().unwrap().current_slide().unwrap().shapes.iter().find(|x| x.id.0 == n).cloned().unwrap();
    let data: edu_markdown::kind::MarkdownData = serde_json::from_value(element::read(&shape).unwrap().unwrap().data).unwrap();
    assert_eq!(data.view.map(|v| v.width_pt), Some(150.0), "drawn for the new width, not stretched");
}

#[test]
fn an_interactive_block_holds_the_show_on_its_slide_one_range_per_advance() {
    use deckcraft_anim::ShowState;
    use edu_ui::show::{At, decide};
    session(); // registers the Edu kinds and commands before the first new session
    let mut s = Session::with_new();
    s.execute("slide.new", &json!({"layout": "blank"})).unwrap();
    s.execute("slide.new", &json!({"layout": "blank"})).unwrap();
    // On a middle slide: on the first one a step back is no move the show can see.
    s.execute("slide.go", &json!({"index": 1})).unwrap();
    s.execute("edu.insertCode", &json!({"text": "a\nb\nc\nd\n", "highlight": [1, [3, 4]], "interactive": true})).unwrap();
    let doc = s.doc().unwrap().doc.clone();
    let mut at: Option<At> = None;
    let mut st = ShowState::start_at(&doc, 1);
    // One frame of the show: the input moves `st`, then the hook may keep it where it was.
    let press = |st: &mut ShowState, at: &mut Option<At>, forward: bool| {
        let before = st.clone();
        if forward {
            st.next(&doc);
        } else {
            st.prev(&doc);
        }
        if decide(&doc, 7, at, &before, st) {
            *st = before;
        }
    };
    let shown = |at: &Option<At>| at.map(|a| (a.slide, a.shown));
    press(&mut st, &mut at, true);
    assert_eq!((st.slide, shown(&at)), (1, Some((1, 1))), "the first advance shows the first range");
    press(&mut st, &mut at, true);
    assert_eq!((st.slide, shown(&at)), (1, Some((1, 2))));
    press(&mut st, &mut at, true);
    assert_eq!(st.slide, 2, "after the last range the show moves on");
    press(&mut st, &mut at, false);
    assert_eq!(st.slide, 1, "back to the block's slide");
    press(&mut st, &mut at, false);
    assert_eq!((st.slide, shown(&at)), (1, Some((1, 1))), "going back undoes the last range first");
    press(&mut st, &mut at, false);
    press(&mut st, &mut at, true);
    assert_eq!((st.slide, shown(&at)), (1, Some((1, 1))));
}
