//! # inline — AsciiDoc inline markup turned into Markdown (F11c, D-083)
//!
//! Covers what lessons use: `*bold*`, `_italic_` (and their doubled, unconstrained forms),
//! `` `mono` ``, `+literal+`, links (`https://…[text]`, `link:…[text]`), cross references
//! (`xref:…[text]`, `<<id,text>>`: their text), `footnote:[…]`, `kbd:[…]`, `pass:[…]`, roles
//! (`[.role]#text#`: the text), attribute references (`{name}`). Formula macros (`stem:[…]`,
//! `asciimath:[…]`, `latexmath:[…]`) are kept as written: Edu Markdown reads them (D-078).
//!
//! ## Rust concepts used here
//! - The text is walked as a `Vec<char>` with an index, so a look-behind is `chars[i - 1]`.

use std::collections::BTreeMap;

/// Macros whose `[…]` content is copied untouched.
const KEEP: [&str; 4] = ["stem:", "asciimath:", "latexmath:", "typstmath:"];

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The index of the `]` closing the `[` at `open`, counting nested brackets.
fn closing(chars: &[char], open: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (k, c) in chars.iter().enumerate().skip(open) {
        match c {
            // `\]` is an escaped bracket, inside the macro's text.
            _ if k > open && chars[k - 1] == '\\' => {}
            '[' => depth += 1,
            ']' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(k);
                }
            }
            _ => {}
        }
    }
    // Unbalanced, as `stem:[ [[1, t_x\], [0, t_y\] \] ]`: the first `]` not escaped, as Asciidoctor.
    (open + 1..chars.len()).find(|&k| chars[k] == ']' && chars[k - 1] != '\\')
}

fn starts(chars: &[char], at: usize, s: &str) -> bool {
    s.chars().enumerate().all(|(n, c)| chars.get(at + n) == Some(&c))
}

/// The end (exclusive) of a constrained span opened by `mark` at `at`: the next `mark` preceded by
/// a non-space and followed by no word character, on the same text.
fn constrained_end(chars: &[char], at: usize, mark: char) -> Option<usize> {
    let first = chars.get(at + 1)?;
    if first.is_whitespace() || *first == mark {
        return None;
    }
    (at + 1..chars.len()).find(|&k| chars[k] == mark && !chars[k - 1].is_whitespace() && chars.get(k + 1).is_none_or(|n| !is_word(*n)))
}

/// The end (index of the first closing mark) of an unconstrained span `mm…mm` opened at `at`.
fn doubled_end(chars: &[char], at: usize, mark: char) -> Option<usize> {
    (at + 2..chars.len().saturating_sub(1)).find(|&k| chars[k] == mark && chars[k + 1] == mark && k > at + 2)
}

