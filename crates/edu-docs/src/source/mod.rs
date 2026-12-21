//! # source — where imported documentation comes from (F6, D-061)
//!
//! ## What it does
//! A source turns a symbol into a [`Raw`](crate::normalize::Raw) entry, which
//! [`normalize`](crate::normalize) makes into a page. Sources run only when the user asks (the
//! Import Documentation action or `edu.docsLookup`); nothing here runs on open.
//! - [`python`]: the symbol's docstring read by the user's own Python environment (`[envs.*]` of
//!   `tools.toml`), as the legacy `pyhelp`/`cvhelp`. It imports the symbol's module, so it runs
//!   that library's code: desktop only, through `edu-tools`.
//!
//! ## Upstream touch points
//! None.

pub mod python;
