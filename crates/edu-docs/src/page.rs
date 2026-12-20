//! # page — a bundle page split into its `##` sections, and excerpts of it
//!
//! Pages use fixed level-2 headings (`## Signature`, `## Brief`, `## Parameters`…, FORMATS §4).
//! [`sections`] splits a page at them (a `##` inside a fenced code block is code, not a heading);
//! [`excerpt`] keeps the sections a slide asks for, in page order, and at most so many lines.
//! [`links`] lists the `edu:` targets a page points to.

/// One section: its heading (empty for the text before the first `##`) and its body.
#[derive(Clone, Debug, PartialEq)]
pub struct Section {
    pub title: String,
    pub body: String,
}

/// `text` split at its level-2 headings, outside fenced code blocks.
pub fn sections(text: &str) -> Vec<Section> {
    let mut out = vec![Section { title: String::new(), body: String::new() }];
    let mut fence: Option<&str> = None;
    for line in text.lines() {
        let trimmed = line.trim_start();
        let marker = ["```", "~~~"].into_iter().find(|m| trimmed.starts_with(m));
        match (fence, marker) {
            (None, Some(m)) => fence = Some(m),
            (Some(f), Some(m)) if f == m && trimmed.trim_end() == m => fence = None,
            _ => {}
        }
        if fence.is_none()
            && marker.is_none()
            && let Some(title) = line.strip_prefix("## ")
        {
            out.push(Section { title: title.trim().to_string(), body: String::new() });
            continue;
        }
        if let Some(last) = out.last_mut() {
            last.body.push_str(line);
            last.body.push('\n');
        }
    }
    out.retain(|s| !s.title.is_empty() || !s.body.trim().is_empty());
    out
}

/// The sections of `text` named in `wanted` (all when empty; names match case-insensitively),
/// with their headings, cut to `max_lines` lines. Returns the text and whether it was cut.
pub fn excerpt(text: &str, wanted: &[String], max_lines: Option<usize>) -> (String, bool) {
    let mut lines: Vec<String> = Vec::new();
    for s in sections(text) {
        if !wanted.is_empty() && !wanted.iter().any(|w| w.eq_ignore_ascii_case(&s.title)) {
            continue;
        }
        if !s.title.is_empty() {
            if !lines.is_empty() {
                lines.push(String::new());
            }
            lines.push(format!("## {}", s.title));
        }
        lines.extend(s.body.trim_end().lines().map(str::to_string));
    }
    // Blank lines at the edges carry nothing.
    while lines.first().is_some_and(|l| l.trim().is_empty()) {
        lines.remove(0);
    }
    let cut = max_lines.is_some_and(|m| lines.len() > m);
    if let Some(m) = max_lines {
        lines.truncate(m);
    }
    (lines.join("\n"), cut)
}

/// The `edu:` link targets in `text`, in order, without repeats.
pub fn links(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for (at, _) in text.match_indices("](edu:") {
        let rest = text.get(at + 6..).unwrap_or_default();
        let target: String = rest.chars().take_while(|c| *c != ')' && !c.is_whitespace()).collect();
        if !target.is_empty() && !out.contains(&target) {
            out.push(target);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str = "# f\n\n## Brief\nDoes a thing.\n\n## Examples\n```python\n## not a heading\nf()\n```\n\n## See also\n[g](edu:m.g), [g again](edu:m.g) and [h](edu:m.h)\n";

    #[test]
    fn headings_inside_code_stay_code() {
        let titles: Vec<String> = sections(PAGE).into_iter().map(|s| s.title).collect();
        assert_eq!(titles, ["", "Brief", "Examples", "See also"]);
    }

    #[test]
    fn an_excerpt_keeps_the_asked_sections_in_page_order_and_cuts_at_max_lines() {
        let (text, cut) = excerpt(PAGE, &["see ALSO".into(), "brief".into()], None);
        assert!(!cut && text.find("## Brief") < text.find("## See also") && !text.contains("Examples"), "{text}");
        let (short, cut) = excerpt(PAGE, &[], Some(3));
        assert!(cut && short.lines().count() == 3, "{short}");
        assert_eq!(links(PAGE), ["m.g", "m.h"]);
    }
}
