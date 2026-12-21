//! # docstring — Python docstrings in NumPy style, Google style, Sphinx fields or plain text
//!
//! ## What it does
//! [`read`] finds the style from its section markers (`Parameters` over a `----` line for NumPy,
//! `Args:` for Google, `:param x:` for Sphinx), splits the docstring into the summary, the
//! description and the sections, and reads parameter lists into items. [`rst`] turns the
//! reStructuredText inside into Markdown: roles (``` ``code`` ```, `:func:`, `:math:`…), directives
//! (`.. math::`, `.. note::`, `.. code-block::`, `.. versionadded::`…), literal blocks after `::`,
//! doctest examples (`>>>`) as Python code, and images as placeholders.
//!
//! ## Rust concepts used here
//! - Slices of lines (`&[String]`) are passed around instead of copies; `split_at`, `iter().position`
//!   find where a block ends.

use super::{Ctx, Doc, Item, escape_text};

const NUMPY_SECTIONS: &[&str] = &[
    "Parameters",
    "Other Parameters",
    "Returns",
    "Yields",
    "Receives",
    "Raises",
    "Warns",
    "Warnings",
    "See Also",
    "Notes",
    "References",
    "Examples",
    "Attributes",
    "Methods",
];
const GOOGLE_SECTIONS: &[&str] = &[
    "Args",
    "Arguments",
    "Parameters",
    "Keyword Args",
    "Keyword Arguments",
    "Other Parameters",
    "Call arguments",
    "Returns",
    "Return",
    "Yields",
    "Raises",
    "Example",
    "Examples",
    "Note",
    "Notes",
    "Warning",
    "Warnings",
    "Attributes",
    "References",
    "Reference",
    "See Also",
    "Input shape",
    "Output shape",
    "Todo",
];

/// `doc` read into a [`Doc`], with the style found.
pub fn read(doc: &str, ctx: &mut Ctx) -> (Doc, &'static str) {
    let mut lines = clean(doc);
    let mut out = Doc::default();
    // A first line like `name(args) -> result` is the signature (C functions in NumPy and others).
    if lines.first().is_some_and(|l| is_signature(l)) {
        out.signatures.push(lines.remove(0).trim().to_string());
    }
    let numpy = lines.windows(2).any(|w| NUMPY_SECTIONS.contains(&w[0].trim()) && is_rule(&w[1]));
    let google = !numpy && lines.iter().any(|l| google_header(l).is_some());
    let sphinx = !numpy && !google && lines.iter().any(|l| l.trim_start().starts_with(":param") || l.trim_start().starts_with(":return"));
    let style = if numpy {
        "numpy"
    } else if google {
        "google"
    } else if sphinx {
        "sphinx"
    } else {
        "plain"
    };

    let mut sections: Vec<(String, Vec<String>)> = vec![(String::new(), Vec::new())];
    let mut i = 0;
    while i < lines.len() {
        let l = &lines[i];
        if numpy && NUMPY_SECTIONS.contains(&l.trim()) && lines.get(i + 1).is_some_and(|n| is_rule(n)) {
            sections.push((l.trim().to_string(), Vec::new()));
            i += 2;
            continue;
        }
        if google && let Some(title) = google_header(l) {
            sections.push((title.to_string(), Vec::new()));
            i += 1;
            continue;
        }
        if let Some(last) = sections.last_mut() {
            last.1.push(l.clone());
        }
        i += 1;
    }

    for (title, body) in sections {
        let body = dedent(&body);
        match title.as_str() {
            "" if sphinx => preamble_with_fields(&body, &mut out, ctx),
            "" => preamble(&body, &mut out, ctx),
            "Parameters" | "Other Parameters" | "Args" | "Arguments" | "Keyword Args" | "Keyword Arguments" | "Call arguments" => {
                out.params.extend(entries(&body, numpy, false, ctx));
            }
            "Returns" | "Return" | "Yields" | "Receives" => out.returns.extend(entries(&body, numpy, true, ctx)),
            "Raises" | "Warns" => out.raises.extend(entries(&body, numpy, true, ctx)),
            "See Also" => see_also(&body, &mut out),
            "Notes" | "Note" => out.notes.push(rst(&body, ctx).join("\n")),
            "Warning" | "Warnings" => out.notes.push(format!("**Warning:** {}", rst(&body, ctx).join("\n"))),
            "Examples" | "Example" => out.examples.push(rst(&body, ctx).join("\n")),
            "Attributes" | "Methods" => {
                let items = entries(&body, numpy, false, ctx);
                let lines = items.iter().map(|it| format!("- **{}**{} — {}", it.name, kind_text(&it.kind), it.lines.join(" "))).collect();
                out.other.push((title.clone(), lines));
            }
            _ => out.other.push((title.clone(), rst(&body, ctx))),
        }
    }
    (out, style)
}

