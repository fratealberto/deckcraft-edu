//! # command — `edu.insertMarkdown`, `edu.insertDocs` and `edu.updateMarkdown`
//!
//! ## What it does
//! `edu.insertDocs` is `edu.insertMarkdown` for an imported documentation page: the `edu.docs`
//! kind, with its `origin` (where the page came from, for Reimport). `edu.updateMarkdown` changes
//! either kind. Both take `highlight`, words marked wherever they appear.
//!
//! `edu.insertMarkdown` adds an `edu.markdown` element to the current slide: its width is the
//! `rect`'s (or the text's natural width, at most 80 % of the slide) and its height the text's.
//! `edu.updateMarkdown` changes fields and redraws at the shape's size; when the height was the
//! text's height, it follows the new text. Both report the formulas shown as source and why (D-074).
//!
//! ## Libraries used and why
//! `deckcraft-engine` (`CommandSpec`, `Session::edit`), `edu-core` (envelope, pictures).
//!
//! ## Rust concepts used here
//! Same patterns as `edu_code::command` (plain `fn` commands, let-else).
//!
//! ## Upstream touch points
//! Registered through `deckcraft_engine::register_specs` (seam S4).

use deckcraft_engine::cmd::{CommandSpec, has_slide};
use deckcraft_engine::model::style::PictureFill;
use deckcraft_engine::model::{Presentation, Shape, ShapeId, ShapeKind, Xfrm};
use deckcraft_engine::{EngineError, Session};
use edu_core::element::{self, Envelope};
use edu_core::fallback::Fallback;
use edu_core::settings::Context;
use serde_json::{Value, json};

use crate::kind::{self, MarkdownData, Notes, View};

const INSERT: &str = "edu.insertMarkdown";
const INSERT_DOCS: &str = "edu.insertDocs";
const UPDATE: &str = "edu.updateMarkdown";
/// Longest alt-text excerpt, in characters.
const ALT_TEXT: usize = 200;
/// Without a `rect`, a new element is at most this share of the slide wide.
const MAX_SHARE: f64 = 0.8;
/// A height within this many points of the text's counts as "follows the text".
const FOLLOW_PT: f64 = 1.0;

pub(crate) fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec {
            id: INSERT,
            label: "Markdown Text",
            menu: &[],
            shortcut: None,
            params: params_doc(INSERT),
            enabled: has_slide,
            run: insert,
            journal: true,
            undoable: true,
        },
        CommandSpec {
            id: INSERT_DOCS,
            label: "Documentation Page",
            menu: &[],
            shortcut: None,
            params: params_doc(INSERT_DOCS),
            enabled: has_slide,
            run: insert_docs,
            journal: true,
            undoable: true,
        },
        CommandSpec {
            id: UPDATE,
            label: "Update Markdown Text",
            menu: &[],
            shortcut: None,
            params: params_doc(UPDATE),
            enabled: has_slide,
            run: update,
            journal: true,
            undoable: true,
        },
    ]
}

/// The params text of `cmd`.
fn params_doc(cmd: &str) -> &'static str {
    if cmd == INSERT_DOCS {
        "{text: the page's Markdown, origin?: {source, tool, symbol, version, sections, imported} (kept for Reimport), highlight?: [word], and the fields of edu.insertMarkdown} → {id, formulas, unset: [{source, reason}], warning?}"
    } else if cmd == INSERT {
        "{text: Markdown (CommonMark, GitHub tables, task lists; $…$ and $$…$$ formulas in Typst math, or LaTeX; asciimath:[…], latexmath:[…], typstmath:[…], stem:[…] and ```asciimath/```latexmath/```typstmath/```math fences name the notation), font?: family (default: the theme's fonts), size?: pt (default 20), theme?: code highlighter theme (light|dark|deck…), math?: notation of $…$ and stem:[…] formulas (typst|latex|asciimath; empty: Typst or LaTeX for $…$, AsciiMath for stem:), align?: left|center|right|justify (paragraphs; empty clears), color?: #RRGGBB text colour (empty: the deck's), preset?: deck style preset (empty clears), highlight?: [word] (marked wherever they appear), rect?: [x,y,w,h] (w is the text column; default: the text's width, at most 80 % of the slide, and its height)} → {id, formulas, unset: [{source, reason}], warning?}"
    } else {
        "{id: shape id (edu.markdown or edu.docs), text?: Markdown, highlight?: [word] ([] clears), origin?: object (edu.docs), font?: family, size?: pt, theme?: code highlighter theme, math?: typst|latex|asciimath (empty: automatic), align?: left|center|right|justify, color?: #RRGGBB, preset?: deck style preset (empty clears), rect?: [x,y,w,h] (default: the shape's size; the height follows the text when it did), scroll_pt?: points the text is scrolled up in its window (kept within the text)} → {id, formulas, unset: [{source, reason}], scroll_pt, content_pt, warning?}"
    }
}

