//! # doxygen — OpenCV's Python docstrings (Doxygen commands behind a `.` on every line)
//!
//! ## What it does
//! `cv2` docstrings start with one signature line per overload, then the Doxygen comment with
//! every line prefixed by `.` and spaces. [`read`] strips the prefix, takes code blocks and
//! formulas out first (they may span lines), reads the commands line by line (`@brief`, `@param`,
//! `@return`, `@note`, `@sa`, `\par`, `@overload`, `@include`/`\snippet`, `@deprecated`) and turns
//! inline commands into Markdown (`@ref`, `@cite`, `\c`, `@a`, `@b`, `#Enum` names, images).
//! It follows the legacy `cvhelp.py` and fixes what it missed: OpenCV's own LaTeX macros
//! (see [`super::latex`]), formulas across lines, overloads, and lines wrapped by hand.
//!
//! ## Rust concepts used here
//! - Formulas and code are swapped for placeholder characters from Unicode's private-use area
//!   (`\u{E000}n\u{E001}`), which no docstring contains, so the line reader can't break them.

use super::{Ctx, Doc, Item, escape_text};

const OPEN: char = '\u{E000}';
const CLOSE: char = '\u{E001}';

/// Does this docstring use OpenCV's `.`-prefixed Doxygen layout?
pub fn looks_like(doc: &str) -> bool {
    doc.lines().any(|l| l.starts_with('.'))
        && ["@brief", "\\brief", "@param", "@overload", "\\overload", "\\f$", "\\f["].iter().any(|m| doc.contains(m))
}

#[derive(Clone, Copy, PartialEq)]
enum Target {
    Brief,
    Description,
    Param(usize),
    Return(usize),
    Note(usize),
    SeeAlso,
}

/// `doc` read into a [`Doc`].
pub fn read(doc: &str, ctx: &mut Ctx) -> Doc {
    let mut out = Doc::default();
    for (n, (sigs, body)) in blocks(doc).into_iter().enumerate() {
        out.signatures.extend(sigs);
        let mut blocks: Vec<Vec<String>> = Vec::new();
        let body = take_blocks(&body, &mut blocks, ctx);
        let mut part = Doc::default();
        let overload = read_lines(&body, &mut part);
        let expand = |lines: Vec<String>| expand(&lines, &blocks);
        if n > 0 && overload {
            // An overload repeats the main entry: keep only the parameters it adds.
            for mut p in part.params {
                if !out.params.iter().any(|q| q.name == p.name) {
                    p.lines = expand(p.lines);
                    out.params.push(p);
                }
            }
            continue;
        }
        out.brief.extend(expand(part.brief));
        if !out.description.is_empty() && !part.description.is_empty() {
            out.description.push(String::new());
        }
        out.description.extend(expand(part.description));
        for mut p in part.params {
            p.lines = expand(p.lines);
            out.params.push(p);
        }
        for mut r in part.returns {
            r.lines = expand(r.lines);
            out.returns.push(r);
        }
        out.notes.extend(part.notes.into_iter().map(|n| expand(n.lines().map(str::to_string).collect()).join("\n")));
        out.examples.extend(part.examples);
        for s in part.see_also {
            if !out.see_also.contains(&s) {
                out.see_also.push(s);
            }
        }
    }
    out
}

/// The docstring split into overload blocks: signature lines and the body without its prefixes.
fn blocks(doc: &str) -> Vec<(Vec<String>, String)> {
    let mut out: Vec<(Vec<String>, String)> = Vec::new();
    let mut in_body = false;
    for line in doc.lines() {
        if let Some(rest) = line.strip_prefix('.') {
            // `.` and up to three spaces of prefix; deeper indentation belongs to the text.
            let rest = rest.strip_prefix("   ").or_else(|| rest.strip_prefix(' ')).unwrap_or(rest);
            if let Some(last) = out.last_mut() {
                last.1.push_str(rest);
                last.1.push('\n');
            }
            in_body = true;
        } else if !line.trim().is_empty() {
            if in_body || out.is_empty() {
                out.push((Vec::new(), String::new()));
                in_body = false;
            }
            if let Some(last) = out.last_mut() {
                last.0.push(line.trim().to_string());
            }
        }
    }
    for block in &mut out {
        block.1 = undecorate(&block.1);
    }
    out
}

