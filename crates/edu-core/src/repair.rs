//! # repair — find Edu elements whose pictures are out of date and redraw them (D-034)
//!
//! ## What it does
//! The payload is the truth and the pictures are a cache (D-022), so a picture can always be
//! rebuilt. Other apps and other DeckCraft builds can leave a stale cache behind: unmodified
//! DeckCraft drops the SVG when it saves, PowerPoint can resize, crop or recolour the picture, and a
//! newer payload version may be waiting for a migration. [`scan`] lists the elements of a
//! presentation that need a redraw and why ([`Problem`]); [`repair`] redraws them from their
//! payloads. Nothing here runs by itself: the `edu.check` and `edu.refresh` commands (crate
//! `edu-app`) call it, and the GUI asks the user before repairing.
//!
//! ## Libraries used and why
//! `deckcraft-model` (slides, shapes, media) and the [`registry`] of element kinds.
//!
//! ## Rust concepts used here
//! - `std::mem::take` moves a slide's shape list out (leaving an empty `Vec`), so the shapes and
//!   the presentation's media can be changed at the same time without two `&mut` borrows of `doc`.
//! - `Arc::make_mut` clones a shared slide before changing it (copy-on-write). It is called only
//!   for slides that have something to repair, so an untouched slide stays shared with the undo
//!   history.
//!
//! ## Upstream touch points
//! - `Presentation::add_media` (de-duplicates equal bytes) and `PictureFill` (`svg` is seam S1).

use std::sync::Arc;

use deckcraft_model::style::{PictureFill, PictureMode};
use deckcraft_model::{Presentation, Shape, ShapeId, ShapeKind};
use serde::Serialize;

use crate::element::{self, Envelope};
use crate::fallback::Fallback;
use crate::{Error, registry};

/// Why an element's pictures must be redrawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Problem {
    /// The SVG version is gone (an app that doesn't know it saved the file).
    NoVector,
    /// The raster picture is missing or empty, or the shape is no longer a picture.
    NoPicture,
    /// The shape was resized outside Edu: a window kind shows the wrong part of its content.
    Resized,
    /// The picture was cropped, tiled or given an artistic effect outside Edu.
    Reshaped,
    /// `EDU_KIND` or `EDU_VERSION` disagree with the payload.
    Tags,
    /// The payload has an older schema version that can be brought up to date.
    Outdated,
}

/// An Edu element that needs attention.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Finding {
    /// The slide's index, from 0 (as `slide.go` counts).
    pub slide: usize,
    pub id: ShapeId,
    /// The element kind, or `""` when the payload can't be read.
    pub kind: String,
    /// What to repair; empty when `error` is set.
    pub problems: Vec<Problem>,
    /// Why the element can't be repaired here (broken payload, unknown kind, newer version).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl Finding {
    pub fn repairable(&self) -> bool {
        self.error.is_none()
    }
}

/// Every Edu element of `doc`'s slides (inside groups too) that needs a redraw or can't be read.
pub fn scan(doc: &Presentation) -> Vec<Finding> {
    let mut found = Vec::new();
    for (index, slide) in doc.slides.iter().enumerate() {
        walk(&slide.shapes, &mut |shape| {
            if element::is_element(shape) || element::is_stripped(shape) {
                found.extend(inspect(doc, index, shape));
            }
        });
    }
    found
}

/// Redraw the repairable elements of `findings` (all of them, or those in `only`) and return
/// their ids. A failure leaves `doc` partly changed: callers run this inside an engine command,
/// which puts the presentation back.
pub fn repair(doc: &mut Presentation, findings: &[Finding], only: Option<&[ShapeId]>) -> Result<Vec<ShapeId>, Error> {
    let wanted: Vec<&Finding> = findings.iter().filter(|f| f.repairable() && only.is_none_or(|ids| ids.contains(&f.id))).collect();
    let mut done = Vec::new();
    for finding in wanted {
        let Some(slide) = doc.slides.get_mut(finding.slide) else { continue };
        let mut shapes = std::mem::take(&mut Arc::make_mut(slide).shapes);
        let result = match find_mut(&mut shapes, finding.id) {
            Some(shape) => redraw(doc, shape).map(|()| true),
            None => Ok(false),
        };
        if let Some(slide) = doc.slides.get_mut(finding.slide) {
            Arc::make_mut(slide).shapes = shapes;
        }
        if result? {
            done.push(finding.id);
        }
    }
    Ok(done)
}

