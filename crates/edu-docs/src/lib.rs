//! # edu-docs — library documentation from doc bundles (F6, FORMATS.md §4)
//!
//! ## What it does
//! A *doc bundle* is a folder an external provider writes: `manifest.json` (the library's
//! entries) and one Markdown page per entry, with fixed `##` sections. This crate reads a bundle
//! ([`bundle`]), finds entries ([`search`]) and cuts a page down to the sections and lines a
//! slide shows ([`page`]). The commands `edu.docsOpen`, `edu.docsSearch` and `edu.docsPage` give
//! the same to the automation interface. [`normalize`] turns a docstring of any common style
//! (OpenCV's Doxygen, NumPy, Google, Sphinx, plain) into one such page, with formulas converted to
//! Typst (D-061). The slide element (`edu.docs`) comes later (P5.4).
//!
//! ## Libraries used and why
//! `serde_json` for the manifest, `thiserror` for errors (as upstream).
//!
//! ## Rust concepts used here
//! See `bundle` (borrowing entries out of the manifest), `search` (`sort_by_key` with tuples) and
//! `normalize::latex` (a recursive-descent parser).
//!
//! ## Upstream touch points
//! Commands registered through `deckcraft_engine::register_specs` (seam S4); file access checked
//! with `deckcraft_engine::file_access`.

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
#![forbid(unsafe_code)]

pub mod bundle;
mod command;
pub mod normalize;
pub mod page;
pub mod search;
pub mod source;

/// What can go wrong reading a bundle.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}: {1}")]
    Io(String, std::io::Error),
    #[error("not a doc bundle: {0}")]
    Format(String),
    #[error("no entry `{0}` in the bundle")]
    Unknown(String),
}

/// Make the documentation commands known. Call it once, before the first command runs.
pub fn register() -> Result<(), &'static str> {
    deckcraft_engine::register_specs(command::specs)
}
