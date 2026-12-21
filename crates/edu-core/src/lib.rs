//! # edu-core — shared logic of DeckCraft Edu elements
//!
//! ## What it does
//! Home of everything the Edu element crates share (ARCHITECTURE.md §5.1): the payload envelope,
//! the `EDU_*` shape-tag codec that marks a picture as an Edu element (D-022), the element-kind
//! registry, and the helpers that build fallback images: [`element`] (envelope and tags),
//! [`registry`] (element kinds), [`fallback`] (SVG with text as paths, PNG raster) and
//! [`repair`] (find and redraw out-of-date pictures).
//!
//! ## Libraries used and why
//! `deckcraft-model` (shapes and their tags), `serde`/`serde_json` (the JSON payload),
//! `deckcraft-fonts` and `deckcraft-render` (glyph outlines, SVG rasterising), `image` (PNG)
//! and `thiserror` (the [`Error`] enum, in upstream's style); see each module for details.
//!
//! ## Rust concepts used here
//! - Crate-level attributes (`#![...]` at the top of `lib.rs`) apply to the whole crate. The
//!   `deny` list below matches upstream's production crates: `unwrap`, `expect` and `panic!` are
//!   compile errors here, so every failure is returned as a `Result`.
//! - `#[derive(thiserror::Error)]` writes the `Display` and `Error` impls from the `#[error]`
//!   strings; `#[from]` lets `?` convert a library error into ours.
//!
//! ## Upstream touch points
//! - `xtask/src/layers.rs` `TABLE` (seam S6): the crate sits at layer L4 (D-030), so it may use
//!   `model`, `fonts`, `text` and `render` (L1–L3) and can be used by `engine` (L5) and above.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
#![forbid(unsafe_code)]

pub mod element;
pub mod fallback;
pub mod label;
pub mod registry;
pub mod repair;
pub mod settings;

/// What can go wrong in Edu core logic.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("the Edu element has no {} tag", element::TAG_PAYLOAD)]
    MissingPayload,
    #[error("the Edu element's payload is not a valid envelope: {0}")]
    BadPayload(#[from] serde_json::Error),
    #[error("only a picture can be an Edu element")]
    NotAPicture,
    #[error("no Edu element kind `{0}` is registered")]
    UnknownKind(String),
    #[error("`{kind}` payload version {found} is not supported (current: {current})")]
    UnsupportedVersion { kind: String, found: u32, current: u32 },
    #[error("the fallback picture could not be built: {0}")]
    Fallback(String),
    #[error("the element's data is invalid: {0}")]
    Invalid(String),
    #[error("the presentation has no room for more objects")]
    Full,
}
