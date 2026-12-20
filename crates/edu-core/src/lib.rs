//! # edu-core — shared logic of DeckCraft Edu elements
//!
//! ## What it does
//! Home of everything the Edu element crates share (ARCHITECTURE.md §3): the payload envelope,
//! the `EDU_*` shape-tag codec that marks a picture as an Edu element (D-022), the element-kind
//! registry, and the helpers that build fallback images. Filled step by step in P1.5:
//! [`element`] (envelope and tags) is the first part.
//!
//! ## Libraries used and why
//! `deckcraft-model` (shapes and their tags), `serde`/`serde_json` (the JSON payload) and
//! `thiserror` (errors); see each module for details.
//!
//! ## Rust concepts used here
//! - Crate-level attributes (`#![...]` at the top of `lib.rs`) apply to the whole crate. The
//!   `deny` list below matches upstream's production crates: `unwrap`, `expect` and `panic!` are
//!   compile errors here, so every failure is returned as a `Result`.
//!
//! ## Upstream touch points
//! - `xtask/src/layers.rs` `TABLE` (seam S6): the crate sits at layer L2, so it may use `model`
//!   (L1) and can be used by `engine` (L5) and above.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
#![forbid(unsafe_code)]

pub mod element;