fn kind_text(kind: &str) -> String {
    if kind.is_empty() { String::new() } else { format!(" (*{kind}*)") }
}

/// Docstring lines without the indentation Python adds after the first line (as `inspect.cleandoc`).
fn clean(doc: &str) -> Vec<String> {
    let mut lines: Vec<&str> = doc.lines().collect();
    let indent = lines.iter().skip(1).filter(|l| !l.trim().is_empty()).map(|l| l.len() - l.trim_start().len()).min().unwrap_or(0);
    let mut out: Vec<String> = Vec::new();
    for (n, l) in lines.drain(..).enumerate() {
        let l = l.replace('\t', "    ");
        out.push(if n == 0 { l.trim().to_string() } else { l.get(indent..).unwrap_or("").trim_end().to_string() });
    }
    while out.first().is_some_and(|l| l.is_empty()) {
        out.remove(0);
    }
    while out.last().is_some_and(String::is_empty) {
        out.pop();
    }
    out
}

fn dedent(lines: &[String]) -> Vec<String> {
    let indent = lines.iter().filter(|l| !l.trim().is_empty()).map(|l| l.len() - l.trim_start().len()).min().unwrap_or(0);
    let mut out: Vec<String> = lines.iter().map(|l| l.get(indent..).unwrap_or("").to_string()).collect();
    while out.first().is_some_and(|l| l.is_empty()) {
        out.remove(0);
    }
    while out.last().is_some_and(String::is_empty) {
        out.pop();
    }
    out
}

fn is_rule(line: &str) -> bool {
    let t = line.trim();
    t.len() >= 3 && t.chars().all(|c| c == '-')
}

fn is_signature(line: &str) -> bool {
    let t = line.trim();
    let name_len = t.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '.').count();
    name_len > 0 && t[name_len..].starts_with('(') && (t.ends_with(')') || t.contains(") ->"))
}

fn google_header(line: &str) -> Option<&'static str> {
    if line.starts_with(' ') {
        return None;
    }
    let t = line.trim().strip_suffix(':')?;
    GOOGLE_SECTIONS.iter().find(|s| **s == t).copied()
}

/// The text before the first section: the first paragraph is the brief, the rest the description.
fn preamble(body: &[String], out: &mut Doc, ctx: &mut Ctx) {
    let end = body.iter().position(|l| l.trim().is_empty()).unwrap_or(body.len());
    let (first, rest) = body.split_at(end);
    // A first "paragraph" that is a directive or a doctest is not a summary.
    if first.first().is_some_and(|l| l.trim_start().starts_with("..") || l.trim_start().starts_with(">>>")) {
        out.description.extend(rst(body, ctx));
        return;
    }
    out.brief.extend(rst(first, ctx));
    out.description.extend(rst(rest, ctx));
}

