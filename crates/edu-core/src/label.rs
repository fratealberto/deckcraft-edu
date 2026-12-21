//! # label — short names of Edu elements (`code#1`, `md#2`…) (F14c, D-066)
//!
//! ## What it does
//! An element's label is its shape name, so upstream's Selection pane and `shape.rename` edit it
//! and PowerPoint keeps it. [`next`] gives the lowest free `prefix#n` in the deck for a new
//! element; [`is_automatic`] tells a name the app made (`Code 265`, or none) from one the user
//! chose, so [`automatic_to_labels`] relabels only the former.
//!
//! ## Libraries used and why
//! `deckcraft-model` (slides and shapes).
//!
//! ## Rust concepts
//! - `impl Iterator<Item = &Shape>` in a return type: the caller gets a lazy walk over every shape
//!   without a `Vec` being built.

use std::collections::HashSet;

use deckcraft_model::{Presentation, Shape};

use crate::element;

/// The label prefix of an element kind (`None`: not an Edu kind with labels).
pub fn prefix(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "edu.code" => "code",
        "edu.markdown" => "md",
        "edu.docs" => "doc",
        "edu.diagram" => "diag",
        "edu.console" => "con",
        "edu.launch" => "run",
        "edu.figure" => "fig",
        _ => return None,
    })
}

/// `shapes` and their group members, in order.
fn collect<'a>(shapes: &'a [Shape], out: &mut Vec<&'a Shape>) {
    for s in shapes {
        out.push(s);
        collect(s.children(), out);
    }
}

/// Every shape of `doc`, inside groups too.
fn all(doc: &Presentation) -> impl Iterator<Item = &Shape> {
    let mut out = Vec::new();
    for slide in &doc.slides {
        collect(&slide.shapes, &mut out);
    }
    out.into_iter()
}

/// The names in use in `doc`.
pub fn taken(doc: &Presentation) -> HashSet<String> {
    all(doc).map(|s| s.name.clone()).collect()
}

/// The first `prefix#n` (n from 1) not in `taken`.
pub fn first_free(prefix: &str, taken: &HashSet<String>) -> String {
    (1..).map(|n| format!("{prefix}#{n}")).find(|name| !taken.contains(name)).unwrap_or_default()
}

/// The label a new element of `kind` gets in `doc` (`None`: the kind has no labels).
pub fn next(doc: &Presentation, kind: &str) -> Option<String> {
    Some(first_free(prefix(kind)?, &taken(doc)))
}

/// A name the app gave: empty, or a word and the shape's number (`Code 265`, `Launch 12`).
pub fn is_automatic(name: &str) -> bool {
    match name.rsplit_once(' ') {
        None => name.is_empty(),
        Some((word, n)) => !word.is_empty() && !word.contains('#') && !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()),
    }
}

/// Give every Edu element of `doc` with an automatic name its label (slide order); the ids
/// changed. Only slides with such an element are copied (slides are shared with the undo history).
pub fn automatic_to_labels(doc: &mut Presentation) -> Vec<deckcraft_model::ShapeId> {
    let plan = plan(doc);
    for (index, id, name) in &plan {
        if let Some(slide) = doc.slides.get_mut(*index)
            && let Some(shape) = crate::repair::find_mut(&mut std::sync::Arc::make_mut(slide).shapes, *id)
        {
            shape.name = name.clone();
        }
    }
    plan.into_iter().map(|(_, id, _)| id).collect()
}

/// The new labels of the Edu elements with automatic names: slide index, shape and label.
pub fn plan(doc: &Presentation) -> Vec<(usize, deckcraft_model::ShapeId, String)> {
    let mut taken = taken(doc);
    let mut plan: Vec<(usize, deckcraft_model::ShapeId, String)> = Vec::new();
    for (index, slide) in doc.slides.iter().enumerate() {
        let mut here = Vec::new();
        collect(&slide.shapes, &mut here);
        for s in here {
            let kind = element::read(s).ok().flatten().map(|e| e.kind);
            if let Some(p) = kind.as_deref().and_then(prefix)
                && is_automatic(&s.name)
            {
                let name = first_free(p, &taken);
                taken.insert(name.clone());
                plan.push((index, s.id, name));
            }
        }
    }
    plan
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lowest_free_number_is_given_and_chosen_names_are_not_automatic() {
        let taken: HashSet<String> = ["code#1", "code#3", "md#1"].map(String::from).into();
        assert_eq!(first_free("code", &taken), "code#2");
        assert_eq!(first_free("fig", &taken), "fig#1");
        assert!(is_automatic("Code 265") && is_automatic(""));
        assert!(!is_automatic("code#2") && !is_automatic("Sorting demo") && !is_automatic("Step 2b"));
    }
}
