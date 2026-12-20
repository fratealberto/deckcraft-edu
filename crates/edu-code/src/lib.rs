//! # edu-code — code blocks on slides (F1)
//!
//! ## What it does
//! The `edu.code` element kind (FORMATS.md §1): a picture of syntax-highlighted code whose source
//! text travels in the picture's tags, so it can be edited and run later. [`highlight`] colours
//! the code, [`kind`] holds the payload schema and builds the fallback pictures, and the
//! `edu.insertCode` / `edu.updateCode` commands (in `command`) put a block on the current slide and
//! change it. [`register`] makes the kind and the commands known; `edu_app::register` calls it.
//!
//! ## Libraries used and why
//! - Our own lexer for the colours (D-031, see [`highlight`]).
//! - `edu-core`: envelope, tags, kind registry, text-to-picture fallback (shared by every kind).
//! - `deckcraft-engine`: the command registry (seam S4) and `Session`, so the command works the
//!   same from the GUI, `deckcraft-cli run` and MCP `run_command`.
//!
//! ## Rust concepts used here
//! - A `static` holding a unit struct (`static CODE: kind::Code = kind::Code;`) gives the
//!   `&'static dyn ExtensionKind` the registry needs, with no allocation.
//!
//! ## Upstream touch points
//! - `deckcraft_engine::register_specs` (seam S4), through `edu_app::register` (seam S6).
//! - `xtask/src/layers.rs` `TABLE` (seam S6): layer L6, because the crate uses the engine (L5).
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
#![forbid(unsafe_code)]

mod command;
pub mod diff;
pub mod file;
pub mod highlight;
pub mod indent;
pub mod kind;
pub mod source;
mod sync;

static CODE: kind::Code = kind::Code;

/// Make the `edu.code` kind and its commands known. Call it once, before the first command runs.
pub fn register() -> Result<(), &'static str> {
    edu_core::registry::register(&CODE);
    deckcraft_engine::register_specs(command::specs)
}