/// Sphinx style: the description holds `:param x:`, `:type x:`, `:returns:`, `:rtype:`, `:raises E:`.
fn preamble_with_fields(body: &[String], out: &mut Doc, ctx: &mut Ctx) {
    let mut text: Vec<String> = Vec::new();
    let mut fields: Vec<(String, Vec<String>)> = Vec::new();
    for l in body {
        let t = l.trim_start();
        if t.starts_with(':')
            && let Some(end) = t[1..].find(':')
        {
            fields.push((t[1..=end].to_string(), vec![t[end + 2..].trim().to_string()]));
        } else if let Some(last) = fields.last_mut().filter(|_| l.starts_with(' ') || l.trim().is_empty()) {
            last.1.push(l.trim().to_string());
        } else {
            text.push(l.clone());
        }
    }
    preamble(&text, out, ctx);
    for (field, lines) in fields {
        let mut words = field.split_whitespace();
        let role = words.next().unwrap_or_default();
        let rest: Vec<&str> = words.collect();
        let name = rest.last().copied().unwrap_or_default().to_string();
        let kind = if rest.len() > 1 { rest[..rest.len() - 1].join(" ") } else { String::new() };
        let lines = rst(&lines, ctx);
        match role {
            "param" | "parameter" | "arg" | "argument" | "key" | "keyword" => out.params.push(Item { name, kind, lines }),
            "type" => {
                if let Some(p) = out.params.iter_mut().find(|p| p.name == name) {
                    p.kind = lines.join(" ");
                }
            }
            "returns" | "return" => out.returns.push(Item { lines, ..Item::default() }),
            "rtype" => match out.returns.first_mut() {
                Some(r) => r.kind = lines.join(" "),
                None => out.returns.push(Item { kind: lines.join(" "), ..Item::default() }),
            },
            "raises" | "raise" | "except" | "exception" => out.raises.push(Item { name, kind, lines }),
            _ => {}
        }
    }
}

/// The entries of a list section. NumPy: `name : type` then indented text; Google:
/// `name (type): text` then indented text. `free` sections (Returns, Raises) may hold plain text.
fn entries(body: &[String], numpy: bool, free: bool, ctx: &mut Ctx) -> Vec<Item> {
    let mut items: Vec<(Item, Vec<String>)> = Vec::new();
    for l in body {
        if !l.starts_with(' ') && !l.trim().is_empty() {
            let t = l.trim();
            let item = if numpy {
                match t.split_once(" : ").or_else(|| t.strip_suffix(" :").map(|n| (n, ""))) {
                    Some((name, kind)) => Item { name: name.trim().to_string(), kind: kind.trim().to_string(), lines: Vec::new() },
                    // NumPy Returns may give only the type.
                    None if free => Item { kind: t.to_string(), ..Item::default() },
                    None => Item { name: t.to_string(), ..Item::default() },
                }
            } else {
                match google_entry(t) {
                    Some((name, kind, text)) => Item { name, kind, lines: vec![text] },
                    None if items.is_empty() || free => Item { lines: vec![t.to_string()], ..Item::default() },
                    None => {
                        if let Some(last) = items.last_mut() {
                            last.1.push(l.clone());
                        }
                        continue;
                    }
                }
            };
            items.push((item, Vec::new()));
        } else if let Some(last) = items.last_mut() {
            last.1.push(l.clone());
        }
    }
    items
        .into_iter()
        .map(|(mut it, more)| {
            let mut all = it.lines.clone();
            all.extend(dedent(&more));
            it.lines = rst(&all, ctx);
            it.name = it.name.replace('*', "\\*");
            it
        })
        .collect()
}

/// `name (type): text` or `name: text`; `None` when the line is not an entry.
fn google_entry(t: &str) -> Option<(String, String, String)> {
    let (head, text) = t.split_once(": ").or_else(|| t.strip_suffix(':').map(|h| (h, "")))?;
    let (name, kind) = match head.split_once(" (") {
        Some((n, k)) => (n, k.strip_suffix(')')?),
        None => (head, ""),
    };
    let ok = !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || "_*.".contains(c));
    ok.then(|| (name.to_string(), kind.to_string(), text.trim().to_string()))
}

fn see_also(body: &[String], out: &mut Doc) {
    for l in body.iter().filter(|l| !l.starts_with(' ')) {
        let names = l.split_once(" : ").map_or(l.as_str(), |(n, _)| n);
        for n in names.split(',').map(|n| n.trim().trim_start_matches(':').trim_matches('`')) {
            let n = n.rsplit_once(":`").map_or(n, |(_, x)| x).trim_end_matches('`');
            if !n.is_empty() {
                out.see_also.push(format!("`{n}`"));
            }
        }
    }
}

