//! # edu-math — formulas for Markdown text and documentation (F7, F7d, D-074, D-077)
//!
//! ## What it does
//! Reads formulas written in Typst math or LaTeX and lays them out for the Edu elements that show
//! them. This first module converts LaTeX to Typst math ([`latex`]).
//!
//! ## Libraries used and why
//! None yet: plain Rust.
//!
//! ## Rust concepts used here
//! - `#![deny(...)]` at the crate root turns the listed clippy lints into errors, as upstream's
//!   crates do.
//!
//! ## Upstream touch points
//! None.

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
#![forbid(unsafe_code)]

pub mod latex;
