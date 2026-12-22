//! # latex — formulas from docstrings: OpenCV's macros expanded, then LaTeX → Typst math
//!
//! ## What it does
//! Docstrings write formulas in LaTeX. OpenCV's also use macros of its own documentation site
//! (`\vecthreethree`, `\cameramatrix`, `\fork`…) that no math engine knows: [`expand`] replaces
//! them with plain LaTeX. [`to_typst`] then converts the LaTeX to Typst math, the Edu default
//! notation (F7a), when it knows every command; otherwise the caller keeps the LaTeX as text
//! (D-061). [`formula`] does both and returns the Markdown to put in the page.
//!
//! The macro meanings are written here from what the symbols mean in OpenCV's documentation
//! (a camera matrix, distortion coefficients, a two-case definition…), not copied from its files.
//! The conversion itself lives in `edu_math::latex` (shared with the math engine, D-077).

use edu_math::latex::{Unknown, raw_arg, to_typst};

/// OpenCV macros: name, argument count, LaTeX with `#1`…`#9` for the arguments.
const MACROS: &[(&str, usize, &str)] = &[
    ("vecthree", 3, r"\begin{bmatrix} #1 \\ #2 \\ #3 \end{bmatrix}"),
    ("vecthreethree", 9, r"\begin{bmatrix} #1 & #2 & #3 \\ #4 & #5 & #6 \\ #7 & #8 & #9 \end{bmatrix}"),
    ("fourfour", 16, r"\begin{bmatrix} #1 & #2 & #3 & #4 \\ #5 & #6 & #7 & #8 \\ #9 & #A & #B & #C \\ #D & #E & #F & #G \end{bmatrix}"),
    ("matTT", 9, r"\begin{vmatrix} #1 & #2 & #3 \\ #4 & #5 & #6 \\ #7 & #8 & #9 \end{vmatrix}"),
    ("cameramatrix", 1, r"#1 = \begin{bmatrix} f_x & 0 & c_x \\ 0 & f_y & c_y \\ 0 & 0 & 1 \end{bmatrix}"),
    ("distcoeffs", 0, r"(k_1, k_2, p_1, p_2[, k_3[, k_4, k_5, k_6 [, s_1, s_2, s_3, s_4[, \tau_x, \tau_y]]]]) \text{ of 4, 5, 8, 12 or 14 elements}"),
    ("fork", 4, r"\begin{cases} #1 & \text{#2} \\ #3 & \text{#4} \end{cases}"),
    ("forkthree", 6, r"\begin{cases} #1 & \text{#2} \\ #3 & \text{#4} \\ #5 & \text{#6} \end{cases}"),
    ("forkfour", 8, r"\begin{cases} #1 & \text{#2} \\ #3 & \text{#4} \\ #5 & \text{#6} \\ #7 & \text{#8} \end{cases}"),
];

/// Argument markers past 9 (only `fourfour` has more).
const MARKS: &str = "123456789ABCDEFG";

/// `src` with the OpenCV macros replaced by plain LaTeX (nested uses too).
pub fn expand(src: &str) -> String {
    let mut text = src.to_string();
    // Each pass expands the outermost uses; the arguments may hold more macros. Few passes suffice.
    for _ in 0..8 {
        let next = expand_once(&text);
        if next == text {
            break;
        }
        text = next;
    }
    text
}

fn expand_once(src: &str) -> String {
    let chars: Vec<char> = src.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '\\' {
            let name: String = chars[i + 1..].iter().take_while(|c| c.is_ascii_alphabetic()).collect();
            if let Some((_, n, body)) = MACROS.iter().find(|(m, _, _)| *m == name) {
                let mut j = i + 1 + name.len();
                let mut args = Vec::new();
                for _ in 0..*n {
                    match raw_arg(&chars, j) {
                        Some((a, end)) => {
                            args.push(a);
                            j = end;
                        }
                        None => break,
                    }
                }
                if args.len() == *n {
                    let mut body = (*body).to_string();
                    for (k, a) in args.iter().enumerate() {
                        let mark: String = MARKS.chars().nth(k).map(|m| format!("#{m}")).unwrap_or_default();
                        body = body.replace(&mark, a);
                    }
                    out.push(' ');
                    out.push_str(&body);
                    out.push(' ');
                    i = j;
                    continue;
                }
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

/// The Markdown for a formula: Typst math (`$…$`, or a `$$` block when `display`) when every
/// command converts, else the LaTeX as text (a code span, or a `latex` code block). The flag says
/// whether it converted.
pub fn formula(latex: &str, display: bool) -> (String, bool) {
    let latex = expand(latex);
    let latex = latex.trim();
    match to_typst(latex) {
        Ok(t) if display => (format!("\n$$\n{t}\n$$\n"), true),
        Ok(t) => (format!("${t}$"), true),
        Err(Unknown) if display => (format!("\n```latex\n{latex}\n```\n"), false),
        Err(Unknown) => {
            let fence = if latex.contains('`') { "``" } else { "`" };
            (format!("{fence}${latex}${fence}"), false)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opencv_macros_expand_to_plain_latex_and_then_convert() {
        let e = expand(r"\vecthreethree{a}{b}{c}{d}{e}{f}{g}{h}{\alpha}");
        assert!(e.contains(r"\begin{bmatrix}") && e.contains(r"g & h & \alpha") && !e.contains("vecthreethree"), "{e}");
        let t = to_typst(&expand(r"\cameramatrix{A}")).unwrap();
        assert!(t.starts_with("A = mat(delim: \"[\"") && t.contains("f_x, 0, c_x; 0, f_y, c_y"), "{t}");
        let fork = to_typst(&expand(r"\fork{r^2/2}{if \(r < C\)}{C \cdot r}{otherwise}")).unwrap();
        assert!(fork.starts_with("cases(") && fork.contains("\"if \" r < C") && fork.contains("\"otherwise\""), "{fork}");
    }

    #[test]
    fn unknown_commands_stay_latex_text() {
        let (md, ok) = formula(r"\weird{x}", false);
        assert!(!ok && md == r"`$\weird{x}$`", "{md}");
    }
}
