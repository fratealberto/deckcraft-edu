//! # edu-library — a course folder as a tree of presentations (L1, L2, D-091)
//!
//! ## What it does
//! - [`scan`] lists the presentations (`.deckcraft`) under a course folder, in the course's
//!   order: folder by folder, names compared as people number lessons (`2.9` before `2.10`).
//! - The commands (`command`) open a library (the folder is remembered for the next session),
//!   give one presentation's contents (its chapters and slide titles, read without opening it),
//!   search lesson names and slide titles, and go to a slide of any presentation, opening it.
//! - `course` builds a library from course sources described by a `course.toml` (D-094).
//!
//! Nothing is run: presentations are only read.
//!
//! ## Libraries used and why
//! `deckcraft-engine` (`read_presentation_file`, the commands), `edu-export` (`lesson`: a deck read
//! as chapters of slides, the same model the exports use), `edu-tools` (the Edu settings folder).
//!
//! ## Rust concepts used here
//! - `std::cmp::Ordering` and `Iterator::cmp`: a sort key compared piece by piece.
//!
//! ## Upstream touch points
//! `file.open`, `slide.go` (by command id); `xtask/src/layers.rs` (seam S6).
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
#![forbid(unsafe_code)]

mod command;
mod course;
mod open_limit;
pub mod scan;
pub mod templates;

pub use command::{contents_of, decks, library_root, register, search_for};