fn bad(cmd: &str, msg: impl std::fmt::Display) -> EngineError {
    EngineError::BadParams { cmd: cmd.into(), msg: msg.to_string() }
}

/// Apply the style and text parameters present in `p` to `data`.
fn apply(cmd: &str, p: &Value, data: &mut MarkdownData) -> Result<(), EngineError> {
    let get = |key: &str| p.get(key).filter(|v| !v.is_null());
    let string =
        |key: &str| get(key).map(|v| v.as_str().map(str::to_string).ok_or_else(|| bad(cmd, format!("`{key}` must be a string")))).transpose();
    if let Some(text) = string("text")? {
        data.text = text;
    }
    if let Some(font) = string("font")? {
        data.style.font = Some(font).filter(|f| !f.is_empty());
    }
    if let Some(theme) = string("theme")? {
        data.style.theme = Some(theme).filter(|t| !t.is_empty());
    }
    if let Some(math) = string("math")? {
        if !math.is_empty() && crate::kind::math_notation(&math).is_none() {
            return Err(bad(cmd, "`math` must be typst, latex, asciimath or empty"));
        }
        data.style.math = Some(math).filter(|m| !m.is_empty());
    }
    if let Some(align) = string("align")? {
        if !align.is_empty() && !crate::kind::ALIGN.contains(&align.as_str()) {
            return Err(bad(cmd, "`align` must be left, center, right, justify or empty"));
        }
        data.style.align = Some(align).filter(|a| !a.is_empty());
    }
    if let Some(color) = string("color")? {
        if !color.is_empty() && crate::kind::parse_hex(&color).is_none() {
            return Err(bad(cmd, "`color` must be #RRGGBB or empty"));
        }
        data.style.color = Some(color).filter(|c| !c.is_empty());
    }
    if let Some(preset) = string("preset")? {
        data.style.preset = Some(preset).filter(|t| !t.is_empty());
    }
    if let Some(v) = get("size") {
        data.style.size_pt = Some(v.as_f64().ok_or_else(|| bad(cmd, "`size` must be a number"))?);
    }
    if let Some(v) = get("highlight") {
        let wrong = || bad(cmd, "`highlight` must be a list of words");
        data.highlight =
            v.as_array().ok_or_else(wrong)?.iter().map(|w| w.as_str().map(str::to_string).ok_or_else(wrong)).collect::<Result<_, _>>()?;
    }
    if let Some(v) = get("origin") {
        if !v.is_object() {
            return Err(bad(cmd, "`origin` must be an object"));
        }
        data.other.insert("origin".into(), v.clone());
    }
    Ok(())
}

fn rect(cmd: &str, p: &Value) -> Result<Option<Xfrm>, EngineError> {
    let Some(v) = p.get("rect").filter(|v| !v.is_null()) else { return Ok(None) };
    let n: Vec<f64> = v.as_array().map(|a| a.iter().filter_map(Value::as_f64).filter(|x| x.is_finite()).collect()).unwrap_or_default();
    match n[..] {
        [x, y, w, h] if kind::VIEW_RANGE.contains(&w) && kind::VIEW_RANGE.contains(&h) => Ok(Some(Xfrm::new(x, y, w, h))),
        _ => Err(bad(cmd, "`rect` must be [x, y, w, h] in points, with w and h from 1 to 10000")),
    }
}

