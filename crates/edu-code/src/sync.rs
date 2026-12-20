//! # sync — `edu.sourceStatus`, `edu.refreshSource` and `edu.writeSource` (F2, F3)
//!
//! ## What it does
//! For every file-backed code block of the deck, `edu.sourceStatus` says where its code stands:
//! the file is unchanged since the snapshot (`ok`), has changed (`changed`, drift), was found under
//! another path (`relinked`), is gone (`missing`, the block shows its snapshot) or no longer has the
//! selection (`broken`); and whether the block's code was edited on the slide (`edited`).
//! `edu.refreshSource` reads the files again and redraws the blocks whose code changed, in one undo
//! step. A block edited on the slide is skipped unless `force` is set, so local edits are never
//! lost silently.
//!
//! `edu.writeSource` is the way back (F3): it puts a block's code in place of its part of the file
//! (`source::replace`). Without `confirm` it only returns the diff; with it, it writes the file
//! (through `deckcraft_engine::io::write_file`: automation write root, atomic rename) and stores the
//! new hash in the block. It refuses when the file changed since the block read it, moved, is
//! missing, is read-only, or the part can't be written back whole. Undo restores the block, not
//! the file.
//!
//! ## Libraries used and why
//! `deckcraft-engine` (commands, `Session::edit`), `edu-core` (`element`, `repair::redraw`).
//!
//! ## Rust concepts used here
//! - `std::mem::take` on a slide's shapes, as in `edu_core::repair`, to change a shape and the
//!   presentation's media in the same edit.
//!
//! ## Upstream touch points
//! None beyond the command registry (seam S4).

use std::sync::Arc;

use deckcraft_engine::model::{Presentation, Shape, ShapeId};
use deckcraft_engine::{EngineError, Session};
use edu_core::element::{self, Envelope};
use serde_json::{Value, json};

use crate::file::{self, Unresolved};
use crate::kind::{self, CodeData};
use crate::{diff, source};

pub(crate) const STATUS: &str = "edu.sourceStatus";
pub(crate) const REFRESH: &str = "edu.refreshSource";
pub(crate) const WRITE: &str = "edu.writeSource";

fn bad(cmd: &str, msg: impl std::fmt::Display) -> EngineError {
    EngineError::BadParams { cmd: cmd.into(), msg: msg.to_string() }
}

/// A file-backed code block of the deck.
struct Block {
    slide: usize,
    id: ShapeId,
    data: CodeData,
}

fn blocks(doc: &Presentation) -> Vec<Block> {
    fn walk(slide: usize, shapes: &[Shape], out: &mut Vec<Block>) {
        for shape in shapes {
            if let Ok(Some(envelope)) = element::read(shape)
                && envelope.kind == kind::KIND
                && let Ok(data) = serde_json::from_value::<CodeData>(envelope.data)
                && data.source.is_some()
            {
                out.push(Block { slide, id: shape.id, data });
            }
            walk(slide, shape.children(), out);
        }
    }
    let mut out = Vec::new();
    for (i, slide) in doc.slides.iter().enumerate() {
        walk(i, &slide.shapes, &mut out);
    }
    out
}

/// The block's file state and whether its code was edited on the slide.
fn state(deck: Option<&str>, block: &Block) -> (Result<file::Resolved, Unresolved>, bool) {
    let source = block.data.source.as_ref();
    let stored = source.and_then(|s| s.hash.clone());
    let edited = stored.as_ref().is_some_and(|h| *h != file::hash(&block.data.text));
    let found = match source {
        Some(source) => file::resolve(deck, source),
        None => Err(Unresolved::Missing(String::new())),
    };
    (found, edited)
}

pub(crate) fn status(s: &mut Session, _: &Value) -> deckcraft_engine::Result<Value> {
    let d = s.doc()?;
    let deck = d.path.clone();
    let list: Vec<Value> = blocks(&d.doc)
        .iter()
        .map(|b| {
            let source = b.data.source.as_ref();
            let (found, edited) = state(deck.as_deref(), b);
            let stored = source.and_then(|s| s.hash.as_deref());
            let (file, detail) = match &found {
                Ok(r) if r.relinked => ("relinked", r.path.clone()),
                Ok(r) if Some(r.hash.as_str()) != stored => ("changed", String::new()),
                Ok(_) => ("ok", String::new()),
                Err(Unresolved::Missing(why)) => ("missing", why.clone()),
                Err(Unresolved::Selection(why)) => ("broken", why.clone()),
            };
            json!({
                "slide": b.slide, "id": b.id.0,
                "path": source.map(|s| s.path.clone()), "select": source.map(|s| s.select.describe()),
                "file": file, "detail": detail, "edited": edited,
            })
        })
        .collect();
    Ok(json!({"blocks": list}))
}

