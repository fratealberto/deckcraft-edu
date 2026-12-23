//! # edu-adoc — AsciiDoc lessons imported as decks (F11c, D-083)
//!
//! ## What it does
//! Reads an Asciidoctor/reveal.js lesson ([`parse`]) and builds a deck from it with the usual
//! commands (`file.new`, `slide.new`, `edu.insertMarkdown`, `edu.insertCode`, …), so the import
//! does nothing a user or an agent couldn't do by hand. `edu.importAsciidoc` imports one file,
//! `edu.importAsciidocFolder` a folder tree of lessons into a mirrored tree of decks.
//! Nothing in the lesson is run while importing (C5): documentation macros become placeholders.
//!
//! The deck follows the lesson's look (D-085): [`pre`] resolves includes and conditionals,
//! [`css`] reads the style sheets (the reveal.js theme and the lesson's `<style>` blocks),
//! [`flow`] lays each slide out as the browser would, and [`build`] makes it with commands.
//!
//! ## Libraries used and why
//! The reader is our own, for the subset lessons use (D-083). `svgtypes` reads CSS colours,
//! `image` picture sizes; `edu-markdown` and `edu-code` measure text and code as they draw it.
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
pub mod chapter;
mod command;
pub mod css;
pub mod flow;
pub mod inline;
pub mod parse;
pub mod pre;

/// Make the import commands known.
pub fn register() -> Result<(), &'static str> {
    deckcraft_engine::register_specs(command::specs)
}
