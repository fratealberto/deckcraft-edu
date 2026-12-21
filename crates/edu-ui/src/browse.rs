//! # browse — a **Browse…** button beside a path field (UX3, UX11)
//!
//! ## What it does
//! A folder icon button (named "Browse…" plus the field's label, for screen readers) asks the
//! system's file or folder picker for a path and writes the answer into the field's
//! text. A file next to the deck can be written relative to the deck's folder, as code blocks
//! and launch buttons store it. Not shown in the web build, where a picked file has no path.
//!
//! ## Libraries used and why
//! `craft::host` files service, the one upstream's Open and Insert Picture use: native panel on
//! the desktop, a portal or `zenity` on Linux, and it remembers the last folder per purpose.
//!
//! ## Rust concepts used here
//! - A closure given to `ui.data_mut` runs while egui's context is locked: call nothing there
//!   that may draw or wait (the picker), only store.
//! - The picker answers in a later frame: the request's ticket (`PickId`) is kept in egui's
//!   per-widget memory (`data_mut … insert_temp`) and asked again each frame until it answers.
//!
//! ## Upstream touch points
//! None (craft only).

use std::path::{Path, PathBuf};

use craft::host::Host;
use craft::host::{PickId, PickRequest};
use craft::ui::buttons::IconButton;
use craft::ui::contract::{Props as _, Show as _, clicked};
use deckcraft_ui_egui::icons::Icon;
use deckcraft_ui_egui::{SlideApp, tl};
use egui::Ui;

/// The active presentation's folder (`None` until it is saved).
pub(crate) fn deck_dir(app: &SlideApp) -> Option<PathBuf> {
    app.session.active().and_then(|d| edu_code::file::deck_dir(d.path.as_deref()))
}

/// What the picker chooses.
#[derive(Clone, Copy)]
pub(crate) enum Pick {
    File,
    Folder,
}

/// A **Browse…** button for the field `label` (also the purpose its last folder is kept for); when the picker answers, `value` becomes the chosen
/// path, relative to `base` when it lies inside it.
pub(crate) fn button(ui: &mut Ui, label: &str, pick: Pick, base: Option<&Path>, value: &mut String) {
    if cfg!(target_arch = "wasm32") {
        return;
    }
    let Some(host) = Host::try_of(ui) else { return };
    let id = egui::Id::unique(("edu.browse", label));
    if let Some(ticket) = ui.data(|m| m.get_temp::<u64>(id))
        && let Some(answer) = host.files().take_answer(PickId(ticket))
    {
        ui.data_mut(|m| m.remove::<u64>(id));
        if let Some(path) = answer.first_path() {
            let shown = base.and_then(|b| path.strip_prefix(b).ok()).unwrap_or(&path);
            *value = shown.to_string_lossy().replace('\\', "/");
        }
    }
    let tip = match pick {
        Pick::File => tl!("Choose a file"),
        Pick::Folder => tl!("Choose a folder"),
    };
    let name = format!("{} {label}", tl!("Browse…"));
    if clicked(&IconButton::new(Icon::OpenFolder.id()).label(name).tooltip(tip).show(ui)) {
        let purpose = format!("edu.{label}");
        let mut request = match pick {
            Pick::File => PickRequest::open(purpose),
            Pick::Folder => PickRequest::folder(purpose),
        };
        if let Some(dir) = base {
            request = request.default_directory(dir);
        }
        // Ask first, store after: the picker may run a modal loop that repaints, and egui's memory
        // must not be locked meanwhile (`data_mut` holds the context's lock: a deadlock).
        let ticket = host.files().pick(request).0;
        ui.data_mut(|m| m.insert_temp(id, ticket));
    }
}