pub(crate) fn refresh(s: &mut Session, p: &Value) -> deckcraft_engine::Result<Value> {
    let ids: Option<Vec<u32>> = match p.get("ids").filter(|v| !v.is_null()) {
        None => None,
        Some(v) => Some(
            v.as_array()
                .and_then(|a| a.iter().map(|x| x.as_u64().and_then(|n| u32::try_from(n).ok())).collect::<Option<Vec<_>>>())
                .ok_or_else(|| bad(REFRESH, "`ids` must be a list of shape ids"))?,
        ),
    };
    let force = p.get("force").and_then(Value::as_bool).unwrap_or(false);
    let d = s.doc()?;
    let deck = d.path.clone();
    let (mut todo, mut unchanged, mut skipped) = (Vec::new(), Vec::new(), Vec::new());
    for mut b in blocks(&d.doc).into_iter().filter(|b| ids.as_ref().is_none_or(|ids| ids.contains(&b.id.0))) {
        let (found, edited) = state(deck.as_deref(), &b);
        match found {
            Err(e) => skipped.push(json!({"id": b.id.0, "reason": e.to_string()})),
            Ok(r) => {
                let source = b.data.source.as_ref();
                if source.is_some_and(|s| s.hash.as_deref() == Some(r.hash.as_str()) && s.path == r.path) && !edited {
                    unchanged.push(b.id.0);
                } else if edited && !force {
                    skipped.push(json!({"id": b.id.0, "reason": "the code was edited on the slide; write it back or refresh with force"}));
                } else {
                    if let Some(source) = b.data.source.as_mut() {
                        (source.path, source.hash) = (r.path, Some(r.hash));
                    }
                    b.data.text = r.text;
                    todo.push(b);
                }
            }
        }
    }
    let refreshed: Vec<u32> = todo.iter().map(|b| b.id.0).collect();
    if !todo.is_empty() {
        s.edit(|doc, _| {
            for b in &todo {
                redraw(doc, b).map_err(|e| bad(REFRESH, e))?;
            }
            Ok(())
        })?;
    }
    Ok(json!({"refreshed": refreshed, "unchanged": unchanged, "skipped": skipped}))
}

pub(crate) fn write(s: &mut Session, p: &Value) -> deckcraft_engine::Result<Value> {
    let id = p.get("id").and_then(Value::as_u64).and_then(|n| u32::try_from(n).ok()).ok_or_else(|| bad(WRITE, "`id` must be a shape id"))?;
    let confirm = p.get("confirm").and_then(Value::as_bool).unwrap_or(false);
    let d = s.doc()?;
    let deck = d.path.clone();
    let mut b =
        blocks(&d.doc).into_iter().find(|b| b.id.0 == id).ok_or_else(|| bad(WRITE, format!("shape {id} is not a code block shown from a file")))?;
    let Some(src) = b.data.source.clone() else { return Err(bad(WRITE, "the block has no file")) };
    let found = file::resolve(deck.as_deref(), &src).map_err(|e| bad(WRITE, e))?;
    if found.relinked {
        return Err(bad(WRITE, format!("the file moved to {}; refresh the block first", found.path)));
    }
    if src.hash.as_deref() != Some(found.hash.as_str()) {
        return Err(bad(WRITE, "the file changed since the block read it; refresh the block (force drops the slide's edits) or edit the file"));
    }
    let path = file::full(file::deck_dir(deck.as_deref()).as_deref(), &src.path).display().to_string();
    let bytes = deckcraft_engine::io::read_file(&path).map_err(|e| bad(WRITE, e))?;
    let old = String::from_utf8(bytes).map_err(|_| bad(WRITE, format!("{path} is not a UTF-8 text file")))?;
    let new = source::replace(&old, &src.select, &b.data.text).map_err(|e| bad(WRITE, e))?;
    let changes = diff::unified(&old, &new, 3);
    let written = confirm && new != old;
    if written {
        read_only(&path)?;
        deckcraft_engine::io::write_file(&path, new.as_bytes()).map_err(|e| bad(WRITE, e))?;
        // The block now shows what the file holds, so it is no longer "edited".
        let shown = source::extract(&new, &src.select).map_err(|e| bad(WRITE, e))?;
        if let Some(source) = b.data.source.as_mut() {
            source.hash = Some(file::hash(&shown));
        }
        b.data.text = shown;
        s.edit(|doc, _| redraw(doc, &b).map_err(|e| bad(WRITE, e)))?;
    }
    Ok(json!({"path": src.path, "changed": new != old, "diff": changes, "written": written}))
}

#[cfg(not(target_arch = "wasm32"))]
fn read_only(path: &str) -> deckcraft_engine::Result<()> {
    match std::fs::metadata(path) {
        Ok(m) if m.permissions().readonly() => Err(bad(WRITE, format!("{path} is read-only"))),
        _ => Ok(()),
    }
}

#[cfg(target_arch = "wasm32")]
fn read_only(_: &str) -> deckcraft_engine::Result<()> {
    Ok(())
}

/// Store `b.data` on its shape and redraw it at the shape's size.
fn redraw(doc: &mut Presentation, b: &Block) -> Result<(), edu_core::Error> {
    let Some(slide) = doc.slides.get_mut(b.slide) else { return Ok(()) };
    let mut shapes = std::mem::take(&mut Arc::make_mut(slide).shapes);
    let result = match find_mut(&mut shapes, b.id) {
        Some(shape) => {
            let envelope = Envelope { kind: kind::KIND.into(), version: kind::VERSION, data: serde_json::to_value(&b.data)? };
            element::write(shape, &envelope).and_then(|()| edu_core::repair::redraw(doc, shape))
        }
        None => Ok(()),
    };
    if let Some(slide) = doc.slides.get_mut(b.slide) {
        Arc::make_mut(slide).shapes = shapes;
    }
    result
}

fn find_mut(shapes: &mut [Shape], id: ShapeId) -> Option<&mut Shape> {
    for shape in shapes {
        if shape.id == id {
            return Some(shape);
        }
        if let Some(found) = shape.children_mut().and_then(|c| find_mut(c, id)) {
            return Some(found);
        }
    }
    None
}
