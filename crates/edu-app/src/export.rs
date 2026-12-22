//! # export — `edu.exportElement`: an element's source or picture as a file (UX27, D-076)
//!
//! ## What it does
//! Gives one Edu element out: its **source** (a code block's code, a Markdown text's or a
//! documentation page's Markdown, a diagram's source) or the **SVG** / **PNG** picture it shows.
//! Without `path` the answer carries the content (text, or base64 for pictures), so automation
//! and the web build can save it themselves; with `path` the file is written (desktop only).
//!
//! ## Libraries used and why
//! `deckcraft-engine` for the deck and base64, `edu-core` to read the element's payload.
//!
//! ## Rust concepts used here
//! - `#[cfg(...)]` on a block keeps file writing out of the web build, where there is no file
//!   system; the web answer says so instead of pretending to write.
//!
//! ## Upstream touch points
//! None.

use deckcraft_engine::cmd::{CommandSpec, base64_encode, has_doc};
use deckcraft_engine::model::{Presentation, Shape, ShapeId, ShapeKind, find_shape};
use deckcraft_engine::{Result, Session};
use edu_core::element;
use serde_json::{Value, json};

use crate::bad;

pub(crate) const EXPORT: &str = "edu.exportElement";

pub(crate) fn spec() -> CommandSpec {
    CommandSpec {
        id: EXPORT,
        label: "Export Edu Element",
        menu: &[],
        shortcut: None,
        params: "{id: shape id, format?: source|svg|png (default source), path?: file to write (desktop)} → {id, format, ext, name, text (source) | base64 (svg, png)} without path, {id, format, path, bytes} with it",
        enabled: has_doc,
        run: export,
        journal: false,
        undoable: false,
    }
}

/// What an element gives out.
enum Content {
    Text(String),
    Bytes(Vec<u8>),
}

fn export(s: &mut Session, p: &Value) -> Result<Value> {
    let id = p.get("id").and_then(Value::as_u64).and_then(|n| u32::try_from(n).ok()).ok_or_else(|| bad(EXPORT, "`id` must be a shape id"))?;
    let format = p.get("format").and_then(Value::as_str).unwrap_or("source");
    let doc = &s.doc()?.doc;
    let shape = find(doc, ShapeId(id)).ok_or_else(|| bad(EXPORT, format!("no shape {id}")))?;
    let envelope = element::read(shape).ok().flatten().ok_or_else(|| bad(EXPORT, format!("shape {id} is not an Edu element")))?;
    let (content, ext) = match format {
        "source" => {
            source(&envelope.kind, &envelope.data).ok_or_else(|| bad(EXPORT, format!("a {} element has no source to export", envelope.kind)))?
        }
        "svg" | "png" => (
            Content::Bytes(picture(doc, shape, format == "svg").ok_or_else(|| bad(EXPORT, format!("shape {id} has no {format} picture")))?),
            format.to_string(),
        ),
        other => return Err(bad(EXPORT, format!("unknown format `{other}` (source, svg or png)"))),
    };
    let name = file_name(shape, &ext);
    match p.get("path").and_then(Value::as_str) {
        None => Ok(match content {
            Content::Text(text) => json!({"id": id, "format": format, "ext": ext, "name": name, "text": text}),
            Content::Bytes(bytes) => json!({"id": id, "format": format, "ext": ext, "name": name, "base64": base64_encode(&bytes)}),
        }),
        Some(path) => write(path, &content).map(|bytes| json!({"id": id, "format": format, "path": path, "bytes": bytes})),
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn write(path: &str, content: &Content) -> Result<usize> {
    let bytes = match content {
        Content::Text(t) => t.as_bytes(),
        Content::Bytes(b) => b.as_slice(),
    };
    std::fs::write(path, bytes).map_err(|e| bad(EXPORT, format!("can't write {path}: {e}")))?;
    Ok(bytes.len())
}

#[cfg(target_arch = "wasm32")]
fn write(_: &str, _: &Content) -> Result<usize> {
    Err(bad(EXPORT, "the web build can't write files: leave out `path` to get the content"))
}

fn find(doc: &Presentation, id: ShapeId) -> Option<&Shape> {
    doc.slides.iter().find_map(|slide| find_shape(&slide.shapes, id))
}

/// The source of an element of `kind`, and its file extension.
fn source(kind: &str, data: &Value) -> Option<(Content, String)> {
    let text = |key: &str| data.get(key).and_then(Value::as_str).map(str::to_string);
    let language = data.get("language").and_then(Value::as_str).unwrap_or_default().to_ascii_lowercase();
    let (text, ext) = match kind {
        edu_code::kind::KIND => (text("text")?, code_ext(&language)),
        edu_markdown::kind::KIND | edu_markdown::kind::DOCS_KIND => (text("text")?, "md".to_string()),
        edu_diagram::kind::KIND => {
            let ext = match language.as_str() {
                "graphviz" | "dot" => "dot",
                "plantuml" => "puml",
                "mermaid" => "mmd",
                _ => "txt",
            };
            (text("source")?, ext.to_string())
        }
        _ => return None,
    };
    Some((Content::Text(text), ext))
}

/// A file extension for a code block's language (a grammar name or already an extension).
fn code_ext(language: &str) -> String {
    let ext = match language {
        "" | "text" | "plain" => "txt",
        "python" => "py",
        "rust" => "rs",
        "javascript" => "js",
        "typescript" => "ts",
        "c++" | "cpp" => "cpp",
        "c#" | "csharp" => "cs",
        "bash" | "shell" | "sh" => "sh",
        "matlab" | "octave" => "m",
        "julia" => "jl",
        "markdown" => "md",
        other if other.len() <= 5 && other.chars().all(|c| c.is_ascii_alphanumeric()) => other,
        _ => "txt",
    };
    ext.to_string()
}

/// The vector or raster picture the element shows.
fn picture(doc: &Presentation, shape: &Shape, svg: bool) -> Option<Vec<u8>> {
    let ShapeKind::Picture { fill } = &shape.kind else { return None };
    let media = if svg { fill.svg? } else { fill.media };
    doc.media(media).map(|m| m.data.as_ref().clone())
}

/// A file name from the element's name (`code#1` → `code-1.py`).
fn file_name(shape: &Shape, ext: &str) -> String {
    let stem: String = shape.name.chars().map(|c| if c.is_alphanumeric() || matches!(c, '-' | '_') { c } else { '-' }).collect();
    let stem = stem.trim_matches('-');
    format!("{}.{ext}", if stem.is_empty() { "element" } else { stem })
}
