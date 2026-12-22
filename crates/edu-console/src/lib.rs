//! # edu-console — run code on the slide (F5, F5e, D-053)
//!
//! ## What it does
//! The `edu.console` element shows what a code block printed when it ran, and the commands that
//! run it (`edu.run`), read and store its output, stop it and type into it. Programs come only
//! from the user's `tools.toml` and start only on a command (C5). While a run lasts, the window
//! (`edu-ui`) draws its output live; the deck keeps the last output, so it shows without running.
//! The `edu.launch` button ([`launch`]) starts a demo program from the deck's folder; `tools`
//! reads, changes and tests the user's `tools.toml` (the Tools pane);
//! [`repl`] is the interactive console of the slide show; `deck_tools` keeps a copy of the tools a deck uses in the deck, and imports it on confirmation.
//!
//! ## Libraries used and why
//! `edu-tools` (runners and runs), `edu-code` (the block), `edu-core` (envelope and pictures).
//!
//! ## Rust concepts used here
//! See `kind` and `command`.
//!
//! ## Upstream touch points
//! Commands registered through `deckcraft_engine::register_specs` (seam S4).

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
#![forbid(unsafe_code)]

mod command;
pub mod deck_tools;
mod figure;
pub mod kind;
pub mod launch;
pub mod repl;
mod tools;
pub mod trust;

pub use command::{Running, finished, run_of, running, status};

static CONSOLE: kind::ConsoleKind = kind::ConsoleKind;
static LAUNCH: launch::LaunchKind = launch::LaunchKind;

/// Make the `edu.console` kind and its commands known. Call it once, before the first command runs.
pub fn register() -> Result<(), &'static str> {
    edu_core::registry::register(&CONSOLE);
    edu_core::registry::register(&LAUNCH);
    deckcraft_engine::register_specs(command::specs)?;
    deckcraft_engine::register_specs(launch::specs)?;
    deckcraft_engine::register_specs(tools::specs)?;
    deckcraft_engine::register_specs(deck_tools::specs)?;
    deckcraft_engine::register_specs(repl::specs)
}
