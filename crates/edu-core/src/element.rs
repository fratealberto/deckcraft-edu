//! # element — what makes a shape an Edu element (D-022, FORMATS.md §1)
//!
//! ## What it does
//! An Edu element is an ordinary picture shape whose tags carry `EDU_KIND`, `EDU_VERSION` and
//! `EDU_PAYLOAD` (the JSON [`Envelope`]). This module recognises such shapes, reads and writes
//! the envelope, and repairs the two short tags from the payload ("the payload wins").
//! It only reads and changes model values: saving the change in the document goes through an
//! engine command, like every other edit.
//!
//! ## Libraries used and why
//! - `serde` / `serde_json`: the envelope is JSON, as everywhere in the `.deckcraft` format.
//!
//! ## Rust concepts used here
//! - `Option<Result<..>>` vs `Result<Option<..>>`: [`read`] returns `Ok(None)` for "not an Edu
//!   element" (a normal situation) and `Err` only for an element whose payload is broken.
//! - `#[serde(...)]` attributes describe the JSON shape next to the struct, so reading and writing
//!   can never disagree.
//!
//! ## Upstream touch points
//! - `deckcraft_model::Shape::tags` (`p:custDataLst` in PPTX) and `ShapeKind::Picture`. No seam.

use deckcraft_model::{Shape, ShapeKind};
use serde::{Deserialize, Serialize};

use crate::Error;

/// Tag holding the element kind, e.g. `edu.code`.
pub const TAG_KIND: &str = "EDU_KIND";
/// Tag holding the payload schema version, a decimal number.
pub const TAG_VERSION: &str = "EDU_VERSION";
/// Tag holding the compact JSON [`Envelope`].
pub const TAG_PAYLOAD: &str = "EDU_PAYLOAD";

/// The payload of an Edu element: its kind, the version of `data`'s schema, and the data that
/// the kind's own crate interprets.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Envelope {
    pub kind: String,
    pub version: u32,
    pub data: serde_json::Value,
}

/// The value of tag `name`, if the shape has it.
fn tag<'a>(shape: &'a Shape, name: &str) -> Option<&'a str> {
    shape.tags.iter().find(|(n, _)| n == name).map(|(_, v)| v.as_str())
}

/// Set tag `name` to `value`, keeping its place if present, else appending it.
fn set_tag(shape: &mut Shape, name: &str, value: String) {
    match shape.tags.iter_mut().find(|(n, _)| n == name) {
        Some((_, v)) => *v = value,
        None => shape.tags.push((name.to_string(), value)),
    }
}

/// Tag of a picture a run captured (F5g, D-068): the id of the code block that made it. A figure
/// is an ordinary picture, not an Edu element: its picture is the data, nothing redraws it.
pub const TAG_FIGURE: &str = "EDU_FIGURE_OF";

/// The code block a captured figure belongs to.
pub fn figure_of(shape: &Shape) -> Option<u32> {
    tag(shape, TAG_FIGURE)?.parse().ok()
}

/// Mark `shape` as the figure of code block `block`.
pub fn set_figure_of(shape: &mut Shape, block: u32) {
    set_tag(shape, TAG_FIGURE, block.to_string());
}

/// Tag of a figure's order among its block's figures (UX32, D-084): `2` for the run's second
/// figure. A figure without it is the first.
pub const TAG_FIGURE_N: &str = "EDU_FIGURE_N";

/// Which of its block's figures `shape` shows (1 for the first).
pub fn figure_n(shape: &Shape) -> u32 {
    tag(shape, TAG_FIGURE_N).and_then(|v| v.parse().ok()).unwrap_or(1)
}

/// Make `shape` its block's figure number `n` (1 removes the tag).
pub fn set_figure_n(shape: &mut Shape, n: u32) {
    shape.tags.retain(|(name, _)| name != TAG_FIGURE_N);
    if n > 1 {
        shape.tags.push((TAG_FIGURE_N.to_string(), n.to_string()));
    }
}

/// Is `shape` an Edu element: a picture with an `EDU_KIND` tag?
pub fn is_element(shape: &Shape) -> bool {
    matches!(shape.kind, ShapeKind::Picture { .. }) && tag(shape, TAG_KIND).is_some()
}

/// Is `shape` an Edu element that lost its picture: a plain shape with an `EDU_KIND` tag? An app
/// that can't read the picture (DeckCraft reading an SVG-only picture saved by PowerPoint) keeps
/// the shape and its tags; `repair` turns it back into a picture.
pub fn is_stripped(shape: &Shape) -> bool {
    matches!(shape.kind, ShapeKind::Shape) && tag(shape, TAG_KIND).is_some()
}

