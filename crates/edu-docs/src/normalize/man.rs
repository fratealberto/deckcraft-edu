//! # man — a manual page (or any `--help` text) as a sectioned page (P5.3c, D-061)
//!
//! ## What it does
//! [`doc`] reads the text a command printed: `man`'s formatted page (headings in capitals at the
//! left margin, body indented) or a plain `--help` text. Overstrike (`X\bX` bold, `_\bX`
//! underline, which `man` writes when not told otherwise) is removed. Man sections map to the
//! page's fixed ones: NAME → Brief, SYNOPSIS → Signature, options (a line starting with `-` and
//! its indented text) → Parameters, EXIT STATUS / RETURN VALUE → Returns, EXAMPLES, SEE ALSO;
//! others keep their title. A text without man headings becomes one Description code block, so
//! its alignment survives.
//!
//! ## Rust concepts used here
//! - `char_indices` walks a string by characters with their byte offsets (UTF-8 safe slicing).

use super::{Doc, Item, escape_text};

/// The text without overstrike (`X\bX`, `_\bX` become `X`), with words hyphenated at a line end
/// joined again and groff's hyphen and minus (U+2010, U+2212) as `-`.
fn plain(text: &str) -> String {
    let mut out: Vec<char> = Vec::with_capacity(text.len());
    for c in text.chars() {
        if c == '\u{8}' {
            out.pop();
        } else {
            out.push(c);
        }
    }
    let text: String = out.into_iter().filter(|c| *c == '\n' || *c == '\t' || !c.is_control()).collect();
    let mut joined = String::with_capacity(text.len());
    let mut lines = text.lines().peekable();
    while let Some(line) = lines.next() {
        let mut line = line.to_string();
        while line.ends_with('\u{2010}') && lines.peek().is_some_and(|n| !n.trim().is_empty()) {
            line.pop();
            line.push_str(lines.next().unwrap_or_default().trim_start());
        }
        joined.push_str(&line);
        joined.push('\n');
    }
    joined.replace(['\u{2010}', '\u{2011}', '\u{2212}'], "-")
}

/// A line of man text as Markdown: spaces squeezed, `*` kept literal (`10*1024`).
fn md(text: &str) -> String {
    escape_text(&squeeze(text)).replace('*', "\\*")
}