/// reStructuredText lines → Markdown lines (blocks and inline markup).
pub fn rst(lines: &[String], ctx: &mut Ctx) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut para: Vec<String> = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let l = &lines[i];
        let t = l.trim();
        let indent = l.len() - l.trim_start().len();
        // The block of lines indented deeper than `indent` that follows line `i`.
        let block_end = |from: usize| {
            let mut j = from;
            while j < lines.len() && (lines[j].trim().is_empty() || lines[j].len() - lines[j].trim_start().len() > indent) {
                j += 1;
            }
            while j > from && lines[j - 1].trim().is_empty() {
                j -= 1;
            }
            j
        };
        let plain = !(t.starts_with(">>>")
            || t.starts_with("```")
            || t.starts_with(".. ")
            || t.ends_with("::")
            || (!t.is_empty() && t.chars().all(|c| c == '=' || c == ' ')));
        if !plain {
            flush(&mut para, &mut out, ctx);
        }
        if t.starts_with(">>>") {
            let mut j = i;
            while j < lines.len() && !lines[j].trim().is_empty() {
                j += 1;
            }
            out.extend([String::new(), "```python".into()]);
            out.extend(dedent(&lines[i..j]));
            out.extend(["```".into(), String::new()]);
            i = j;
            continue;
        }
        if t.starts_with("```") {
            let close = lines[i + 1..].iter().position(|x| x.trim().starts_with("```")).map_or(lines.len(), |p| i + 1 + p);
            out.extend(dedent(&lines[i..(close + 1).min(lines.len())]));
            i = close + 1;
            continue;
        }
        if let Some(d) = t.strip_prefix(".. ") {
            let (name, arg) = d.split_once("::").map_or((d.trim(), ""), |(n, a)| (n.trim(), a.trim()));
            let end = block_end(i + 1);
            let inner = dedent(&lines[i + 1..end]);
            // Options of the directive (`:caption: x`) come first in its block.
            let inner: Vec<String> = inner.into_iter().skip_while(|x| x.trim_start().starts_with(':')).collect();
            match name {
                "math" => {
                    let tex = if arg.is_empty() { inner.join("\n") } else { arg.to_string() };
                    for f in tex.split("\n\n").filter(|f| !f.trim().is_empty()) {
                        out.extend(ctx.formula(f, true).lines().map(str::to_string));
                    }
                }
                "code-block" | "code" | "sourcecode" | "testcode" | "doctest" => {
                    let lang = if arg.is_empty() { "python" } else { arg };
                    out.extend([String::new(), format!("```{lang}")]);
                    out.extend(inner);
                    out.extend(["```".into(), String::new()]);
                }
                "note" | "hint" | "tip" | "important" | "seealso" => {
                    out.push(String::new());
                    let mut body = vec![arg.to_string()];
                    body.extend(inner);
                    out.extend(rst(&body, ctx).into_iter().filter(|x| !x.is_empty() || true));
                }
                "warning" | "caution" | "danger" | "attention" => {
                    out.extend([String::new(), format!("**Warning:** {}", inline(arg, ctx))]);
                    out.extend(rst(&inner, ctx));
                }
                "versionadded" | "versionchanged" | "deprecated" => {
                    let what = match name {
                        "versionadded" => "New in version",
                        "versionchanged" => "Changed in version",
                        _ => "Deprecated since version",
                    };
                    let (version, rest) = arg.split_once(' ').unwrap_or((arg, ""));
                    let mut text = format!("*{what} {version}.*");
                    let more = [rest.to_string()].into_iter().chain(inner).filter(|x| !x.trim().is_empty()).collect::<Vec<_>>();
                    if !more.is_empty() {
                        text.push(' ');
                        text.push_str(&inline(&more.join(" "), ctx));
                    }
                    out.extend([String::new(), text, String::new()]);
                }
                "image" | "figure" => {
                    let file = arg.rsplit('/').next().unwrap_or(arg);
                    out.extend([String::new(), format!("[figure: {file}]"), String::new()]);
                }
                "plot" => out.extend([String::new(), "*A plot is drawn here in the library's documentation.*".into(), String::new()]),
                _ if name.starts_with('[') => out.push(inline(d, ctx)),
                _ => out.extend(rst(&inner, ctx)),
            }
            i = end;
            continue;
        }
        // A paragraph ending in `::` introduces a literal block.
        if t.ends_with("::") && lines.get(i + 1).is_some_and(|n| n.trim().is_empty()) {
            let start = i + 2;
            let end = block_end(start);
            if end > start {
                let lead = t.trim_end_matches("::").trim_end();
                if !lead.is_empty() {
                    out.push(inline(&format!("{lead}:"), ctx));
                }
                out.extend([String::new(), "```".into()]);
                out.extend(dedent(&lines[start..end]));
                out.extend(["```".into(), String::new()]);
                i = end;
                continue;
            }
        }
        // A simple table (`=====  =====`): kept as preformatted text.
        if !t.is_empty() && t.chars().all(|c| c == '=' || c == ' ') && t.contains("==") {
            let mut j = i + 1;
            let mut rules = 1;
            while j < lines.len() && rules < 3 {
                let x = lines[j].trim();
                if !x.is_empty() && x.chars().all(|c| c == '=' || c == ' ') {
                    rules += 1;
                }
                j += 1;
            }
            out.extend([String::new(), "```".into()]);
            out.extend(lines[i..j].iter().cloned());
            out.extend(["```".into(), String::new()]);
            i = j;
            continue;
        }
        // Plain text: a paragraph (or list item) is gathered first, so markup that the library
        // wrapped across lines (a long `:ref:` role) is still read as one.
        if t.is_empty() {
            flush(&mut para, &mut out, ctx);
            out.push(String::new());
        } else {
            if super::list_item(t) {
                flush(&mut para, &mut out, ctx);
            }
            if para.is_empty() {
                para.push(" ".repeat(indent.min(2)));
            }
            para.push(t.to_string());
        }
        i += 1;
    }
    flush(&mut para, &mut out, ctx);
    out
}

