//! # trust_bar — the message bar of a presentation whose tools are not enabled (F4c, D-070)
//!
//! ## What it does
//! Like Office's bar for a document with macros: while the open presentation carries tools the
//! user lacks and has not enabled, a bar across the top of the slide lists their commands and
//! offers **Enable** (for this presentation, remembered; nothing is written to `tools.toml`) and
//! **Review** (the Tools tab). Closing the bar hides it for this presentation until the app
//! restarts; Run still asks before using the tools (C5).
//!
//! ## Libraries used and why
//! `craft::ui::notices::Notice` in its `Bar` layout: the framework's status bar above a document,
//! with the theme's warning tone and an accessible role, so nothing here picks a colour.
//!
//! ## Upstream touch points
//! The extension's `canvas` hook (S5) draws it; `edu.trustDeckTools` enables the tools.

use std::sync::{Mutex, PoisonError};

use craft::i18n::Word;
use craft::theme::variant::Tone;
use craft::ui::canvas::CanvasSpace;
use craft::ui::contract::{Politeness, Show as _};
use craft::ui::notices::{Notice, NoticeAction, NoticeLayout};
use deckcraft_ui_egui::{SlideApp, tl};
use egui::Ui;
use serde_json::json;

/// Presentations (uids) whose bar the user closed.
static CLOSED: Mutex<Vec<u64>> = Mutex::new(Vec::new());
/// The last answer (uid, time, entries): `pending` reads `tools.toml`, so not every frame.
static LAST: Mutex<Option<(u64, f64, Vec<(String, String)>)>> = Mutex::new(None);
/// Seconds an answer is reused.
const FRESH: f64 = 1.0;

/// The presentation's tools still to enable, read again at most every [`FRESH`] seconds.
fn pending(uid: u64, doc: &deckcraft_engine::model::Presentation, now: f64) -> Vec<(String, String)> {
    let mut last = LAST.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((u, t, entries)) = last.as_ref()
        && *u == uid
        && now - t < FRESH
    {
        return entries.clone();
    }
    let entries = edu_console::deck_tools::pending(uid, doc);
    *last = Some((uid, now, entries.clone()));
    entries
}

/// The extension's `canvas` hook: the bar over the top of the slide area.
pub(crate) fn canvas(app: &mut SlideApp, ui: &mut Ui, _: &CanvasSpace) {
    let Some(d) = app.session.active() else { return };
    let uid = d.uid;
    if CLOSED.lock().unwrap_or_else(PoisonError::into_inner).contains(&uid) {
        return;
    }
    let pending = pending(uid, &d.doc, ui.input(|i| i.time));
    if pending.is_empty() {
        return;
    }
    let lines: Vec<String> = pending.iter().map(|(name, command)| format!("{name}: {command}")).collect();
    let mut notice = Notice::new(
        Tone::Warn,
        Word::plain(tl!("This presentation carries tools that start programs on this computer. Enable them only if you trust its source.")),
    )
    .layout(NoticeLayout::Bar)
    .title(Word::plain(tl!("Presentation tools are disabled")))
    .lines(lines)
    .action(NoticeAction::new(Word::plain(tl!("Enable Tools"))))
    .action(NoticeAction::new(Word::plain(tl!("Review"))))
    .dismiss()
    .announce(Politeness::Polite);
    let room = ui.clip_rect();
    let size = notice.measure_in(ui, craft::behavior::Proposal::Width(room.width()));
    let out = notice.show_at(ui, egui::Rect::from_min_size(room.min, egui::vec2(room.width(), size.y)));
    if out.dismissed {
        CLOSED.lock().unwrap_or_else(PoisonError::into_inner).push(uid);
    }
    match out.action {
        Some(0) => {
            match app.run("edu.trustDeckTools", json!({"confirm": true})).inspect(|_| *LAST.lock().unwrap_or_else(PoisonError::into_inner) = None) {
                Ok(r) => match r["warning"].as_str() {
                    Some(w) => app.set_status(format!("{} {w}", tl!("The tools are enabled for now, but could not be remembered:"))),
                    None => app.set_status(tl!("The presentation's tools are enabled for this presentation.")),
                },
                Err(e) => app.set_status(e),
            }
        }
        Some(_) => {
            if let Err(e) = app.run("view.pane", json!({"pane": crate::tools_pane::ID})) {
                app.set_status(e);
            }
        }
        None => {}
    }
}
