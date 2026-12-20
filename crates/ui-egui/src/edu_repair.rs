// EDU-SEAM(S5a): the whole file is a DeckCraft Edu seam (edu/docs/SEAMS.md).
//! Offers to repair DeckCraft Edu elements whose pictures are out of date, once per opened
//! presentation (D-034).
//!
//! Another app may have saved the file without the elements' SVG versions, or resized or cropped
//! them. The element's content is intact in its tags, so the pictures can be redrawn, but only
//! when the user agrees: a notice offers "Repair", which runs `edu.refresh` (one undo step).
//! The Edu commands are looked up by id, so this file needs no Edu crate; in a build without them
//! `edu.check` fails and nothing is shown.

use craft::theme::variant::Tone;
use craft::ui::notices::{NoticeEnd, PostedNotice};
use craft::ui::runtime::toast::ToastId;
use serde_json::json;

use crate::SlideApp;
use crate::i18n::tn;

/// What the repair offer remembers between frames.
#[derive(Default)]
pub(crate) struct RepairOffer {
    /// Documents (by uid) already checked.
    checked: std::collections::HashSet<u64>,
    /// A document with this many repairable elements whose notice isn't posted yet.
    waiting: Option<(u64, u64)>,
    /// The posted notice and its document.
    posted: Option<(u64, ToastId)>,
}

/// Check a newly active presentation and post the offer when something can be repaired.
pub(crate) fn offer(app: &mut SlideApp, ctx: &egui::Context) {
    let Some(uid) = app.session.active().map(|d| d.uid) else { return };
    if app.edu_repair.checked.insert(uid) {
        let repairable = app.session.execute("edu.check", &json!({})).ok().and_then(|r| r["repairable"].as_u64()).unwrap_or(0);
        if repairable > 0 {
            app.edu_repair.waiting = Some((uid, repairable));
        }
    }
    let Some((uid, n)) = app.edu_repair.waiting else { return };
    let notice = PostedNotice::new(tl!("Some DeckCraft Edu elements need repair"))
        .message(tn(
            n,
            "The picture of {n} element is out of date. Its content is safe, and Repair draws the picture again.",
            "The pictures of {n} elements are out of date. Their content is safe, and Repair draws the pictures again.",
        ))
        .action(tl!("Repair"))
        .tone(Tone::Warn)
        .sticky();
    // `post` returns `None` in a measuring pass: try again next frame.
    if let Some(id) = app.notices.post(ctx, &notice, &[]) {
        app.edu_repair.waiting = None;
        app.edu_repair.posted = Some((uid, id));
    }
}

/// Run the repair when the user chose it on the notice.
pub(crate) fn answer(app: &mut SlideApp, ends: &[NoticeEnd]) {
    let Some((uid, id)) = app.edu_repair.posted else { return };
    for end in ends {
        match end {
            NoticeEnd::Action(e) if *e == id => {
                app.edu_repair.posted = None;
                if app.session.active().map(|d| d.uid) != Some(uid) {
                    app.notify(tl!("Nothing was repaired: another presentation is active. Open the file again to be offered the repair."));
                    return;
                }
                match app.run("edu.refresh", json!({})) {
                    Ok(r) => {
                        let n = r["repaired"].as_array().map_or(0, Vec::len) as u64;
                        app.notify(tn(n, "Repaired {n} element.", "Repaired {n} elements."));
                    }
                    Err(e) => app.notify(e),
                }
            }
            NoticeEnd::Closed(e) | NoticeEnd::Expired(e) | NoticeEnd::Dropped(e) if *e == id => app.edu_repair.posted = None,
            _ => {}
        }
    }
}