fn context(s: &Session, cmd: &str) -> Result<Context, EngineError> {
    Context::of(&s.doc()?.doc).map_err(|e| bad(cmd, e))
}

fn draw(cmd: &str, cx: &Context, data: &MarkdownData) -> Result<(Fallback, Notes), EngineError> {
    kind::fallback(data, cx).map_err(|e| bad(cmd, e))
}

fn measure(cmd: &str, cx: &Context, data: &MarkdownData) -> Result<(f64, f64), EngineError> {
    kind::measure(data, cx).map_err(|e| bad(cmd, e))
}

/// The command's answer: the id, the formulas, those shown as source and a warning about them.
fn answer(id: u32, notes: Notes) -> Value {
    let unset: Vec<Value> = notes.unset.iter().map(|(source, why)| json!({"source": source, "reason": why})).collect();
    let mut out = json!({"id": id, "formulas": notes.formulas, "unset": unset});
    if let Some((source, why)) = notes.unset.first() {
        out["warning"] = json!(format!("{} formula(s) shown as source; first: ${source}$: {why}", notes.unset.len()));
    }
    out
}

fn dress(doc: &mut Presentation, cmd: &str, shape: &mut Shape, element: &str, data: &MarkdownData, pictures: Fallback) -> Result<(), EngineError> {
    edu_core::repair::set_pictures(doc, shape, pictures).map_err(|e| bad(cmd, e))?;
    let excerpt: String = data.text.chars().take(ALT_TEXT).collect();
    shape.descr = if element == kind::DOCS_KIND { format!("Documentation: {excerpt}") } else { format!("Text: {excerpt}") };
    let envelope = Envelope { kind: element.into(), version: kind::VERSION, data: serde_json::to_value(data).map_err(|e| bad(cmd, e))? };
    element::write(shape, &envelope).map_err(|e| bad(cmd, e))
}

fn insert(s: &mut Session, p: &Value) -> deckcraft_engine::Result<Value> {
    if p.get("origin").is_some_and(|o| !o.is_null()) {
        return Err(bad(INSERT, "`origin` belongs to a documentation page: use edu.insertDocs"));
    }
    insert_as(s, p, INSERT, kind::KIND)
}

fn insert_docs(s: &mut Session, p: &Value) -> deckcraft_engine::Result<Value> {
    insert_as(s, p, INSERT_DOCS, kind::DOCS_KIND)
}

fn insert_as(s: &mut Session, p: &Value, cmd: &'static str, element: &'static str) -> deckcraft_engine::Result<Value> {
    if p.get("text").and_then(Value::as_str).is_none() {
        return Err(bad(cmd, "`text` (Markdown) is required"));
    }
    let mut data = MarkdownData::default();
    apply(cmd, p, &mut data)?;
    let cx = context(s, cmd)?;
    let slide = s.doc()?.doc.slide_size;
    let xfrm = match rect(cmd, p)? {
        Some(r) => {
            data.view = Some(View::new(r.w, r.h));
            r
        }
        None => {
            let (natural, _) = measure(cmd, &cx, &data)?;
            let w = natural.min(slide.width * MAX_SHARE).max(1.0);
            data.view = Some(View::new(w, 1.0));
            let h = measure(cmd, &cx, &data)?.1.clamp(1.0, slide.height.max(1.0));
            data.view = Some(View::new(w, h));
            Xfrm::new((slide.width - w) / 2.0, (slide.height - h) / 2.0, w, h)
        }
    };
    let (pictures, notes) = draw(cmd, &cx, &data)?;
    let id = s.edit(|doc, sel| {
        let id = ShapeId(doc.alloc_id().ok_or_else(|| bad(cmd, "the presentation has no room for more objects"))?);
        let mut shape = Shape { id, name: edu_core::label::next(doc, element).unwrap_or_default(), xfrm: Some(xfrm), ..Default::default() };
        shape.kind = ShapeKind::Picture { fill: PictureFill::default() };
        dress(doc, cmd, &mut shape, element, &data, pictures)?;
        deckcraft_engine::shapes_mut(doc, sel).ok_or_else(|| bad(cmd, "no slide"))?.push(shape);
        sel.shapes = vec![id];
        sel.text = None;
        Ok(id)
    })?;
    Ok(answer(id.0, notes))
}