/// Runs of spaces (justified text) as one.
fn squeeze(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn indent(line: &str) -> usize {
    line.chars().take_while(|c| *c == ' ').count()
}

/// A man section heading: capitals (and spaces) alone at the left margin.
fn heading(line: &str) -> Option<String> {
    let t = line.trim_end();
    let ok = !t.is_empty() && indent(t) == 0 && t.chars().all(|c| c.is_ascii_uppercase() || c == ' ') && t.chars().any(|c| c.is_ascii_uppercase());
    ok.then(|| t.to_string())
}

/// `EXIT STATUS` → `Exit status`.
fn title(name: &str) -> String {
    let lower = name.to_lowercase();
    let mut chars = lower.chars();
    chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

/// A section's lines split into paragraphs (escaped text) and option items.
fn body(lines: &[String]) -> (Vec<String>, Vec<Item>) {
    // The body's indentation is its most common one: subheadings (`   Exit status:`) sit left of it.
    let mut counts = std::collections::BTreeMap::new();
    for l in lines.iter().filter(|l| !l.trim().is_empty()) {
        *counts.entry(indent(l)).or_insert(0usize) += 1;
    }
    let base = counts.iter().max_by_key(|(at, n)| (**n, std::cmp::Reverse(**at))).map_or(0, |(at, _)| *at);
    let (mut text, mut items): (Vec<String>, Vec<Item>) = (Vec::new(), Vec::new());
    let mut in_item = false;
    for line in lines {
        let t = line.trim();
        if t.is_empty() {
            if !in_item {
                text.push(String::new());
            }
            continue;
        }
        let at = indent(line);
        if at == base && t.starts_with('-') {
            // `-l     use a long listing format`, `--help display this help`: the text may
            // follow on the same line. The name is the leading `-` words (and those after a comma).
            let words: Vec<&str> = t.split_whitespace().collect();
            let mut n = 0;
            while n < words.len() && (words[n].starts_with('-') || (n > 0 && words[n - 1].ends_with(','))) {
                n += 1;
            }
            let (name, rest) = (words[..n].join(" "), words[n..].join(" "));
            let lines = if rest.is_empty() { vec![] } else { vec![md(&rest)] };
            items.push(Item { name, lines, ..Item::default() });
            in_item = true;
        } else if in_item && at > base {
            if let Some(it) = items.last_mut() {
                it.lines.push(md(t));
            }
        } else {
            in_item = false;
            text.push(md(t));
        }
    }
    (text, items)
}

/// The page parts of a command's output.
pub fn doc(output: &str) -> Doc {
    let text = plain(output);
    let mut sections: Vec<(String, Vec<String>)> = Vec::new();
    for line in text.lines() {
        if let Some(h) = heading(line) {
            sections.push((h, Vec::new()));
        } else if let Some((_, body)) = sections.last_mut()
            // Page headers and footers sit at the margin too (`LS(1) … LS(1)`): not body text.
            && (indent(line) > 0 || line.trim().is_empty())
        {
            body.push(line.to_string());
        }
    }
    let mut doc = Doc { language: "sh".into(), ..Doc::default() };
    if sections.is_empty() {
        let trimmed = text.trim_matches('\n');
        if !trimmed.trim().is_empty() {
            doc.description = vec!["```text".into(), trimmed.to_string(), "```".into()];
        }
        return doc;
    }
    for (name, lines) in sections {
        let (text, items) = body(&lines);
        match name.as_str() {
            "NAME" => {
                let line = text.join(" ");
                let brief = line.split_once(" - ").or_else(|| line.split_once(" \\- ")).map_or(line.as_str(), |(_, b)| b);
                doc.brief = vec![brief.trim().to_string()];
            }
            "SYNOPSIS" => doc.signatures.extend(lines.iter().map(|l| l.trim().to_string()).filter(|l| !l.is_empty())),
            "DESCRIPTION" | "OPTIONS" => {
                if !doc.description.is_empty() {
                    doc.description.push(String::new());
                }
                doc.description.extend(text);
                doc.params.extend(items);
            }
            "EXIT STATUS" | "RETURN VALUE" => doc.returns.push(Item { lines: text, ..Item::default() }),
            "EXAMPLES" | "EXAMPLE" => doc.examples.push(text.join("\n")),
            "SEE ALSO" => doc.see_also = vec![text.join(" ").trim().to_string()],
            other => {
                let mut all = text;
                all.extend(items.into_iter().map(|i| format!("- **{}** — {}", i.name, i.lines.join(" "))));
                doc.other.push((title(other), all));
            }
        }
    }
    doc
}

#[cfg(test)]
mod tests {
    use super::*;

    // A raw string keeps the page's indentation; `^H` stands for the overstrike backspace.
    const LS: &str = r#"LS(1)                      User Commands                      LS(1)

N^HNA^HAM^HME^HE
       ls - list directory contents

SYNOPSIS
       ls [OPTION]... [FILE]...

DESCRIPTION
       List  information  about the FILEs (the current directory by default).
       Sort  entries alphabeti‐
       cally.

   Exit status:
       0 if OK.

       ‐a, ‐‐all
              do not ignore entries starting with .

       -l     use a long listing format

       --help display this help and exit

EXIT STATUS
       0      if OK,

SEE ALSO
       dir(1), vdir(1)

GNU coreutils 9.4                 April 2024                        LS(1)
"#;

    #[test]
    fn a_man_page_maps_to_the_fixed_sections_without_overstrike_or_footer() {
        let d = doc(&LS.replace("^H", "\u{8}"));
        assert_eq!(d.brief, ["list directory contents"]);
        assert_eq!(d.signatures, ["ls [OPTION]... [FILE]..."]);
        let names: Vec<&str> = d.params.iter().map(|i| i.name.as_str()).collect();
        assert_eq!(names, ["-a, --all", "-l", "--help"]);
        assert_eq!(d.params[1].lines, ["use a long listing format"]);
        assert!(d.params[0].lines.iter().any(|l| l.contains("do not ignore")));
        assert!(d.description.iter().any(|l| l.contains("Sort entries alphabetically.")), "{:?}", d.description);
        assert_eq!(d.see_also, ["dir(1), vdir(1)"]);
        assert!(!format!("{d:?}").contains("GNU coreutils"), "the footer is dropped");
    }

    #[test]
    fn help_text_without_headings_stays_one_code_block() {
        let d = doc("usage: tool [-h]\n  -h  show help\n");
        assert_eq!(d.description.first().map(String::as_str), Some("```text"));
        assert!(d.signatures.is_empty() && d.params.is_empty());
    }
}