/// The envelope of `shape`: `Ok(None)` when it is not an Edu element, an error when it is one but
/// its payload is missing or broken. The payload is authoritative; the short tags are not read.
pub fn read(shape: &Shape) -> Result<Option<Envelope>, Error> {
    if !is_element(shape) {
        return Ok(None);
    }
    read_tags(shape)
}

/// [`read`] for an element that may have lost its picture ([`is_stripped`]).
pub fn read_tags(shape: &Shape) -> Result<Option<Envelope>, Error> {
    if !is_element(shape) && !is_stripped(shape) {
        return Ok(None);
    }
    let payload = tag(shape, TAG_PAYLOAD).ok_or(Error::MissingPayload)?;
    Ok(Some(serde_json::from_str(payload)?))
}

/// Store `envelope` on `shape` (a picture): the payload and both short tags. Other tags are kept.
pub fn write(shape: &mut Shape, envelope: &Envelope) -> Result<(), Error> {
    if !matches!(shape.kind, ShapeKind::Picture { .. }) {
        return Err(Error::NotAPicture);
    }
    let payload = serde_json::to_string(envelope)?;
    set_tag(shape, TAG_KIND, envelope.kind.clone());
    set_tag(shape, TAG_VERSION, envelope.version.to_string());
    set_tag(shape, TAG_PAYLOAD, payload);
    Ok(())
}

/// Rewrite `EDU_KIND` and `EDU_VERSION` from the payload when they disagree with it (another app
/// may have edited one tag). Returns whether anything changed.
pub fn repair_tags(shape: &mut Shape) -> Result<bool, Error> {
    let Some(envelope) = read(shape)? else { return Ok(false) };
    let version = envelope.version.to_string();
    if tag(shape, TAG_KIND) == Some(envelope.kind.as_str()) && tag(shape, TAG_VERSION) == Some(version.as_str()) {
        return Ok(false);
    }
    set_tag(shape, TAG_KIND, envelope.kind);
    set_tag(shape, TAG_VERSION, version);
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use deckcraft_model::style::PictureFill;

    fn picture() -> Shape {
        Shape { kind: ShapeKind::Picture { fill: PictureFill::default() }, tags: vec![("OTHER".into(), "kept".into())], ..Default::default() }
    }

    fn code() -> Envelope {
        Envelope { kind: "edu.code".into(), version: 1, data: serde_json::json!({"language": "python", "text": "print('ciao')"}) }
    }

    #[test]
    fn an_envelope_written_on_a_picture_reads_back_and_keeps_other_tags() {
        let mut shape = picture();
        write(&mut shape, &code()).unwrap();
        assert!(is_element(&shape));
        assert_eq!(read(&shape).unwrap(), Some(code()));
        assert!(shape.tags.contains(&("OTHER".into(), "kept".into())));
        let mut newer = code();
        newer.version = 2;
        write(&mut shape, &newer).unwrap();
        assert_eq!(shape.tags.iter().filter(|(n, _)| n.starts_with("EDU_")).count(), 3, "rewriting replaces, never duplicates");
        assert_eq!(read(&shape).unwrap(), Some(newer));
    }

    #[test]
    fn only_tagged_pictures_are_elements() {
        assert_eq!(read(&picture()).unwrap(), None, "a plain picture");
        let mut shape = picture();
        write(&mut shape, &code()).unwrap();
        shape.kind = ShapeKind::Shape;
        assert!(!is_element(&shape), "a non-picture with the tags");
        assert_eq!(read(&shape).unwrap(), None);
        assert!(matches!(write(&mut shape, &code()), Err(Error::NotAPicture)));
    }

    #[test]
    fn a_broken_or_missing_payload_is_an_error_not_a_panic() {
        let mut shape = picture();
        shape.tags.push((TAG_KIND.into(), "edu.code".into()));
        assert!(matches!(read(&shape), Err(Error::MissingPayload)));
        for bad in ["", "{", "[]", "{\"kind\": 3}", "{\"kind\": \"edu.code\", \"version\": -1, \"data\": null}"] {
            set_tag(&mut shape, TAG_PAYLOAD, bad.into());
            assert!(matches!(read(&shape), Err(Error::BadPayload(_))), "{bad:?}");
        }
    }

    #[test]
    fn the_payload_wins_over_edited_short_tags() {
        let mut shape = picture();
        write(&mut shape, &code()).unwrap();
        assert!(!repair_tags(&mut shape).unwrap(), "consistent tags stay");
        set_tag(&mut shape, TAG_KIND, "edu.markdown".into());
        set_tag(&mut shape, TAG_VERSION, "7".into());
        assert!(repair_tags(&mut shape).unwrap());
        assert_eq!(tag(&shape, TAG_KIND), Some("edu.code"));
        assert_eq!(tag(&shape, TAG_VERSION), Some("1"));
    }
}
