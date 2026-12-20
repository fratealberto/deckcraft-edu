//! # fit — redraw a code block after a resize (D-033)
//!
//! ## What it does
//! A code block is a window on its code: after a resize its picture must be redrawn at the new
//! size, or it would be stretched. After each **new** undo step (a fresh edit: no gesture running
//! and nothing to redo, so not an Undo or Redo), [`after_edit`] finds the selected code blocks
//! whose size no longer matches their payload (`edu_core::repair`), runs `edu.updateCode` on each
//! and folds that step into the edit's own, so one Undo puts back the old size and the old picture
//! together. This covers handle drags, Size and Position and `shape.resize` alike.
//! Undo and Redo never trigger it: every state they reach was already consistent, and a block left
//! stretched on purpose (repair declined) is not redrawn behind the user's back.
//!
//! ## Libraries used and why
//! `deckcraft-engine` (`Session`, its undo history), `edu-core` (`repair::scan`).
//!
//! ## Rust concepts used here
//! - A `static Mutex<Seen>` keeps the last undo step seen between frames, because the hook is a
//!   plain `fn`. The step is identified by its document's address (`Arc::as_ptr`).
//!
//! ## Upstream touch points
//! - `DocState::interaction` (set while a pointer gesture runs) and `DocState::history` (public
//!   fields): the redraw's undo entry is removed so the edit's entry covers both changes.

use std::sync::{Arc, Mutex};

use deckcraft_engine::Session;
use deckcraft_engine::model::ShapeId;
use deckcraft_ui_egui::SlideApp;
use edu_core::repair::{self, Problem};
use serde_json::json;

/// The document and newest undo step seen last frame.
pub type Seen = Option<(u64, Option<usize>)>;

static SEEN: Mutex<Seen> = Mutex::new(None);

pub(crate) fn frame(app: &mut SlideApp) {
    let mut seen = SEEN.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Err(e) = after_edit(&mut app.session, &mut seen) {
        app.set_status(e);
    }
}

fn newest(s: &Session) -> Seen {
    s.active().map(|d| (d.uid, d.history.undo.last().map(|e| Arc::as_ptr(&e.doc) as usize)))
}

/// When a new undo step appeared since `seen`, redraw the selected code blocks it resized, inside
/// that step. Returns the redrawn shape ids.
pub fn after_edit(s: &mut Session, seen: &mut Seen) -> Result<Vec<ShapeId>, String> {
    let now = newest(s);
    let before = std::mem::replace(seen, now);
    let fresh = matches!((before, now), (Some((a, x)), Some((b, y))) if a == b && x != y && y.is_some());
    let Some(d) = s.active() else { return Ok(Vec::new()) };
    if !fresh || d.interaction.is_some() || !d.history.redo.is_empty() {
        return Ok(Vec::new());
    }
    let resized: Vec<ShapeId> = repair::scan(&d.doc)
        .into_iter()
        .filter(|f| f.kind == edu_code::kind::KIND && d.selection.shapes.contains(&f.id) && f.problems.contains(&Problem::Resized))
        .map(|f| f.id)
        .collect();
    for id in &resized {
        let steps = s.active().map_or(0, |d| d.history.undo.len());
        s.execute("edu.updateCode", &json!({"id": id.0})).map_err(|e| e.to_string())?;
        if let Some(d) = s.active_mut()
            && d.history.undo.len() == steps + 1
            && let Some(redraw) = d.history.undo.pop()
        {
            d.history.costs.remove(&(Arc::as_ptr(&redraw.doc) as usize));
        }
    }
    *seen = newest(s);
    Ok(resized)
}
