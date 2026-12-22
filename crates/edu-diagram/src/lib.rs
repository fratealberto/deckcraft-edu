//! # edu-diagram — diagrams from text (F7b, D-017, D-048)
//!
//! ## What it does
//! The `edu.diagram` element: diagram source (Graphviz, PlantUML, Mermaid… any language the
//! renderer knows) drawn by a renderer from the user's `tools.toml` (`edu_tools`). The SVG it
//! returns is kept in the element, so the deck shows and exports the diagram offline; only an
//! explicit insert or update renders again (C5). The picture scales with its shape.
//!
//! ## Libraries used and why
//! `edu-tools` for renderers, `edu-core` for the envelope and pictures, `deckcraft-render` to
//! check that the SVG draws.
//!
//! ## Rust concepts used here
//! See `kind` and `command`.
//!
//! ## Upstream touch points
//! Commands registered through `deckcraft_engine::register_specs` (seam S4).

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
#![forbid(unsafe_code)]

mod command;
pub mod kind;
pub mod outline;
pub mod templates;

static DIAGRAM: kind::DiagramKind = kind::DiagramKind;

/// Make the `edu.diagram` kind and its commands known. Call it once, before the first command runs.
pub fn register() -> Result<(), &'static str> {
    edu_core::registry::register(&DIAGRAM);
    deckcraft_engine::register_specs(command::specs)
}
