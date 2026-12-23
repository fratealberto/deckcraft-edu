//! # edu-export — lessons out of a presentation (F10, F11, P6.1)
//!
//! ## What it does
//! - [`lesson`] reads a presentation as a **lesson**: chapters from its sections, each slide's
//!   title and speaker notes, and the Edu elements on it with the files they use. HTML and PDF
//!   chapter exports (P6.2, P6.3) start from this model; `edu.lessonModel` gives it to automation.
//! - [`folder`] packs a **lesson folder** (FORMATS.md §5): a copy of the deck and of the files its
//!   elements use, at the same relative paths, so no path is rewritten (`edu.exportLessonFolder`).
//! - [`html`] writes the lesson as one web page with the slides' pictures, the notes and the
//!   elements' text (`edu.exportLessonHtml`, P6.2).
//! - [`book`] lays the lesson out as a book of chapters on paper and writes it as PDF
//!   (`edu.exportLessonPdf`, P6.3, D-082).
//!
//! ## Libraries used and why
//! `deckcraft-engine` for the model and commands, `edu-core` to read element payloads,
//! `edu-code` / `edu-console` for the payload types that name files, `edu-markdown` (and through it
//! `edu-math`) to read notes and draw formulas, `serde` for the JSON answer.
//!
//! ## Rust concepts used here
//! - `#[derive(Serialize)]` on the model: the command's answer is the model itself, so the JSON
//!   and the Rust types cannot drift apart.
//!
//! ## Upstream touch points
//! `deckcraft_model::Presentation::sections`, `Slide::title`, `Slide::notes_text`,
//! `deckcraft_engine::cmd::file::save_bytes` (the deck's bytes). No seam.

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
#![forbid(unsafe_code)]

pub mod book;
mod command;
#[cfg(not(target_arch = "wasm32"))]
pub mod docx;
#[cfg(not(target_arch = "wasm32"))]
pub use command::write_book;
pub use command::{Format, paper};
pub mod folder;
pub mod html;
pub mod lesson;
pub mod model;
pub mod notes;

/// Make the export commands known.
pub fn register() -> Result<(), &'static str> {
    deckcraft_engine::register_specs(command::specs)
}
