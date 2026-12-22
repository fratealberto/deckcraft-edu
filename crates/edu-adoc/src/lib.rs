//! # edu-adoc — AsciiDoc lessons imported as decks (F11c, D-083)
//!
//! ## What it does
//! Reads an Asciidoctor/reveal.js lesson ([`parse`]) and builds a deck from it with the usual
//! commands (`file.new`, `slide.new`, `edu.insertMarkdown`, `edu.insertCode`, …), so the import
//! does nothing a user or an agent couldn't do by hand. `edu.importAsciidoc` imports one file,
//! `edu.importAsciidocFolder` a folder tree of lessons into a mirrored tree of decks.
//! Nothing in the lesson is run while importing (C5): documentation macros become placeholders.
//!
//! ## Libraries used and why
//! None besides the engine: the reader is our own, for the subset lessons use (D-083).
//!
//! ## Rust concepts used here
//! See `parse` (enums with data) and `inline` (walking chars by index).
//!
//! ## Upstream touch points
//! Commands registered through `deckcraft_engine::register_specs` (seam S4); upstream commands
//! called by id.

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
#![forbid(unsafe_code)]

pub mod build;
mod command;
pub mod inline;
pub mod parse;

/// Make the import commands known.
pub fn register() -> Result<(), &'static str> {
    deckcraft_engine::register_specs(command::specs)
}