/// The gathered paragraph as one Markdown line (its first entry is the indentation).
fn flush(para: &mut Vec<String>, out: &mut Vec<String>, ctx: &mut Ctx) {
    if para.len() > 1 {
        out.push(format!("{}{}", para[0], inline(&para[1..].join(" "), ctx)));
    }
    para.clear();
}

/// Inline reStructuredText → Markdown: roles, ``literals``, `links <url>`_, `:math:`.
pub fn inline(text: &str, ctx: &mut Ctx) -> String {
    let mut out = String::new();
    let mut rest = text;
    while !rest.is_empty() {
        // ``literal``
        if let Some(r) = rest.strip_prefix("``")
            && let Some(end) = r.find("``")
        {
            out.push_str(&format!("`{}`", &r[..end]));
            rest = &r[end + 2..];
            continue;
        }
        // :role:`text`
        if rest.starts_with(':')
            && let Some(close) = rest[1..].find(":`")
            && rest[1..=close].chars().all(|c| c.is_ascii_alphanumeric() || c == ':' || c == '-')
            && let Some(end) = rest[close + 3..].find('`')
        {
            let role = &rest[1..=close];
            let body = &rest[close + 3..close + 3 + end];
            let shown = body.split_once(" <").map_or(body, |(s, _)| s).trim_start_matches('~');
            out.push_str(&match role.rsplit(':').next().unwrap_or(role) {
                "math" => ctx.formula(body, false),
                "ref" | "doc" | "term" | "numref" => shown.to_string(),
                _ => format!("`{}`", shown.rsplit_once('.').filter(|_| body.starts_with('~')).map_or(shown, |(_, s)| s)),
            });
            rest = &rest[close + 4 + end..];
            continue;
        }
        // `text <url>`_ and `name`_
        if let Some(r) = rest.strip_prefix('`')
            && let Some(end) = r.find("`_")
        {
            let body = &r[..end];
            out.push_str(&match body.split_once(" <").and_then(|(s, u)| u.strip_suffix('>').map(|u| (s, u))) {
                Some((s, u)) => format!("[{s}]({u})"),
                None => body.to_string(),
            });
            rest = r[end + 2..].trim_start_matches('_');
            continue;
        }
        // Single backticks are code in both RST (default role) and Markdown.
        if let Some(r) = rest.strip_prefix('`')
            && let Some(end) = r.find('`')
        {
            out.push_str(&format!("`{}`", &r[..end]));
            rest = &r[end + 1..];
            continue;
        }
        let next = rest[1..].find(['`', ':']).map_or(rest.len(), |p| p + 1);
        out.push_str(&escape_text(&rest[..next]));
        rest = &rest[next..];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc(text: &str) -> (Doc, &'static str) {
        read(text, &mut Ctx::default())
    }

    #[test]
    fn numpy_style_sections_and_entries() {
        let (d, style) = doc(
            "Return evenly spread numbers.\n\n    Longer text that\n    wraps, with ``code`` and :func:`numpy.arange`.\n\n    Parameters\n    ----------\n    start : array_like\n        The first value.\n    num : int, optional\n        How many. Must be\n        non-negative.\n\n    Returns\n    -------\n    ndarray\n        The values.\n\n    See Also\n    --------\n    arange : Similar.\n    logspace, geomspace\n\n    Notes\n    -----\n    The step is :math:`\\frac{b-a}{n}`.\n\n    .. math:: x_i = a + i \\Delta\n\n    Examples\n    --------\n    >>> f(1)\n    array([1])\n",
        );
        assert_eq!(style, "numpy");
        assert_eq!(d.brief, ["Return evenly spread numbers."]);
        assert!(d.description.join(" ").contains("`code`") && d.description.join(" ").contains("`numpy.arange`"));
        assert_eq!(
            d.params.iter().map(|p| (p.name.as_str(), p.kind.as_str())).collect::<Vec<_>>(),
            [("start", "array_like"), ("num", "int, optional")]
        );
        assert_eq!(d.params[1].lines, ["How many. Must be non-negative."]);
        assert_eq!((d.returns[0].name.as_str(), d.returns[0].kind.as_str()), ("", "ndarray"));
        assert_eq!(d.see_also, ["`arange`", "`logspace`", "`geomspace`"]);
        assert!(d.notes[0].contains("$frac(b - a, n)$") && d.notes[0].contains("$$\nx_i = a + i Delta\n$$"), "{}", d.notes[0]);
        assert!(d.examples[0].contains("```python\n>>> f(1)\narray([1])\n```"), "{}", d.examples[0]);
    }

    #[test]
    fn google_style_entries_with_types_and_continuations() {
        let (d, style) = doc(
            "A layer.\n\nArgs:\n    units: Positive integer, the\n        output size.\n    activation (str): Activation.\n\nReturns:\n    A tensor.\n\nExample:\n\n```python\nx = 1\n```\n",
        );
        assert_eq!(style, "google");
        assert_eq!(d.params[0].name, "units");
        assert_eq!(d.params[0].lines, ["Positive integer, the output size."]);
        assert_eq!(d.params[1].kind, "str");
        assert_eq!(d.returns[0].lines, ["A tensor."]);
        assert!(d.examples[0].contains("```python\nx = 1\n```"));
    }

    #[test]
    fn sphinx_fields_become_parameters_with_types() {
        let (d, style) = doc("Open a file.\n\n:param path: Where it is.\n:type path: str\n:returns: The handle.\n:raises OSError: When missing.\n");
        assert_eq!(style, "sphinx");
        assert_eq!((d.params[0].name.as_str(), d.params[0].kind.as_str()), ("path", "str"));
        assert_eq!(d.returns[0].lines, ["The handle."]);
        assert_eq!(d.raises[0].name, "OSError");
    }
}
