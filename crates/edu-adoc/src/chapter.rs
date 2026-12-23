//! # chapter — a lesson's documented chapter merged into its slides' notes (F15, D-092)
//!
//! ## What it does
//! Courses keep a slim slide file (`pres.adoc`) beside chapter files that tell the same story
//! in full, one per language (`ita.adoc`, `eng.adoc`). [`sections`] reads a chapter (already
//! parsed by [`crate::parse`]) as Markdown sections in book syntax (FORMATS §8): `==` → `#`,
//! `===` → `##`, `====` → `###`, listings fenced, pictures as placements. [`align`] gives each
//! section the slide it belongs to: the next slide showing one of its pictures, else the next
//! slide with its title, else the slide of the section before. [`merge`] writes the slides'
//! notes: the speaker's own notes in a `::: speaker` div, each language's text in its div.
//!
//! ## Rust concepts used here
//! - `&dyn Fn(&str, Option<&str>) -> String`: the caller decides how a picture is written (a
//!   label of a slide picture or a file path), so this module needs no file system.

use crate::parse::{Doc, Item};

/// A heading's text and what follows it, up to the next `==`/`===` heading.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Section {
    pub title: String,
    /// The section in book Markdown, its heading first.
    pub md: String,
    /// File names (lower case) of its pictures.
    pub pictures: Vec<String>,
}

/// A fence of backticks longer than any run in `text`.
fn fence(language: &str, text: &str) -> String {
    let longest = text.split(|c| c != '`').map(str::len).max().unwrap_or(0);
    let ticks = "`".repeat(longest.max(2) + 1);
    format!("{ticks}{language}\n{}\n{ticks}", text.trim_end())
}

/// The chapter `doc` as sections. `picture(path, caption)` writes a picture's placement; `code`
/// gives a listing's text (a file's, read by the caller).
pub fn sections(doc: &Doc, picture: &dyn Fn(&str, Option<&str>) -> String, code: &dyn Fn(&Item) -> Option<String>) -> Vec<Section> {
    let mut out = Vec::new();
    for slide in &doc.slides {
        let mut sec = Section { title: slide.title.clone(), ..Section::default() };
        let mut parts: Vec<String> = Vec::new();
        if slide.level >= 2 && !slide.title.trim().is_empty() {
            parts.push(format!("{} {}", "#".repeat(usize::from(slide.level - 1)), slide.title.trim()));
        }
        for item in slide.items() {
            let md = match item {
                Item::Text(t) => t.trim().to_string(),
                Item::Code { language, .. } | Item::CodeFile { language: Some(language), .. } => {
                    code(item).map(|t| fence(language, &t)).unwrap_or_default()
                }
                Item::CodeFile { path, .. } => code(item).map(|t| fence("", &t)).unwrap_or_else(|| format!("*Source file:* `{path}`")),
                Item::Picture { path, caption, .. } => {
                    sec.pictures.push(crate::build::file_key(path));
                    picture(path, caption.as_deref())
                }
                Item::Launch { path, caption, .. } => format!("*{caption}:* `{path}`"),
                Item::Diagram { language, source } => fence(language, source),
                Item::Docs { source, symbol } => format!("*{source}:* `{symbol}`"),
                Item::Arrow { .. } => String::new(),
            };
            if !md.trim().is_empty() {
                parts.push(md);
            }
        }
        sec.md = parts.join("\n\n");
        if !sec.md.trim().is_empty() {
            out.push(sec);
        }
    }
    out
}

/// Letters and digits in lower case: titles compared without case, spaces or punctuation.
fn plain(t: &str) -> String {
    t.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// The slide (index into `slides`: title, picture file names) each section goes to. Slides are
/// taken in order: a section never goes before the one ahead of it.
pub fn align(sections: &[Section], slides: &[(String, Vec<String>)]) -> Vec<usize> {
    let mut at = 0;
    let mut out = Vec::with_capacity(sections.len());
    for sec in sections {
        let shares = |(_, pics): &(String, Vec<String>)| sec.pictures.iter().any(|p| pics.contains(p));
        let titled = |(title, _): &(String, Vec<String>)| !plain(title).is_empty() && plain(title) == plain(&sec.title);
        if let Some(j) = slides.iter().skip(at).position(shares).or_else(|| slides.iter().skip(at).position(titled)) {
            at += j;
        }
        out.push(at);
    }
    out
}

/// A slide's notes with the chapter text of each language (`(lang, Markdown)`): the speaker's
/// notes kept apart in `::: speaker`, so the book shows only the chapter's text.
pub fn merge(notes: &str, texts: &[(String, String)]) -> String {
    let mut out = Vec::new();
    if !notes.trim().is_empty() {
        out.push(format!("::: speaker\n{}\n:::", notes.trim()));
    }
    for (lang, md) in texts.iter().filter(|(_, md)| !md.trim().is_empty()) {
        out.push(format!("::: {lang}\n{}\n:::", md.trim()));
    }
    out.join("\n\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chapter_sections_follow_the_slides_by_pictures_then_titles_and_never_go_back() {
        let doc = crate::parse::parse(
            "= Colours\n\n== Gestione\nIntro *testo*.\n\n.Pipeline\nimage::YUV.jpg[]\n\n=== Demosaicing\nBayer.\n\n==== Dettaglio\n\
             [source,python]\n----\nx = 1\n----\n\n=== Senza figure\nSegue.\n\n=== Indietro\nimage::YUV.jpg[]\n",
        );
        let picture = |p: &str, c: Option<&str>| format!("![{}](@{})", c.unwrap_or_default(), p);
        let code = |i: &Item| if let Item::Code { text, .. } = i { Some(text.clone()) } else { None };
        let secs = sections(&doc, &picture, &code);
        let titles: Vec<&str> = secs.iter().map(|s| s.title.as_str()).collect();
        assert_eq!(titles, ["Gestione", "Demosaicing", "Senza figure", "Indietro"]);
        assert!(secs[0].md.starts_with("# Gestione") && secs[0].md.contains("![Pipeline](@YUV.jpg)"), "{}", secs[0].md);
        assert!(secs[1].md.starts_with("## Demosaicing") && secs[1].md.contains("### Dettaglio") && secs[1].md.contains("```python\nx = 1\n```"));

        let slides: Vec<(String, Vec<String>)> =
            vec![("Title".into(), vec![]), ("Image Flow".into(), vec!["yuv.jpg".into()]), ("Other".into(), vec![]), ("Demosaicing".into(), vec![])];
        // By picture, by title, then the slide before; a picture seen earlier does not go back.
        assert_eq!(align(&secs, &slides), [1, 3, 3, 3]);

        let notes = merge("Say hello.", &[("it".into(), secs[0].md.clone())]);
        assert!(notes.starts_with("::: speaker\nSay hello.\n:::") && notes.contains("::: it\n# Gestione"), "{notes}");
    }
}
