//! # lesson — a presentation read as chapters of slides (F10, P6.1)
//!
//! Chapters are the presentation's sections, in order; slides before the first section, or every
//! slide when there are none, make a chapter named after the lesson. A slide gives its title,
//! its speaker notes as written (the chapter text of the PDF and HTML exports) and its Edu
//! elements, each with the files it uses relative to the deck's folder.

use std::collections::{BTreeSet, HashMap};

use deckcraft_engine::model::{Presentation, Shape, walk};
use edu_core::element;
use serde::Serialize;
use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Lesson {
    pub title: String,
    pub chapters: Vec<Chapter>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Chapter {
    pub title: String,
    pub slides: Vec<LessonSlide>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct LessonSlide {
    /// The slide's index in the presentation, from 0.
    pub index: usize,
    pub title: String,
    pub notes: String,
    pub hidden: bool,
    pub elements: Vec<ElementRef>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ElementRef {
    pub id: u32,
    pub kind: String,
    /// The shape's name (`code#1`, or one the author chose).
    pub name: String,
    /// Files the element reads, as stored (relative to the deck's folder once it was saved).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<String>,
}

impl Lesson {
    /// Every file the lesson's elements use, once each, sorted.
    pub fn files(&self) -> BTreeSet<String> {
        self.chapters.iter().flat_map(|c| &c.slides).flat_map(|s| &s.elements).flat_map(|e| e.files.iter().cloned()).collect()
    }
}

/// `doc` as a lesson named `title`.
pub fn lesson(doc: &Presentation, title: &str) -> Lesson {
    let at: HashMap<_, _> = doc.slides.iter().enumerate().map(|(i, s)| (s.id, i)).collect();
    let mut sections: Vec<(String, Vec<usize>)> =
        doc.sections.iter().map(|s| (s.name.clone(), s.slides.iter().filter_map(|id| at.get(id).copied()).collect())).collect();
    let listed: BTreeSet<usize> = sections.iter().flat_map(|(_, s)| s.iter().copied()).collect();
    let loose: Vec<usize> = (0..doc.slides.len()).filter(|i| !listed.contains(i)).collect();
    if !loose.is_empty() {
        sections.insert(0, (title.to_string(), loose));
    }
    let chapters = sections
        .into_iter()
        .filter(|(_, slides)| !slides.is_empty())
        .map(|(name, slides)| Chapter { title: name, slides: slides.into_iter().map(|i| slide(doc, i)).collect() })
        .collect();
    Lesson { title: title.to_string(), chapters }
}

fn slide(doc: &Presentation, index: usize) -> LessonSlide {
    let s = &doc.slides[index];
    let mut elements = Vec::new();
    walk(&s.shapes, &mut |shape: &Shape, _| {
        if let Ok(Some(e)) = element::read(shape) {
            elements.push(ElementRef { id: shape.id.0, kind: e.kind.clone(), name: shape.name.clone(), files: files(&e.kind, &e.data) });
        }
    });
    LessonSlide { index, title: s.title(), notes: s.notes_text().replace('\u{b}', "\n"), hidden: s.hidden, elements }
}

/// The files an element of `kind` reads.
fn files(kind: &str, data: &Value) -> Vec<String> {
    let path = match kind {
        edu_code::kind::KIND => data.pointer("/source/path"),
        edu_console::launch::KIND => data.get("file"),
        _ => None,
    };
    path.and_then(Value::as_str).filter(|p| !p.is_empty()).map(|p| vec![p.to_string()]).unwrap_or_default()
}
