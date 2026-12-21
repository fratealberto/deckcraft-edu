//! # convert — turn a text box, a Markdown text or a code block into another of them (UX7)
//!
//! ## What it does
//! `edu.convert {id, to: "code"|"markdown"|"text", language?}` puts a new element of kind `to` in
//! the same place with the same text, then deletes the old one, as one undo step:
//! - code → Markdown wraps the code in a fenced block of its language;
//! - Markdown → code unwraps a text that is one fenced block (its language comes along);
//! - anything → text box keeps the text as it is (Markdown source stays source).
//!
//! ## Libraries used and why
//! The insert commands of each kind (`edu.insertCode`, `edu.insertMarkdown`, upstream's
//! `insert.textBox`) and upstream's `edit.delete`, so each element is built as its own command
//! builds it. A command that runs other commands is still one undo step, as upstream's
//! `edit.paste` is.
//!
//! ## Rust concepts used here
//! - `match (from, to)` on a pair picks the rule for each direction in one place.
//!
//! ## Upstream touch points
//! `Session::execute`, `insert.textBox`, `edit.delete`, `Shape::text`/`xfrm`.

use deckcraft_engine::Session;
use deckcraft_engine::cmd::{CommandSpec, has_doc};
use deckcraft_engine::model::ShapeId;
use edu_core::element;
use serde_json::{Value, json};

use crate::bad;

pub(crate) const CONVERT: &str = "edu.convert";

pub(crate) fn spec() -> CommandSpec {
    CommandSpec {
        id: CONVERT,
        label: "Convert Edu Element",
        menu: &[],
        shortcut: None,
        params: "{id: text box, Markdown text or code block, to: code|markdown|text, language?: for code (default: the fenced block's, else plain text)} → {id} (same place and text; one undo step)",
        enabled: has_doc,
        run: convert,
        journal: true,
        undoable: true,
    }
}

/// What a shape is, for conversion.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Code,
    Markdown,
    Text,
}

impl Kind {
    fn parse(name: &str) -> Option<Kind> {
        match name {
            "code" => Some(Kind::Code),
            "markdown" => Some(Kind::Markdown),
            "text" => Some(Kind::Text),
            _ => None,
        }
    }
}

/// `text` when it is one fenced block: its language and body.
fn fenced(text: &str) -> Option<(String, String)> {
    let trimmed = text.trim();
    let rest = trimmed.strip_prefix("```")?;
    let (info, body) = rest.split_once('\n')?;
    let body = body.strip_suffix("```")?;
    (!body.contains("\n```")).then(|| (info.trim().to_string(), body.strip_suffix('\n').unwrap_or(body).to_string()))
}

fn convert(s: &mut Session, p: &Value) -> deckcraft_engine::Result<Value> {
    let id = p.get("id").and_then(Value::as_u64).and_then(|n| u32::try_from(n).ok()).ok_or_else(|| bad(CONVERT, "`id` must be a shape id"))?;
    let to = p.get("to").and_then(Value::as_str).and_then(Kind::parse).ok_or_else(|| bad(CONVERT, "`to` must be code, markdown or text"))?;
    let slide = s.doc()?.current_slide().ok_or_else(|| bad(CONVERT, "no slide"))?;
    let shape = slide.shapes.iter().find(|x| x.id == ShapeId(id)).ok_or_else(|| bad(CONVERT, "no such shape on the current slide"))?;
    let x = shape.xfrm.ok_or_else(|| bad(CONVERT, "the shape has no place on the slide"))?;
    let rect = json!([x.x, x.y, x.w, x.h]);
    let (from, text, language) = match element::read(shape).map_err(|e| bad(CONVERT, e))? {
        Some(e) if e.kind == edu_code::kind::KIND => (Kind::Code, str_of(&e.data, "text"), str_of(&e.data, "language")),
        Some(e) if e.kind == edu_markdown::kind::KIND => (Kind::Markdown, str_of(&e.data, "text"), String::new()),
        Some(e) => return Err(bad(CONVERT, format!("a {} element can't be converted", e.kind))),
        None => match &shape.text {
            Some(body) => (Kind::Text, body.text(), String::new()),
            None => return Err(bad(CONVERT, "the shape holds no text")),
        },
    };
    if from == to {
        return Err(bad(CONVERT, "the shape already is of that kind"));
    }
    let wanted = p.get("language").and_then(Value::as_str).map(str::to_string);
    let made = match to {
        Kind::Code => {
            let (language, text) = match (from, fenced(&text)) {
                (Kind::Markdown, Some((lang, body))) => (wanted.unwrap_or(lang), body),
                _ => (wanted.unwrap_or_default(), text),
            };
            s.execute("edu.insertCode", &json!({"text": text, "language": language, "rect": rect}))?
        }
        Kind::Markdown => {
            let text = if from == Kind::Code { format!("```{language}\n{}\n```", text.trim_end_matches('\n')) } else { text };
            s.execute("edu.insertMarkdown", &json!({"text": text, "rect": rect}))?
        }
        Kind::Text => s.execute("insert.textBox", &json!({"text": text, "rect": rect}))?,
    };
    s.execute("edit.delete", &json!({"ids": [id]}))?;
    let new = made.get("id").cloned().unwrap_or(Value::Null);
    if let Some(new_id) = new.as_u64().and_then(|n| u32::try_from(n).ok()) {
        s.edit(|_, sel| {
            sel.shapes = vec![ShapeId(new_id)];
            Ok(())
        })?;
    }
    Ok(json!({"id": new}))
}

fn str_of(data: &Value, key: &str) -> String {
    data.get(key).and_then(Value::as_str).unwrap_or_default().to_string()
}

#[cfg(test)]
mod tests {
    use super::fenced;

    #[test]
    fn only_a_text_that_is_one_fenced_block_unwraps() {
        assert_eq!(fenced("```py\nx = 1\n```\n"), Some(("py".into(), "x = 1".into())));
        assert_eq!(fenced("intro\n```py\nx\n```"), None);
        assert_eq!(fenced("```\na\n```\n```\nb\n```"), None);
    }
}