/// Redraw every element of `doc` whose envelope `wanted` accepts (inside groups too), for a
/// change outside the elements themselves such as a deck preset. Returns their ids.
pub fn redraw_where(doc: &mut Presentation, wanted: &dyn Fn(ShapeId, &Envelope) -> bool) -> Result<Vec<ShapeId>, Error> {
    fn walk(doc: &mut Presentation, shapes: &mut [Shape], wanted: &dyn Fn(ShapeId, &Envelope) -> bool, done: &mut Vec<ShapeId>) -> Result<(), Error> {
        for shape in shapes {
            if let Ok(Some(envelope)) = element::read(shape)
                && wanted(shape.id, &envelope)
            {
                redraw(doc, shape)?;
                done.push(shape.id);
            }
            if let Some(children) = shape.children_mut() {
                walk(doc, children, wanted, done)?;
            }
        }
        Ok(())
    }
    let mut done = Vec::new();
    for i in 0..doc.slides.len() {
        let Some(slide) = doc.slides.get_mut(i) else { continue };
        let mut shapes = std::mem::take(&mut Arc::make_mut(slide).shapes);
        let result = walk(doc, &mut shapes, wanted, &mut done);
        if let Some(slide) = doc.slides.get_mut(i) {
            Arc::make_mut(slide).shapes = shapes;
        }
        result?;
    }
    Ok(done)
}

/// Rebuild `shape`'s pictures from its payload at its current size, keeping its alt text,
/// transparency and colour corrections.
pub fn redraw(doc: &mut Presentation, shape: &mut Shape) -> Result<(), Error> {
    let envelope = element::read_tags(shape)?.ok_or(Error::NotAPicture)?;
    let kind = registry::get(&envelope.kind)?;
    let mut envelope = kind.migrate(envelope)?;
    if let Some(x) = shape.xfrm {
        envelope = kind.fit(envelope, x.w, x.h)?;
    }
    let pictures = kind.fallback(&envelope, &crate::settings::Context::of(doc)?)?;
    set_pictures(doc, shape, pictures)?;
    element::write(shape, &envelope)
}

/// Make `pictures` the picture of `shape`: the PNG as its raster, the SVG as its vector version.
/// Crop, tiling and artistic effects are dropped (the picture is drawn for the shape's size);
/// transparency and colour corrections stay.
pub fn set_pictures(doc: &mut Presentation, shape: &mut Shape, pictures: Fallback) -> Result<(), Error> {
    let png = doc.add_media("edu.png", "image/png", pictures.png).ok_or(Error::Full)?;
    let svg = doc.add_media("edu.svg", "image/svg+xml", pictures.svg).ok_or(Error::Full)?;
    let kept = match &shape.kind {
        ShapeKind::Picture { fill } => PictureFill { alpha: fill.alpha, adjust: fill.adjust.clone(), upright: fill.upright, ..Default::default() },
        _ => PictureFill::default(),
    };
    shape.kind = ShapeKind::Picture { fill: PictureFill { media: png, svg: Some(svg), ..kept } };
    Ok(())
}

fn walk<'a>(shapes: &'a [Shape], visit: &mut impl FnMut(&'a Shape)) {
    for shape in shapes {
        visit(shape);
        walk(shape.children(), visit);
    }
}

pub(crate) fn find_mut(shapes: &mut [Shape], id: ShapeId) -> Option<&mut Shape> {
    for shape in shapes {
        if shape.id == id {
            return Some(shape);
        }
        if let Some(found) = shape.children_mut().and_then(|children| find_mut(children, id)) {
            return Some(found);
        }
    }
    None
}