fn update(s: &mut Session, p: &Value) -> deckcraft_engine::Result<Value> {
    let id = p.get("id").and_then(Value::as_u64).and_then(|n| u32::try_from(n).ok()).ok_or_else(|| bad(UPDATE, "`id` (a shape id) is required"))?;
    let not_md = || bad(UPDATE, format!("shape {id} is not a Markdown element on the current slide"));
    let shape = s.doc()?.current_slide().and_then(|slide| slide.shapes.iter().find(|x| x.id.0 == id)).cloned().ok_or_else(not_md)?;
    let envelope =
        element::read(&shape).map_err(|e| bad(UPDATE, e))?.filter(|e| e.kind == kind::KIND || e.kind == kind::DOCS_KIND).ok_or_else(not_md)?;
    let element_kind = envelope.kind.clone();
    let mut data: MarkdownData = serde_json::from_value(envelope.data).map_err(|e| bad(UPDATE, e))?;
    let cx = context(s, UPDATE)?;
    let mut xfrm = shape.xfrm.unwrap_or_default();
    let mut scroll = data.view.map_or(0.0, |v| v.scroll_pt);
    if let Some(v) = p.get("scroll_pt").filter(|v| !v.is_null()) {
        scroll = v.as_f64().filter(|x| x.is_finite()).ok_or_else(|| bad(UPDATE, "`scroll_pt` must be a number"))?;
    }
    // Did the height follow the text before this change?
    data.view = Some(View::new(xfrm.w, xfrm.h));
    let follows = measure(UPDATE, &cx, &data).map(|(_, h)| (h - xfrm.h).abs() <= FOLLOW_PT).unwrap_or(false);
    apply(UPDATE, p, &mut data)?;
    if let Some(r) = rect(UPDATE, p)? {
        (xfrm.x, xfrm.y, xfrm.w, xfrm.h) = (r.x, r.y, r.w, r.h);
    } else if follows {
        data.view = Some(View::new(xfrm.w, 1.0));
        xfrm.h = measure(UPDATE, &cx, &data)?.1.clamp(1.0, 10_000.0);
    }
    if !kind::VIEW_RANGE.contains(&xfrm.w) || !kind::VIEW_RANGE.contains(&xfrm.h) {
        return Err(bad(UPDATE, "the shape's size is outside 1–10000 pt; give a `rect`"));
    }
    // The text can't scroll past its end: the last line stays at the window's bottom.
    data.view = Some(View::new(xfrm.w, 1.0));
    let content = measure(UPDATE, &cx, &data)?.1;
    data.view = Some(View { scroll_pt: scroll.clamp(0.0, (content - xfrm.h).max(0.0)), ..View::new(xfrm.w, xfrm.h) });
    let (pictures, notes) = draw(UPDATE, &cx, &data)?;
    s.edit(|doc, sel| {
        let list = deckcraft_engine::shapes_mut(doc, sel).ok_or_else(|| bad(UPDATE, "no slide"))?;
        let mut target = list.iter().find(|x| x.id.0 == id).cloned().ok_or_else(not_md)?;
        target.xfrm = Some(xfrm);
        dress(doc, UPDATE, &mut target, &element_kind, &data, pictures)?;
        let list = deckcraft_engine::shapes_mut(doc, sel).ok_or_else(|| bad(UPDATE, "no slide"))?;
        if let Some(slot) = list.iter_mut().find(|x| x.id.0 == id) {
            *slot = target;
        }
        Ok(())
    })?;
    let mut out = answer(id, notes);
    out["scroll_pt"] = json!(data.view.map_or(0.0, |v| v.scroll_pt));
    out["content_pt"] = json!(content);
    Ok(out)
}
