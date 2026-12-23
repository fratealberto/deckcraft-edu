//! # edu-tools — the user's tools and the programs they name (C5)
//!
//! ## What it does
//! [`config`] reads the user's `tools.toml` (FORMATS.md §3); [`render`] turns diagram source
//! into SVG with the renderers it lists: Kroki servers tried in order, or a local program that
//! reads the source on stdin. Commands come **only** from the user's file, never from a deck or
//! a command's parameters, and nothing runs unless the user asks for a render (C5).
//! Environments and runners (Phase 4) will join [`config`].
//!
//! ## Libraries used and why
//! `toml` + `serde` for the file; `ureq` (desktop only) for Kroki, configured like craft-update's
//! agents (OS certificate checks, timeouts, response limits).
//!
//! ## Rust concepts used here
//! - `#[cfg(not(target_arch = "wasm32"))]` compiles the network and process code only for the
//!   desktop; the web build gets a function with the same signature that says it can't render.
//!
//! ## Upstream touch points
//! None.

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
#![forbid(unsafe_code)]

pub mod config;
pub mod edit;
pub mod link;
pub mod plan;
pub mod platform;
pub mod render;
pub mod run;
pub mod web;

/// What can go wrong reading the tools or rendering.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("tools.toml: {0}")]
    Config(String),
    #[error("no renderer `{0}` in tools.toml{1}")]
    UnknownRenderer(String, String),
    #[error("no {0} `{1}` in tools.toml{2}")]
    Unknown(&'static str, String, String),
    #[error("{0}")]
    Plan(String),
    #[error("{0}")]
    Render(String),
    #[error("this needs the desktop app: the web version cannot run programs, read the tools settings or reach Kroki")]
    Unavailable,
}