/// Some docstrings keep the ` * ` of the C comment they came from: drop it when most lines have it.
fn undecorate(body: &str) -> String {
    let star = |l: &str| {
        let t = l.trim_start();
        t == "*" || t.starts_with("* ")
    };
    let lines: Vec<&str> = body.lines().filter(|l| !l.trim().is_empty()).collect();
    if lines.len() < 2 || lines.iter().filter(|l| star(l)).count() * 2 < lines.len() {
        return body.to_string();
    }
    body.lines()
        .map(|l| if star(l) { l.trim_start().trim_start_matches('*').strip_prefix(' ').unwrap_or("") } else { l })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Code blocks and formulas replaced by placeholders; their Markdown lines go to `blocks`
/// (display ones) or straight into the text (inline formulas).
fn take_blocks(body: &str, blocks: &mut Vec<Vec<String>>, ctx: &mut Ctx) -> String {
    let mut out = String::new();
    let mut rest = body;
    loop {
        let next = ["@code", "\\code", "\\f[", "\\f{", "\\f$"].iter().filter_map(|m| rest.find(m).map(|i| (i, *m))).min_by_key(|(i, _)| *i);
        let Some((at, mark)) = next else { break };
        out.push_str(&rest[..at]);
        let after = &rest[at + mark.len()..];
        let (lines, used) = match mark {
            "@code" | "\\code" => {
                let (lang, code_start) = match after.strip_prefix("{.") {
                    Some(r) => {
                        let end = r.find('}').unwrap_or(0);
                        (lang_name(&r[..end]), 2 + end + 1)
                    }
                    None => (String::new(), 0),
                };
                let code_part = &after[code_start..];
                let end = ["@endcode", "\\endcode"].iter().filter_map(|m| code_part.find(m)).min().unwrap_or(code_part.len());
                let code = dedent(code_part[..end].trim_matches('\n'));
                let lang = if lang.is_empty() { guess_lang(&code) } else { lang };
                let end_len = if end < code_part.len() { 8 } else { 0 };
                let mut lines = vec![String::new(), format!("```{lang}")];
                lines.extend(code.lines().map(str::to_string));
                lines.push("```".into());
                lines.push(String::new());
                (Some(lines), code_start + end + end_len)
            }
            "\\f$" => {
                let end = after.find("\\f$").unwrap_or(after.len());
                out.push_str(&ctx.formula(&after[..end].replace('\n', " "), false));
                (None, (end + 3).min(after.len()))
            }
            "\\f{" => {
                let env_end = after.find('}').unwrap_or(0);
                let env = &after[..env_end];
                let inner_start = after[env_end..].find('{').map_or(env_end, |i| env_end + i + 1);
                let end = after[inner_start..].find("\\f}").map_or(after.len(), |i| inner_start + i);
                let tex = format!("\\begin{{{env}}}{}\\end{{{env}}}", &after[inner_start..end]);
                (Some(md_lines(&ctx.formula(&tex, true))), (end + 3).min(after.len()))
            }
            _ => {
                let end = after.find("\\f]").unwrap_or(after.len());
                (Some(md_lines(&ctx.formula(&after[..end], true))), (end + 3).min(after.len()))
            }
        };
        if let Some(lines) = lines {
            out.push_str(&format!("\n{OPEN}{}{CLOSE}\n", blocks.len()));
            blocks.push(lines);
        }
        rest = &after[used..];
    }
    out.push_str(rest);
    out
}

fn md_lines(md: &str) -> Vec<String> {
    md.lines().map(str::to_string).collect()
}

fn lang_name(ext: &str) -> String {
    match ext {
        "py" | "python" => "python".into(),
        "cpp" | "cxx" | "hpp" | "c++" => "cpp".into(),
        "java" => "java".into(),
        "sh" | "bash" => "bash".into(),
        other => other.to_string(),
    }
}

/// OpenCV's examples are often C++ even in the Python docs.
fn guess_lang(code: &str) -> String {
    let cpp = ["cv::", "std::", "//", "#include", "->", "int ", "void "].iter().any(|m| code.contains(m))
        || code.lines().any(|l| l.trim_end().ends_with(';'));
    if cpp { "cpp".into() } else { "python".into() }
}

fn dedent(code: &str) -> String {
    let indent = code.lines().filter(|l| !l.trim().is_empty()).map(|l| l.len() - l.trim_start().len()).min().unwrap_or(0);
    code.lines().map(|l| l.get(indent..).unwrap_or("").trim_end()).collect::<Vec<_>>().join("\n")
}

/// Placeholders on their own line become the block's lines.
fn expand(lines: &[String], blocks: &[Vec<String>]) -> Vec<String> {
    let mut out = Vec::new();
    for l in lines {
        let t = l.trim();
        if let Some(n) = t.strip_prefix(OPEN).and_then(|r| r.strip_suffix(CLOSE)).and_then(|n| n.parse::<usize>().ok())
            && let Some(b) = blocks.get(n)
        {
            out.extend(b.iter().cloned());
        } else {
            out.push(l.clone());
        }
    }
    out
}

/// The commands read line by line into `doc`. Returns whether the block is an `@overload`.
fn read_lines(body: &str, doc: &mut Doc) -> bool {
    let mut target = Target::Description;
    let mut overload = false;
    for line in body.lines() {
        let t = line.trim();
        let (cmd, rest) = command(t);
        match cmd {
            "brief" | "short" => {
                target = Target::Brief;
                doc.brief.push(inline(rest));
            }
            "details" => {
                target = Target::Description;
                doc.description.push(inline(rest));
            }
            "param" | "tparam" => {
                let rest = rest.strip_prefix('[').and_then(|r| r.split_once(']')).map_or(rest, |(_, r)| r).trim_start();
                let (name, text) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
                doc.params.push(Item { name: name.to_string(), kind: String::new(), lines: vec![inline(text.trim())] });
                target = Target::Param(doc.params.len() - 1);
            }
            "return" | "returns" | "retval" => {
                doc.returns.push(Item { lines: vec![inline(rest)], ..Item::default() });
                target = Target::Return(doc.returns.len() - 1);
            }
            "note" | "remark" | "warning" | "attention" => {
                let label = if cmd == "warning" || cmd == "attention" { "**Warning:** " } else { "" };
                doc.notes.push(format!("{label}{}", inline(rest)));
                target = Target::Note(doc.notes.len() - 1);
            }
            "deprecated" => {
                doc.notes.push(format!("**Deprecated:** {}", inline(rest)));
                target = Target::Note(doc.notes.len() - 1);
            }
            "sa" | "see" => {
                see_also(rest, doc);
                target = Target::SeeAlso;
            }
            "overload" => overload = true,
            "par" => {
                doc.description.extend([String::new(), format!("**{}**", inline(rest).trim_end_matches(':')), String::new()]);
                target = Target::Description;
            }
            "include" | "snippet" | "example" | "includelineno" => {
                let what = rest.split_whitespace().collect::<Vec<_>>();
                let file = what.first().copied().unwrap_or_default();
                let part = what.get(1).map(|p| format!(" ({p})")).unwrap_or_default();
                doc.examples.push(format!("*Example `{file}`{part} is in the library's sources, not in its docstring.*"));
            }
            "image" => {
                let file = rest.split_whitespace().nth(1).or_else(|| rest.split_whitespace().next()).unwrap_or_default();
                push(doc, target, format!("[figure: {file}]"));
            }
            "anchor" | "todo" | "internal" | "ingroup" | "addtogroup" | "defgroup" | "cond" | "endcond" | "endinternal" => {}
            _ if t.is_empty() || t == "*" => {
                if matches!(target, Target::Brief | Target::Param(_) | Target::Return(_) | Target::Note(_) | Target::SeeAlso) {
                    target = Target::Description;
                }
                doc.description.push(String::new());
            }
            _ if target == Target::SeeAlso => see_also(t, doc),
            _ => {
                // Keep relative indentation only for list continuation; reflow joins the rest.
                push(doc, target, inline(t));
            }
        }
    }
    overload
}

fn push(doc: &mut Doc, target: Target, line: String) {
    match target {
        Target::Brief => doc.brief.push(line),
        Target::Description | Target::SeeAlso => doc.description.push(line),
        Target::Param(i) => {
            if let Some(p) = doc.params.get_mut(i) {
                p.lines.push(line);
            }
        }
        Target::Return(i) => {
            if let Some(r) = doc.returns.get_mut(i) {
                r.lines.push(line);
            }
        }
        Target::Note(i) => {
            if let Some(n) = doc.notes.get_mut(i) {
                n.push('\n');
                n.push_str(&line);
            }
        }
    }
}

fn see_also(text: &str, doc: &mut Doc) {
    for name in text.split([',', ' ']).map(|n| n.trim().trim_start_matches('#').trim_end_matches(['.', ';'])) {
        if name.is_empty() || name == "@ref" || name == "\\ref" {
            continue;
        }
        let name = format!("`{}`", name.trim_end_matches("()"));
        if !doc.see_also.contains(&name) {
            doc.see_also.push(name);
        }
    }
}

/// A line starting with a Doxygen command: its name (without `@` or `\`) and the rest.
fn command(t: &str) -> (&str, &str) {
    let Some(body) = t.strip_prefix('@').or_else(|| t.strip_prefix('\\')) else { return ("", t) };
    let len = body.chars().take_while(char::is_ascii_alphabetic).count();
    let name = &body[..len];
    const LINE_COMMANDS: &[&str] = &[
        "brief",
        "short",
        "details",
        "param",
        "tparam",
        "return",
        "returns",
        "retval",
        "note",
        "remark",
        "warning",
        "attention",
        "deprecated",
        "sa",
        "see",
        "overload",
        "par",
        "include",
        "snippet",
        "example",
        "includelineno",
        "image",
        "anchor",
        "todo",
        "internal",
        "ingroup",
        "addtogroup",
        "defgroup",
        "cond",
        "endcond",
        "endinternal",
    ];
    if LINE_COMMANDS.contains(&name) && body[len..].chars().next().is_none_or(|c| c.is_whitespace() || c == '[') {
        (name, body[len..].trim())
    } else {
        ("", t)
    }
}

/// Inline Doxygen commands and Markdown hazards in one line of text.
fn inline(text: &str) -> String {
    // Doxygen escapes (`\<`, `\>`, `\&`…) are the characters themselves.
    let mut plain = text.to_string();
    for e in ["<", ">", "&", "%", "#", "$", "@"] {
        plain = plain.replace(&format!("\\{e}"), e);
    }
    let text = images(&escape_text(&plain));
    let words: Vec<&str> = text.split(' ').collect();
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    while i < words.len() {
        // Opening punctuation before a command, as in `(@ref Rodrigues)`, is kept in front of it.
        let lead = words[i].len() - words[i].trim_start_matches(['(', '[', '"']).len();
        let (pre, w) = words[i].split_at(lead);
        let next = words.get(i + 1).copied();
        let cmd = w.strip_prefix('@').or_else(|| w.strip_prefix('\\')).unwrap_or("");
        if !cmd.is_empty() && next.is_some() && ["ref", "cite", "c", "p", "a", "e", "em", "b", "sa", "see"].contains(&cmd) {
            out.push(pre.to_string());
        }
        match (cmd, next) {
            ("sa" | "see", Some(target)) => {
                out.push(format!("see {}", code_word(target)));
                i += 2;
                continue;
            }
            ("ref", Some(target)) => {
                // `@ref name "shown text"` or `@ref name`.
                let quoted = words.get(i + 2).filter(|q| q.starts_with('"'));
                if let Some(q) = quoted {
                    let mut shown = q.trim_start_matches('"').to_string();
                    let mut j = i + 2;
                    while !words[j].trim_end_matches(|c: char| ".,;:)".contains(c)).ends_with('"') && j + 1 < words.len() {
                        j += 1;
                        shown.push(' ');
                        shown.push_str(words[j]);
                    }
                    let tail: String = shown.chars().rev().take_while(|c| ".,;:)".contains(*c)).collect::<Vec<_>>().into_iter().rev().collect();
                    let shown = shown[..shown.len() - tail.len()].trim_end_matches('"');
                    out.push(format!("{shown}{tail}"));
                    i = j + 1;
                } else {
                    out.push(code_word(target));
                    i += 2;
                }
                continue;
            }
            ("cite", Some(key)) => {
                let (k, tail) = split_tail(key);
                out.push(format!("[{k}]{tail}"));
                i += 2;
                continue;
            }
            ("c" | "p", Some(word)) => {
                out.push(code_word(word));
                i += 2;
                continue;
            }
            ("a" | "e" | "em", Some(word)) => {
                let (k, tail) = split_tail(word);
                out.push(format!("*{k}*{tail}"));
                i += 2;
                continue;
            }
            ("b", Some(word)) => {
                let (k, tail) = split_tail(word);
                out.push(format!("**{k}**{tail}"));
                i += 2;
                continue;
            }
            _ => {}
        }
        out.push(format!("{pre}{}", enum_ref(w)));
        i += 1;
    }
    // A lead pushed before a command is glued to what follows it.
    let mut text = String::new();
    for (n, piece) in out.iter().enumerate() {
        text.push_str(piece);
        let glue = matches!(piece.as_str(), "(" | "[" | "\"" | "((" | "") && n + 1 < out.len();
        if !glue && n + 1 < out.len() {
            text.push(' ');
        }
    }
    text
}

/// A word with trailing punctuation split off.
fn split_tail(word: &str) -> (&str, &str) {
    let cut = word.trim_end_matches(|c: char| ".,;:)".contains(c)).len();
    word.split_at(cut)
}

fn code_word(word: &str) -> String {
    let (w, tail) = split_tail(word);
    format!("`{}`{tail}", w.trim_start_matches('#'))
}

/// `#NAME` (an enum value or a function OpenCV links to) becomes code.
fn enum_ref(word: &str) -> String {
    let lead = word.len() - word.trim_start_matches(['(', '[']).len();
    let (pre, rest) = word.split_at(lead);
    match rest.strip_prefix('#') {
        Some(name) if name.chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_') => {
            let (n, tail) = split_tail(name);
            format!("{pre}`{n}`{tail}")
        }
        _ => word.to_string(),
    }
}

