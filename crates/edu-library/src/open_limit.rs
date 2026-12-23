//! # open_limit — keep at most so many presentations open (author 2026-12-23c, D-106)
//!
//! `edu.closeOldest {keep}` closes the presentations opened first until `keep` are left (a FIFO
//! queue: the session keeps its documents in the order they were opened). The active
//! presentation and any with unsaved changes are never closed; the answer says how many of
//! those kept the count above `keep`. The Edu settings call it when a presentation opens
//! beyond the chosen maximum.

use deckcraft_engine::cmd::{CommandSpec, always};
use deckcraft_engine::{EngineError, Session};
use serde_json::{Value, json};

pub(crate) const CLOSE_OLDEST: &str = "edu.closeOldest";

pub(crate) fn spec() -> CommandSpec {
    CommandSpec {
        id: CLOSE_OLDEST,
        label: "Close Oldest Presentations",
        menu: &[],
        shortcut: None,
        params: "{keep: n ≥ 1} → {closed: [title], unsaved: n, open: n} (closes the presentations opened first until `keep` are open; never the active one nor one with unsaved changes, counted in `unsaved`)",
        enabled: always,
        run: close_oldest,
        journal: false,
        undoable: false,
    }
}

fn close_oldest(s: &mut Session, p: &Value) -> deckcraft_engine::Result<Value> {
    let keep = p
        .get("keep")
        .and_then(Value::as_u64)
        .and_then(|n| usize::try_from(n).ok())
        .filter(|n| *n >= 1)
        .ok_or_else(|| EngineError::BadParams { cmd: CLOSE_OLDEST.into(), msg: "`keep` must be a number from 1".into() })?;
    let active = s.active().map(|d| d.uid);
    let mut closed = Vec::new();
    let mut unsaved = 0;
    let mut i = 0;
    while s.documents().len() > keep && i < s.documents().len() {
        let Some(d) = s.documents().get(i) else { break };
        if Some(d.uid) == active || d.is_dirty() {
            unsaved += usize::from(d.is_dirty());
            i += 1;
            continue;
        }
        closed.push(d.title());
        s.close_document(i);
        // Closing moves the active index; put the active presentation back in front.
        if let Some(at) = active.and_then(|uid| s.documents().iter().position(|d| d.uid == uid)) {
            s.set_active(at);
        }
    }
    Ok(json!({"closed": closed, "unsaved": unsaved, "open": s.documents().len()}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_oldest_saved_presentations_close_first_and_the_active_and_unsaved_ones_stay() {
        let mut s = Session::new();
        for _ in 0..4 {
            s.execute("file.new", &json!({})).unwrap();
        }
        let uids: Vec<u64> = s.documents().iter().map(|d| d.uid).collect();
        // The second one has unsaved changes.
        s.set_active(1);
        s.execute("slide.new", &json!({})).unwrap();
        s.set_active(3);
        let r = close_oldest(&mut s, &json!({"keep": 2})).unwrap();
        let left: Vec<u64> = s.documents().iter().map(|d| d.uid).collect();
        assert_eq!(left, vec![uids[1], uids[3]], "{r}");
        assert_eq!(s.active().map(|d| d.uid), Some(uids[3]));
        assert!(close_oldest(&mut s, &json!({"keep": 1})).unwrap()["unsaved"] == 1, "an unsaved one is never closed");
        assert!(close_oldest(&mut s, &json!({"keep": 0})).is_err());
    }
}
