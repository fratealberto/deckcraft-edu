//! # text_size — make an Edu element's text smaller or larger (F7e, D-096)
//!
//! ## What it does
//! `edu.textSize {id, by}` adds `by` points (negative: smaller) to the type size of a code block,
//! Markdown text or documentation page, from the size it shows now (its own, its preset's or the
//! default), kept inside 6–72 pt. It runs the element's own update command, so the element is
//! redrawn and the change is one undo step. The panes' A−/A+ buttons and the show's Ctrl+[ /
//! Ctrl+] use it.
//!
//! ## Upstream touch points
//! `Session::execute`; the slide's shapes through `Session::doc`.

use deckcraft_engine::Session;
use deckcraft_engine::cmd::{CommandSpec, has_doc};
use deckcraft_engine::model::ShapeId;
use edu_core::{element, settings::Settings};
use serde_json::{Value, json};

use crate::bad;

pub(crate) const TEXT_SIZE: &str = "edu.textSize";

/// The sizes the steps stay inside, in points.
const RANGE: std::ops::RangeInclusive<f64> = 6.0..=72.0;

pub(crate) fn spec() -> CommandSpec {
    CommandSpec {
        id: TEXT_SIZE,
        label: "Edu Text Size",
        menu: &[],
        shortcut: None,
        params: "{id: code block, Markdown text or documentation page on any slide, by: points to add (negative: smaller)} → {id, size} (6–72 pt; one undo step)",
        enabled: has_doc,
        run: text_size,
        journal: true,
        undoable: true,
    }
}

fn text_size(s: &mut Session, p: &Value) -> deckcraft_engine::Result<Value> {
    let id = p.get("id").and_then(Value::as_u64).and_then(|n| u32::try_from(n).ok()).ok_or_else(|| bad(TEXT_SIZE, "`id` must be a shape id"))?;
    let by = p.get("by").and_then(Value::as_f64).filter(|b| b.is_finite()).ok_or_else(|| bad(TEXT_SIZE, "`by` must be a number of points"))?;
    let doc = &s.doc()?.doc;
    let settings = Settings::read(doc).map_err(|e| bad(TEXT_SIZE, e))?;
    let (slide, shape) = doc
        .slides
        .iter()
        .enumerate()
        .find_map(|(i, sl)| sl.shapes.iter().find(|x| x.id == ShapeId(id)).map(|x| (i, x)))
        .ok_or_else(|| bad(TEXT_SIZE, "no such shape"))?;
    let e = element::read(shape).map_err(|e| bad(TEXT_SIZE, e))?.ok_or_else(|| bad(TEXT_SIZE, "not an Edu element"))?;
    let (now, update) = if e.kind == edu_code::kind::KIND {
        let data: edu_code::kind::CodeData = serde_json::from_value(e.data).map_err(|e| bad(TEXT_SIZE, e))?;
        let style = data.style.resolve(&settings).unwrap_or(data.style);
        (style.size_pt.unwrap_or(edu_code::kind::DEFAULT_SIZE_PT), "edu.updateCode")
    } else if e.kind == edu_markdown::kind::KIND || e.kind == edu_markdown::kind::DOCS_KIND {
        let data: edu_markdown::kind::MarkdownData = serde_json::from_value(e.data).map_err(|e| bad(TEXT_SIZE, e))?;
        let style = data.style.resolve(&settings).unwrap_or(data.style);
        (style.size_pt.unwrap_or(edu_markdown::kind::DEFAULT_SIZE_PT), "edu.updateMarkdown")
    } else {
        return Err(bad(TEXT_SIZE, format!("a {} element has no text size", e.kind)));
    };
    let size = ((now + by) * 2.0).round() / 2.0;
    let size = size.clamp(*RANGE.start(), *RANGE.end());
    if (size - now).abs() < f64::EPSILON {
        return Ok(json!({"id": id, "size": size}));
    }
    // The update commands act on the current slide's shapes.
    let back = s.doc()?.selection.slide;
    if back != slide {
        s.execute("slide.go", &json!({"index": slide}))?;
    }
    let done = s.execute(update, &json!({"id": id, "size": size}));
    if back != slide {
        s.execute("slide.go", &json!({"index": back}))?;
    }
    done?;
    Ok(json!({"id": id, "size": size}))
}