/// `![alt](file)` → a placeholder until images can be stored in the deck (Phase 4b).
fn images(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = rest.find("![") {
        let found = rest[start..].find("](").map(|m| start + m).and_then(|mid| rest[mid..].find(')').map(|e| (mid, mid + e)));
        let Some((mid, end)) = found else { break };
        let alt = &rest[start + 2..mid];
        let file = rest[mid + 2..end].rsplit('/').next().unwrap_or_default();
        out.push_str(&rest[..start]);
        out.push_str(&format!("[figure: {}]", if alt.is_empty() { file } else { alt }));
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    // Written for these tests in the layout of OpenCV's Python docstrings; not OpenCV text.
    const DOC: &str = "blurIt(src, k[, dst]) -> dst\n.   @brief Blurs an image\n.   with a box.\n.   \n.   ![The box kernel](pics/box.png)\n.   The kernel is\n.   \\f[K = \\vecthree{1}{2}{1}\\f]\n.   and the value \\f$\\alpha\n.   \\cdot x\\f$ is used (@ref Rodrigues). With std::vector\\<int\\> or <https://x.org>. See #BORDER_REFLECT and @ref filters \"the filters\".\n.   \n.   \\par Example\n.   @code{.py}\n.   y = blurIt(x, 3)\n.   @endcode\n.   @param src input image, see @cite Smith99.\n.   it may be \\c uint8.\n.   @param k kernel size.\n.   @sa medianBlur, GaussianBlur\n\n\n\nblurIt(src, k, extra) -> dst\n.   @overload\n.   @param src input.\n.   @param extra one more.\n";

    #[test]
    fn a_doxygen_docstring_becomes_sections_with_formulas_code_and_overloads() {
        let mut ctx = Ctx::default();
        let doc = read(DOC, &mut ctx);
        assert_eq!(doc.signatures.len(), 2);
        assert_eq!(doc.brief, ["Blurs an image", "with a box."]);
        let names: Vec<&str> = doc.params.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["src", "k", "extra"], "the overload adds only its new parameter");
        assert!(doc.params[0].lines.join(" ").contains("[Smith99]") && doc.params[0].lines.join(" ").contains("`uint8`"));
        let text = doc.description.join("\n");
        assert!(text.contains("$$\nK = mat(") && text.contains("$alpha dot.op x$"), "{text}");
        assert!(
            text.contains("std::vector\\<int>")
                && text.contains("<https://x.org>")
                && text.contains("is used (`Rodrigues`).")
                && text.contains("`BORDER_REFLECT`")
                && text.contains("the filters.")
                && text.contains("**Example**"),
            "{text}"
        );
        assert!(text.contains("```python\ny = blurIt(x, 3)\n```") && text.contains("[figure: The box kernel]"), "{text}");
        assert_eq!(doc.see_also, ["`medianBlur`", "`GaussianBlur`"]);
        assert_eq!((ctx.converted, ctx.kept), (2, 0));
    }

    #[test]
    fn the_stars_of_a_c_comment_are_dropped() {
        let doc = read("f(x) -> y\n.   @brief Fits.\n.    *\n.    * Minimises a sum\n.    * - L1\n", &mut Ctx::default());
        assert_eq!(doc.description.join("|"), "|Minimises a sum|- L1");
    }
}