/// `text` (one paragraph or list item) as Markdown, with `attrs` for `{name}` references.
pub fn to_markdown(text: &str, attrs: &BTreeMap<String, String>) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let prev_word = i > 0 && is_word(chars[i - 1]);
        // Formula macros: copied as written.
        if let Some(m) = KEEP.iter().find(|m| starts(&chars, i, m) && chars.get(i + m.len()) == Some(&'['))
            && let Some(end) = closing(&chars, i + m.len())
        {
            out.extend(&chars[i..=end]);
            i = end + 1;
            continue;
        }
        // Macros with a text in brackets.
        if let Some((name, len)) = ["footnote:", "kbd:", "pass:", "xref:", "link:", "mailto:", "https://", "http://", "image:", "btn:", "menu:"]
            .iter()
            .find(|m| starts(&chars, i, m) && !prev_word)
            .map(|m| (*m, m.chars().count()))
        {
            // The target runs to the `[` (no spaces), the text is inside the brackets.
            let open = (i + len..chars.len()).take_while(|&k| !chars[k].is_whitespace()).find(|&k| chars[k] == '[');
            if let Some(open) = open
                && let Some(end) = closing(&chars, open)
            {
                let target: String = chars[i + len..open].iter().collect();
                let inner: String = chars[open + 1..end].iter().collect();
                // The text before any `,attr=value` (links may carry window=_blank).
                let label = inner.split(",window=").next().unwrap_or_default().trim_matches('"').to_string();
                match name {
                    "footnote:" => out.push_str(&format!(" ({})", to_markdown(&inner, attrs))),
                    "kbd:" | "btn:" => out.push_str(&format!("`{inner}`")),
                    "menu:" => out.push_str(&format!("{target} > {}", inner.replace(',', " >"))),
                    "pass:" => out.push_str(&inner),
                    "image:" => out.push_str(&format!("[{}]", if label.is_empty() { target } else { label })),
                    "xref:" => {
                        let text = if label.is_empty() { target } else { label };
                        out.push_str(&to_markdown(&text, attrs));
                    }
                    "link:" | "mailto:" | "https://" | "http://" => {
                        let url = match name {
                            "link:" => target,
                            "mailto:" => format!("mailto:{target}"),
                            _ => format!("{name}{target}"),
                        };
                        let text = if label.is_empty() { url.clone() } else { to_markdown(&label, attrs) };
                        out.push_str(&format!("[{text}]({url})"));
                    }
                    _ => {}
                }
                i = end + 1;
                continue;
            }
        }
        match c {
            // <<id,text>> cross reference: its text (or the id).
            '<' if starts(&chars, i, "<<") => {
                if let Some(end) = (i + 2..chars.len().saturating_sub(1)).find(|&k| chars[k] == '>' && chars[k + 1] == '>') {
                    let inner: String = chars[i + 2..end].iter().collect();
                    let text = inner.split_once(',').map(|(_, t)| t.trim().to_string()).unwrap_or(inner);
                    out.push_str(&text);
                    i = end + 2;
                    continue;
                }
            }
            // [.role]#text# → text; [.role] before other markup → dropped.
            '[' if chars.get(i + 1) == Some(&'.') || chars.get(i + 1) == Some(&'#') => {
                if let Some(end) = closing(&chars, i)
                    && chars.get(end + 1).is_some_and(|n| matches!(n, '#' | '*' | '_' | '`'))
                {
                    i = end + 1;
                    continue;
                }
            }
            '#' if !prev_word => {
                if let Some(end) = constrained_end(&chars, i, '#') {
                    let inner: String = chars[i + 1..end].iter().collect();
                    out.push_str(&to_markdown(&inner, attrs));
                    i = end + 1;
                    continue;
                }
            }
            '*' | '_' => {
                let md = if c == '*' { "**" } else { "*" };
                if chars.get(i + 1) == Some(&c)
                    && let Some(end) = doubled_end(&chars, i, c)
                {
                    let inner: String = chars[i + 2..end].iter().collect();
                    out.push_str(&format!("{md}{}{md}", to_markdown(&inner, attrs)));
                    i = end + 2;
                    continue;
                }
                if !prev_word && let Some(end) = constrained_end(&chars, i, c) {
                    let inner: String = chars[i + 1..end].iter().collect();
                    out.push_str(&format!("{md}{}{md}", to_markdown(&inner, attrs)));
                    i = end + 1;
                    continue;
                }
            }
            '`' => {
                // Code spans are kept, untouched inside.
                if let Some(end) = (i + 1..chars.len()).find(|&k| chars[k] == '`') {
                    out.extend(&chars[i..=end]);
                    i = end + 1;
                    continue;
                }
            }
            '+' if !prev_word => {
                if let Some(end) = constrained_end(&chars, i, '+') {
                    let inner: String = chars[i + 1..end].iter().collect();
                    out.push_str(&format!("`{inner}`"));
                    i = end + 1;
                    continue;
                }
            }
            '{' => {
                if let Some(end) = (i + 1..chars.len()).find(|&k| chars[k] == '}') {
                    let name: String = chars[i + 1..end].iter().collect();
                    if let Some(v) = attrs.get(&name) {
                        out.push_str(v);
                        i = end + 1;
                        continue;
                    }
                }
            }
            _ => {}
        }
        out.push(c);
        i += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn md(s: &str) -> String {
        to_markdown(s, &BTreeMap::from([("course".to_string(), "Vision".to_string())]))
    }

    #[test]
    fn emphasis_links_and_references_become_markdown_and_formulas_stay_as_written() {
        assert_eq!(md("a *bold* and _it_ word"), "a **bold** and *it* word");
        assert_eq!(md("**Py**thon"), "**Py**thon");
        assert_eq!(md("snake_case_name stays"), "snake_case_name stays");
        assert_eq!(md("see https://docs.opencv.org[the docs]"), "see [the docs](https://docs.opencv.org)");
        assert_eq!(md("xref:./a.html[Course Objectives]"), "Course Objectives");
        assert_eq!(md("<<intro,the start>>"), "the start");
        assert_eq!(md("stem:[a_i * b_i]"), "stem:[a_i * b_i]");
        assert_eq!(md("stem:[ [[1, t\\], [0, 1\\] \\] ] *b*"), "stem:[ [[1, t\\], [0, 1\\] \\] ] **b**");
        assert_eq!(md("in {course}"), "in Vision");
        assert_eq!(md("[.red]#alert#"), "alert");
        assert_eq!(md("press kbd:[Ctrl+C]"), "press `Ctrl+C`");
        assert_eq!(md("2 * 3 * 4"), "2 * 3 * 4");
    }
}
