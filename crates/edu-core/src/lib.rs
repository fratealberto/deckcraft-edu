//! # edu-core — shared logic of DeckCraft Edu elements
//!
//! ## What it does
//! Home of everything the Edu element crates share (ARCHITECTURE.md §3): the payload envelope,
//! the `EDU_*` shape-tag codec that marks a picture as an Edu element (D-022), the element-kind
//! registry, and the helpers that build fallback images. It is empty until P1.5 fills it; P1.1
//! only creates it and registers it with the workspace and the layering check.
//!
//! ## Libraries used and why
//! None yet. `serde`/`serde_json` (payload) and `deckcraft-model` (shapes and tags) arrive with
//! the code that needs them, so the dependency list never runs ahead of the code.
//!
//! ## Rust concepts used here
//! - Crate-level attributes (`#![...]` at the top of `lib.rs`) apply to the whole crate. The
//!   `deny` list below matches upstream's production crates: `unwrap`, `expect` and `panic!` are
//!   compile errors here, so every failure is returned as a `Result`.
//!
//! ## Upstream touch points
//! - `Cargo.toml` `[workspace.dependencies]` and `xtask/src/layers.rs` `TABLE` (seam S6): the
//!   crate sits at layer L2, so it may use `model` (L1) and can be used by `engine` (L5) and above.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
#![forbid(unsafe_code)]
