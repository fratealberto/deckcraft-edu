//! # edu-markdown — Markdown text on a slide (F7, D-047)
//!
//! ## What it does
//! The `edu.markdown` element: Markdown text (CommonMark with GitHub tables, strikethrough and
//! task lists) laid out in the element's window and drawn as a picture, like code blocks. Code
//! fences use the code-block highlighter. Formulas are shown as their source and reported until
//! a math engine is chosen (D-046, D-047).
//!
//! Modules: [`parse`] (Markdown → blocks), [`markup`] (the format bar's marks), [`layout`] (blocks → SVG), [`kind`] (the payload and
//! its pictures), `command` (`edu.insertMarkdown`, `edu.updateMarkdown`).
//!
//! ## Libraries used and why
//! `pulldown-cmark` for parsing; `deckcraft-fonts` and `edu-core` for glyph outlines; `edu-code`
//! for code colours.
//!
//! ## Rust concepts used here
//! See each module.
//!
//! ## Upstream touch points
//! Commands registered through `deckcraft_engine::register_specs` (seam S4).

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
#![forbid(unsafe_code)]

mod command;
pub mod kind;
pub mod layout;
pub mod markup;
pub mod parse;

static MARKDOWN: kind::MarkdownKind = kind::MarkdownKind(kind::KIND);
static DOCS: kind::MarkdownKind = kind::MarkdownKind(kind::DOCS_KIND);

/// Make the `edu.markdown` and `edu.docs` kinds and their commands known. Call it once, before the
/// first command runs.
pub fn register() -> Result<(), &'static str> {
    edu_core::registry::register(&MARKDOWN);
    edu_core::registry::register(&DOCS);
    deckcraft_engine::register_specs(command::specs)
}
