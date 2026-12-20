//! # indent — reindent code (F1c, D-050)
//!
//! ## What it does
//! [`reindent`] rewrites the leading white space of code:
//! - **Brace languages** (C, C++, Java, JavaScript, TypeScript, Rust, Go, CSS, SCSS, JSON,
//!   PowerShell): each line is indented by its nesting depth in `{ ( [`, counted outside strings
//!   and comments; a line that starts with closers is dedented first.
//! - **Every other language**: the structure is the indentation (Python, YAML…) or unknown, so it
//!   is only rescaled: the common indentation is removed and each indentation unit becomes `width`
//!   spaces.
//!
//! Always: tabs in the indentation are expanded, trailing white space is removed. Lines that start
//! inside a multi-line string or comment are kept as they are.
//!
//! ## Libraries used and why
//! None: the code-block lexer (`highlight::classes`) tells strings and comments apart.
//!
//! ## Rust concepts used here
//! - `vec![false; n]` builds a vector of `n` copies; used as a per-byte mask.

use crate::highlight::{self, Class};

/// Languages whose nesting is written with brackets (canonical highlighter names).
const BRACES: [&str; 11] = ["C", "C++", "Java", "JavaScript", "TypeScript", "Rust", "Go", "CSS", "SCSS", "JSON", "PowerShell"];
/// Accepted indentation widths.
pub const WIDTHS: std::ops::RangeInclusive<usize> = 1..=16;

/// `text` reindented as `language` with `width` spaces per level (clamped to [`WIDTHS`]).
pub fn reindent(text: &str, language: &str, width: usize) -> String {
    let width = width.clamp(*WIDTHS.start(), *WIDTHS.end());
    // Bytes inside strings and comments.
    let mut quoted = vec![false; text.len()];
    for (class, range) in highlight::classes(text, language) {
        if matches!(class, Class::String | Class::Comment)
            && let Some(bytes) = quoted.get_mut(range)
        {
            bytes.fill(true);
        }
    }
    let mut lines = Vec::new();
    let mut at = 0;
    for raw in text.split_inclusive('\n') {
        let line = raw.trim_end_matches(['\n', '\r']);
        // A line starting inside a string or comment that began on an earlier line is kept.
        let kept = quoted.get(at).copied().unwrap_or(false) && continues(&quoted, text, at);
        lines.push(Line { start: at, text: line, kept });
        at += raw.len();
    }
    let braces = highlight::language_name(language).is_some_and(|name| BRACES.contains(&name));
    let out: Vec<String> = if braces { nest(&lines, &quoted, width) } else { rescale(&lines, width) };
    let mut joined = out.join("\n");
    if text.ends_with('\n') {
        joined.push('\n');
    }
    joined
}

struct Line<'a> {
    /// Byte offset of the line in the text.
    start: usize,
    text: &'a str,
    /// Inside a multi-line string or comment: left untouched.
    kept: bool,
}

/// Whether the quoted run covering byte `at` started on an earlier line.
fn continues(quoted: &[bool], text: &str, at: usize) -> bool {
    let bytes = text.as_bytes();
    let mut i = at;
    while i > 0 && quoted.get(i - 1).copied().unwrap_or(false) {
        i -= 1;
        if bytes.get(i) == Some(&b'\n') {
            return true;
        }
    }
    false
}

/// Width of `line`'s indentation with tabs expanded to `width`-column stops, and the rest.
fn indentation(line: &str, width: usize) -> (usize, &str) {
    let mut col = 0;
    for (i, c) in line.char_indices() {
        match c {
            ' ' => col += 1,
            '\t' => col += width - col % width,
            _ => return (col, &line[i..]),
        }
    }
    (col, "")
}

fn nest(lines: &[Line], quoted: &[bool], width: usize) -> Vec<String> {
    let mut depth: usize = 0;
    let mut out = Vec::with_capacity(lines.len());
    for line in lines {
        let rest = line.text.trim_start_matches([' ', '\t']);
        let offset = line.start + (line.text.len() - rest.len());
        let code = |i: usize| !quoted.get(offset + i).copied().unwrap_or(false);
        if line.kept {
            out.push(line.text.to_string());
        } else if rest.trim_end().is_empty() {
            out.push(String::new());
        } else {
            let closers = rest.char_indices().take_while(|(i, c)| matches!(c, '}' | ')' | ']') && code(*i)).count();
            out.push(format!("{}{}", " ".repeat(depth.saturating_sub(closers) * width), rest.trim_end()));
        }
        for (i, c) in rest.char_indices() {
            if code(i) {
                match c {
                    '{' | '(' | '[' => depth += 1,
                    '}' | ')' | ']' => depth = depth.saturating_sub(1),
                    _ => {}
                }
            }
        }
    }
    out
}

fn rescale(lines: &[Line], width: usize) -> Vec<String> {
    let measured: Vec<Option<(usize, &str)>> =
        lines.iter().map(|l| if l.kept || l.text.trim().is_empty() { None } else { Some(indentation(l.text, width)) }).collect();
    let base = measured.iter().flatten().map(|(n, _)| *n).min().unwrap_or(0);
    let unit = measured.iter().flatten().map(|(n, _)| n - base).filter(|n| *n > 0).fold(0, gcd);
    lines
        .iter()
        .zip(&measured)
        .map(|(line, m)| match m {
            _ if line.kept => line.text.to_string(),
            None => String::new(),
            Some((n, rest)) => {
                let levels = (n - base).checked_div(unit).unwrap_or(0);
                format!("{}{}", " ".repeat(levels * width), rest.trim_end())
            }
        })
        .collect()
}

fn gcd(a: usize, b: usize) -> usize {
    if b == 0 { a } else { gcd(b, a % b) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brace_code_is_nested_by_depth_ignoring_strings_and_comments() {
        let messy = "int main() {\nif (x) {\n        puts(\"{ not a brace\"); // }\n  }\n      return 0;\n}\n";
        let out = reindent(messy, "c", 4);
        let lines: Vec<&str> = out.lines().collect();
        assert_eq!(lines[1], "    if (x) {");
        assert_eq!(lines[2], "        puts(\"{ not a brace\"); // }");
        assert_eq!(lines[3], "    }");
        assert_eq!(lines[5], "}");
        assert!(out.ends_with('\n'));
    }

    #[test]
    fn python_keeps_its_structure_and_takes_the_new_width() {
        let code = "  def f(x):\n      if x:\n          return 1\n      return 2\n";
        let out = reindent(code, "python", 4);
        assert_eq!(out, "def f(x):\n    if x:\n        return 1\n    return 2\n");
        // Reindenting again changes nothing.
        assert_eq!(reindent(&out, "python", 4), out);
    }

    #[test]
    fn tabs_and_trailing_spaces_are_cleaned_and_multiline_comments_kept() {
        let code = "fn f() {\n\tlet a = 1;   \n/* keep\n      this */\n}\n";
        let out = reindent(code, "rust", 2);
        assert!(out.contains("\n  let a = 1;\n"), "{out}");
        assert!(out.contains("\n      this */\n"), "{out}");
    }

    #[test]
    fn unbalanced_or_empty_input_does_not_fail() {
        for code in ["", "}}}\n", "((((", "\t\t\n", "x\r\n  y\r\n"] {
            let _ = reindent(code, "javascript", 4);
            let _ = reindent(code, "yaml", 0);
        }
    }
}