/// The finding for one Edu element, or `None` when it is up to date.
fn inspect(doc: &Presentation, slide: usize, shape: &Shape) -> Option<Finding> {
    let finding = |kind: &str, problems, error| Finding { slide, id: shape.id, kind: kind.into(), problems, error };
    let envelope = match element::read_tags(shape) {
        Ok(Some(envelope)) => envelope,
        Ok(None) => return None,
        Err(e) => return Some(finding("", Vec::new(), Some(e.to_string()))),
    };
    match problems(doc, shape, &envelope) {
        Ok(problems) if problems.is_empty() => None,
        Ok(problems) => Some(finding(&envelope.kind, problems, None)),
        Err(e) => Some(finding(&envelope.kind, Vec::new(), Some(e.to_string()))),
    }
}

fn problems(doc: &Presentation, shape: &Shape, envelope: &Envelope) -> Result<Vec<Problem>, Error> {
    let kind = registry::get(&envelope.kind)?;
    let current = kind.migrate(envelope.clone())?;
    let ShapeKind::Picture { fill } = &shape.kind else { return Ok(vec![Problem::NoPicture]) };
    let present = |id| doc.media.iter().any(|m| m.id == id && !m.data.is_empty());
    let resized = match shape.xfrm {
        Some(x) => kind.fit(current.clone(), x.w, x.h)? != current,
        None => false,
    };
    let checks = [
        (Problem::NoVector, !fill.svg.is_some_and(present)),
        (Problem::NoPicture, !present(fill.media)),
        (Problem::Resized, resized),
        (Problem::Reshaped, fill.crop != [0.0; 4] || fill.mode != PictureMode::default() || fill.artistic.is_some()),
        (Problem::Tags, element::repair_tags(&mut shape.clone())?),
        (Problem::Outdated, current.version != envelope.version),
    ];
    Ok(checks.into_iter().filter_map(|(p, on)| on.then_some(p)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::ExtensionKind;
    use deckcraft_model::Xfrm;
    use serde_json::json;

    /// A window kind: its picture is drawn at `data.size`, and `fit` takes the shape's size.
    struct Window;

    impl ExtensionKind for Window {
        fn kind(&self) -> &'static str {
            "test.window"
        }
        fn version(&self) -> u32 {
            2
        }
        fn migrate(&self, mut envelope: Envelope) -> Result<Envelope, Error> {
            match envelope.version {
                1 | 2 => {
                    envelope.version = 2;
                    Ok(envelope)
                }
                found => Err(Error::UnsupportedVersion { kind: envelope.kind, found, current: 2 }),
            }
        }
        fn fit(&self, mut envelope: Envelope, w: f64, h: f64) -> Result<Envelope, Error> {
            envelope.data = json!({"size": [w, h]});
            Ok(envelope)
        }
        fn fallback(&self, envelope: &Envelope, _: &crate::settings::Context) -> Result<Fallback, Error> {
            let svg = format!("<svg xmlns='http://www.w3.org/2000/svg' data-size='{}'/>", envelope.data["size"]);
            Ok(Fallback { svg: svg.into_bytes(), png: vec![1, 2, 3], width_pt: 10.0, height_pt: 10.0 })
        }
    }

    static WINDOW: Window = Window;

    /// A presentation whose first slide holds an up-to-date `test.window` element of 100×50 pt,
    /// inside a group when `grouped`.
    fn deck(grouped: bool) -> (Presentation, ShapeId) {
        registry::register(&WINDOW);
        let mut doc = Presentation::default();
        let mut shape = Shape { id: ShapeId(doc.alloc_id().unwrap()), xfrm: Some(Xfrm::new(0.0, 0.0, 100.0, 50.0)), ..Default::default() };
        shape.kind = ShapeKind::Picture { fill: PictureFill::default() };
        let envelope = Envelope { kind: "test.window".into(), version: 2, data: json!({"size": [100.0, 50.0]}) };
        element::write(&mut shape, &envelope).unwrap();
        redraw(&mut doc, &mut shape).unwrap();
        let id = shape.id;
        let shape = if grouped {
            let children = vec![shape];
            Shape { id: ShapeId(doc.alloc_id().unwrap()), kind: ShapeKind::Group { children, child: Xfrm::default() }, ..Default::default() }
        } else {
            shape
        };
        Arc::make_mut(&mut doc.slides[0]).shapes.push(shape);
        (doc, id)
    }

    fn element(doc: &mut Presentation) -> &mut Shape {
        let last = Arc::make_mut(&mut doc.slides[0]).shapes.last_mut().unwrap();
        if last.is_group() { &mut last.children_mut().unwrap()[0] } else { last }
    }

    fn fill(shape: &mut Shape) -> &mut PictureFill {
        match &mut shape.kind {
            ShapeKind::Picture { fill } => Some(fill),
            _ => None,
        }
        .unwrap()
    }

    #[test]
    fn an_up_to_date_element_needs_nothing() {
        for grouped in [false, true] {
            assert!(scan(&deck(grouped).0).is_empty());
        }
    }

    #[test]
    fn each_outside_change_is_found_and_a_repair_clears_it() {
        let changes: [(Problem, fn(&mut Shape)); 6] = [
            (Problem::NoPicture, |s| s.kind = ShapeKind::Shape),
            (Problem::NoVector, |s| fill(s).svg = None),
            (Problem::NoPicture, |s| fill(s).media = deckcraft_model::MediaId(9999)),
            (Problem::Resized, |s| s.xfrm = Some(Xfrm::new(0.0, 0.0, 300.0, 50.0))),
            (Problem::Reshaped, |s| fill(s).crop = [0.1, 0.0, 0.0, 0.0]),
            (Problem::Tags, |s| s.tags.retain(|(n, _)| n != element::TAG_VERSION)),
        ];
        for grouped in [false, true] {
            for (problem, change) in changes {
                let (mut doc, id) = deck(grouped);
                change(element(&mut doc));
                let found = scan(&doc);
                assert_eq!(found.len(), 1, "{problem:?}");
                assert_eq!((found[0].id, found[0].problems.as_slice()), (id, [problem].as_slice()));
                assert_eq!(repair(&mut doc, &found, None).unwrap(), vec![id]);
                assert!(scan(&doc).is_empty(), "{problem:?} repaired (grouped: {grouped})");
            }
        }
    }

    #[test]
    fn a_resized_window_is_redrawn_at_its_new_size_keeping_transparency() {
        let (mut doc, _) = deck(false);
        let shape = element(&mut doc);
        shape.xfrm = Some(Xfrm::new(0.0, 0.0, 300.0, 50.0));
        fill(shape).alpha = Some(0.5);
        let found = scan(&doc);
        repair(&mut doc, &found, None).unwrap();
        let shape = element(&mut doc);
        assert_eq!(element::read(shape).unwrap().unwrap().data, json!({"size": [300.0, 50.0]}));
        assert_eq!(fill(shape).alpha, Some(0.5));
    }

    #[test]
    fn an_old_version_is_migrated_and_an_unreadable_element_is_left_alone() {
        let (mut doc, _) = deck(false);
        let mut old = element::read(element(&mut doc)).unwrap().unwrap();
        old.version = 1;
        element::write(element(&mut doc), &old).unwrap();
        assert_eq!(scan(&doc)[0].problems, [Problem::Outdated]);
        let found = scan(&doc);
        repair(&mut doc, &found, None).unwrap();
        assert!(scan(&doc).is_empty());

        for broken in [json!({"kind": "test.window", "version": 3, "data": null}), json!({"kind": "test.nobody", "version": 1, "data": null})] {
            let (mut doc, _) = deck(false);
            let shape = element(&mut doc);
            shape.tags.retain(|(n, _)| n != element::TAG_PAYLOAD);
            shape.tags.push((element::TAG_PAYLOAD.into(), broken.to_string()));
            let found = scan(&doc);
            assert!(found.len() == 1 && !found[0].repairable(), "{broken}");
            let before = doc.clone();
            assert!(repair(&mut doc, &found, None).unwrap().is_empty());
            assert_eq!(doc, before, "nothing changed");
        }
    }

    #[test]
    fn only_the_chosen_elements_are_repaired() {
        let (mut doc, id) = deck(false);
        fill(element(&mut doc)).svg = None;
        let found = scan(&doc);
        assert!(repair(&mut doc, &found, Some(&[ShapeId(id.0 + 100)])).unwrap().is_empty());
        assert_eq!(scan(&doc).len(), 1);
    }
}
