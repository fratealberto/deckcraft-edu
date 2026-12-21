//! # source — where imported documentation comes from (F6, D-061)
//!
//! ## What it does
//! A source turns a symbol into a [`Raw`](crate::normalize::Raw) entry, which
//! [`normalize`](crate::normalize) makes into a page. Sources run only when the user asks (the
//! Import Documentation action or `edu.docsLookup`); nothing here runs on open.
//! - [`python`]: the symbol's docstring read by the user's own Python environment (`[envs.*]` of
//!   `tools.toml`), as the legacy `pyhelp`/`cvhelp`. It imports the symbol's module, so it runs
//!   that library's code: desktop only, through `edu-tools`.
//! - [`docset`]: Dash/Zeal docsets in the folder set by `[docs] docsets` (only read; desktop
//!   only), with [`html`] reading the symbol's part of a page.
//! - [`command`]: a documentation command of `[docs.providers]` in `tools.toml` (`man {symbol}`,
//!   `tool --help`), desktop only; its output is read by `normalize::man`.
//!
//! ## Upstream touch points
//! None.

#[cfg(not(target_arch = "wasm32"))]
pub mod command;
#[cfg(not(target_arch = "wasm32"))]
pub mod docset;
pub mod html;
pub mod python;
