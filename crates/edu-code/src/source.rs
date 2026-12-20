//! # source — the part of a source file a code block shows (F2, FORMATS.md §1–§2)
//!
//! ## What it does
//! A file-backed code block names a file and a [`Select`]ion: the whole file, a **named region**
//! (marker comments, as in VS Code, a generic form and Asciidoctor), a **Python symbol** (a `def` or
//! `class` by name, `Class.method` for a method) or a range of lines. [`extract`] returns that text
//! as the slide shows it: marker lines removed, and for a region, symbol or line range the
//! indentation the lines share removed too. [`replace`] is the way back (write-back, P2.5): it puts
//! a block's code in place of that part, indented and with line endings as the file has them. It
//! works on text only; reading and writing the file is the command's job, so this module also runs
//! in the web build.
//!
//! ## Libraries used and why
//! `serde`, for [`Select`] as it is stored in the payload.
//!
//! ## Rust concepts used here
//! - `#[serde(untagged)]` reads an enum from whichever shape the JSON has (`{"region": …}`,
//!   `{"lines": […]}`, `{}`), trying the variants in order.
//! - `str::split_inclusive('\n')` keeps each line's own ending, so the text comes back with the
//!   file's line endings unchanged.
//!
//! ## Upstream touch points
//! None.

use edu_core::Error;
use serde::{Deserialize, Serialize};

/// Which part of a file a block shows.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Select {
    /// A named region: the lines between its start and end markers.
    Region { region: String },
    /// A Python `def` or `class` (dotted for a method), with its decorators.
    Symbol { symbol: String },
    /// Lines `[first, last]` of the file, from 1, inclusive.
    Lines { lines: [usize; 2] },
    /// The whole file (`{}`).
    Whole {},
}

impl Default for Select {
    fn default() -> Self {
        Select::Whole {}
    }
}

impl Select {
    /// A short description for the pane and errors: `region gauss`, `lines 3–9`.
    pub fn describe(&self) -> String {
        match self {
            Select::Region { region } => format!("region {region}"),
            Select::Symbol { symbol } => format!("symbol {symbol}"),
            Select::Lines { lines: [a, b] } => format!("lines {a}–{b}"),
            Select::Whole {} => "the whole file".into(),
        }
    }
}

/// The text `select` picks out of `file`.
pub fn extract(file: &str, select: &Select) -> Result<String, Error> {
    let lines: Vec<&str> = file.split_inclusive('\n').collect();
    let picked = match select {
        Select::Whole {} => return Ok(without_markers(&lines).concat()),
        Select::Lines { lines: [a, b] } => {
            if *a == 0 || a > b || *a > lines.len() {
                return Err(Error::Invalid(format!("lines {a}–{b} are not in the file ({} lines)", lines.len())));
            }
            without_markers(&lines[a - 1..(*b).min(lines.len())])
        }
        Select::Region { region } => region_lines(&lines, region)?,
        Select::Symbol { symbol } => symbol_lines(&lines, symbol)?,
    };
    Ok(dedent(&picked))
}

/// `file` with the part `select` picks replaced by `code` (as [`extract`] returns it): the shared
/// indentation of that part is put back on every non-blank line, and the file's line endings
/// (`\r\n` or `\n`) are used. Refused when the part can't be written back as one piece: a region
/// that appears more than once, or a part with region markers inside (they would be lost).
pub fn replace(file: &str, select: &Select, code: &str) -> Result<String, Error> {
    let lines: Vec<&str> = file.split_inclusive('\n').collect();
    let (a, b) = span(&lines, select)?;
    let indent = if matches!(select, Select::Whole {}) { "" } else { common_indent(&lines[a..b]) };
    let eol = if file.contains("\r\n") { "\r\n" } else { "\n" };
    // A last line without an ending stays without one.
    let open_end = b == lines.len() && b > a && !file.ends_with('\n');
    let body: Vec<&str> = code.lines().collect();
    let mut out: String = lines[..a].concat();
    for (i, line) in body.iter().enumerate() {
        if !blank(line) {
            out.push_str(indent);
            out.push_str(line);
        }
        if i + 1 < body.len() || !open_end {
            out.push_str(eol);
        }
    }
    out.push_str(&lines[b..].concat());
    Ok(out)
}

/// The lines `[start, end)` that `select` stands for in a write-back.
fn span(lines: &[&str], select: &Select) -> Result<(usize, usize), Error> {
    let (a, b) = match select {
        Select::Whole {} => (0, lines.len()),
        Select::Lines { lines: [a, b] } => {
            if *a == 0 || a > b || *a > lines.len() {
                return Err(Error::Invalid(format!("lines {a}–{b} are not in the file ({} lines)", lines.len())));
            }
            (a - 1, (*b).min(lines.len()))
        }
        Select::Region { region } => region_span(lines, region)?,
        Select::Symbol { symbol } => symbol_span(lines, symbol)?,
    };
    if lines[a..b].iter().any(|l| marker(l).is_some()) {
        return Err(Error::Invalid(format!("{} has region markers inside, which writing it back would remove", select.describe())));
    }
    Ok((a, b))
}

/// The lines between the start and end markers of the one region `name`.
fn region_span(lines: &[&str], name: &str) -> Result<(usize, usize), Error> {
    let mut open: Vec<(String, usize)> = Vec::new();
    let mut found = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let closed = match marker(line) {
            Some(Marker::Start(n)) => {
                open.push((n, i));
                None
            }
            Some(Marker::End(None)) => open.pop(),
            Some(Marker::End(Some(n))) => open.iter().rposition(|(o, _)| *o == n).map(|at| open.remove(at)),
            None => None,
        };
        if let Some((_, start)) = closed.filter(|(n, _)| n == name) {
            found.push((start + 1, i));
        }
    }
    match found[..] {
        [one] => Ok(one),
        // Not there, or never closed: `region_lines` says which.
        [] => Err(region_lines(lines, name).err().unwrap_or_else(|| Error::Invalid(format!("region `{name}` has no end marker")))),
        _ => Err(Error::Invalid(format!("region `{name}` appears {} times; only a single region can be written back", found.len()))),
    }
}

/// Every region name in `file`, in order of first appearance.
pub fn regions(file: &str) -> Vec<String> {
    let mut names = Vec::new();
    for line in file.lines() {
        if let Some(Marker::Start(name)) = marker(line)
            && !names.contains(&name)
        {
            names.push(name);
        }
    }
    names
}

// ---- Region markers --------------------------------------------------------------------------

#[derive(Debug, PartialEq)]
enum Marker {
    Start(String),
    /// An end marker; `None` closes the innermost open region.
    End(Option<String>),
}

/// Comment openers a marker may follow; longer ones first.
const COMMENTS: [&str; 10] = ["<!--", "//", "/*", "--", "#", ";", "%", "'", "!", "REM "];

/// The region marker on `line`, if it is one.
fn marker(line: &str) -> Option<Marker> {
    let raw = line.trim();
    // VS Code's own form: `#region name` is itself the comment in Python, C#, PowerShell…
    if let Some(m) = vs_code(raw) {
        return Some(m);
    }
    let body = COMMENTS.iter().find_map(|c| raw.strip_prefix(c))?;
    let body = body.trim().trim_end_matches("-->").trim_end_matches("*/").trim();
    if let Some(m) = vs_code(body) {
        return Some(m);
    }
    if let Some(name) = body.strip_prefix("region:") {
        return named(name).map(Marker::Start);
    }
    if body == "endregion" || body.starts_with("endregion ") || body.starts_with("endregion:") {
        return Some(Marker::End(None));
    }
    if let Some(name) = body.strip_prefix("tag::").and_then(|r| r.strip_suffix("[]")) {
        return named(name).map(Marker::Start);
    }
    if let Some(name) = body.strip_prefix("end::").and_then(|r| r.strip_suffix("[]")) {
        return named(name).map(|n| Marker::End(Some(n)));
    }
    None
}

fn vs_code(text: &str) -> Option<Marker> {
    if let Some(rest) = text.strip_prefix("#endregion") {
        return (rest.is_empty() || rest.starts_with(char::is_whitespace)).then_some(Marker::End(None));
    }
    let rest = text.strip_prefix("#region")?;
    if !rest.starts_with(char::is_whitespace) {
        return None;
    }
    named(rest).map(Marker::Start)
}

/// A region name: one word of letters, digits, `_`, `-` or `.`.
fn named(text: &str) -> Option<String> {
    let name = text.trim();
    let ok = !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '.'));
    ok.then(|| name.to_string())
}

fn without_markers<'a>(lines: &[&'a str]) -> Vec<&'a str> {
    lines.iter().copied().filter(|l| marker(l).is_none()).collect()
}

/// The lines of every occurrence of region `name`, markers left out.
fn region_lines<'a>(lines: &[&'a str], name: &str) -> Result<Vec<&'a str>, Error> {
    let mut open: Vec<String> = Vec::new();
    let mut found = false;
    let mut out = Vec::new();
    for line in lines {
        match marker(line) {
            Some(Marker::Start(n)) => {
                found |= n == name;
                open.push(n);
            }
            Some(Marker::End(None)) => {
                open.pop();
            }
            Some(Marker::End(Some(n))) => {
                if let Some(at) = open.iter().rposition(|o| *o == n) {
                    open.remove(at);
                }
            }
            None if open.iter().any(|o| o == name) => out.push(*line),
            None => {}
        }
    }
    if !found {
        let known = regions(&lines.concat());
        let hint = if known.is_empty() { "the file has no regions".to_string() } else { format!("regions: {}", known.join(", ")) };
        return Err(Error::Invalid(format!("no region `{name}` ({hint})")));
    }
    if open.iter().any(|o| o == name) {
        return Err(Error::Invalid(format!("region `{name}` has no end marker")));
    }
    Ok(out)
}

// ---- Python symbols --------------------------------------------------------------------------

/// What a line starts inside of, found by reading the file from the top.
#[derive(Clone, Copy, Default)]
struct Context {
    /// Inside a triple-quoted string (its quote character).
    string: Option<char>,
    /// Open brackets: the line continues a statement.
    depth: usize,
}

/// The context at the start of every line.
fn contexts(lines: &[&str]) -> Vec<Context> {
    let mut at = Context::default();
    let mut out = Vec::with_capacity(lines.len());
    for line in lines {
        out.push(at);
        let chars: Vec<char> = line.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            let c = chars[i];
            let triple = |q: char| chars.get(i..i + 3).is_some_and(|s| s.iter().all(|x| *x == q));
            match at.string {
                Some(q) => {
                    if c == '\\' {
                        i += 1;
                    } else if triple(q) {
                        at.string = None;
                        i += 2;
                    }
                }
                None => match c {
                    '#' => break,
                    '"' | '\'' if triple(c) => {
                        at.string = Some(c);
                        i += 2;
                    }
                    '"' | '\'' => {
                        // A one-line string: skip to its closing quote.
                        i += 1;
                        while i < chars.len() && chars[i] != c && chars[i] != '\n' {
                            i += if chars[i] == '\\' { 2 } else { 1 };
                        }
                    }
                    '(' | '[' | '{' => at.depth += 1,
                    ')' | ']' | '}' => at.depth = at.depth.saturating_sub(1),
                    _ => {}
                },
            }
            i += 1;
        }
    }
    out
}

fn indent(line: &str) -> usize {
    line.chars().take_while(|c| *c == ' ' || *c == '\t').map(|c| if c == '\t' { 8 } else { 1 }).sum()
}

fn blank(line: &str) -> bool {
    line.trim().is_empty()
}

fn comment(line: &str) -> bool {
    line.trim_start().starts_with('#')
}

/// Does `line` define `name` (`def`, `async def`, `class`)?
fn defines(line: &str, name: &str) -> bool {
    let code = line.trim_start();
    let code = code.strip_prefix("async ").map_or(code, str::trim_start);
    ["def ", "class "].iter().any(|k| {
        code.strip_prefix(k)
            .and_then(|rest| rest.trim_start().strip_prefix(name))
            .is_some_and(|after| after.starts_with(['(', ':']) || after.starts_with(char::is_whitespace))
    })
}

/// Where the block starting at `start` (a `def`/`class` line) ends, exclusive.
fn block_end(lines: &[&str], cx: &[Context], start: usize) -> usize {
    let own = indent(lines[start]);
    let mut end = start + 1;
    let mut last = start;
    while end < lines.len() {
        let (line, c) = (lines[end], cx[end]);
        let structural = c.string.is_none() && c.depth == 0 && !blank(line) && !comment(line);
        if structural && indent(line) <= own {
            break;
        }
        if structural || c.string.is_some() || c.depth > 0 || indent(line) > own {
            last = end;
        }
        end += 1;
    }
    // Trailing blank lines and comments at the block's own level belong to what follows.
    last + 1
}

/// The lines of Python symbol `path` (`name` or `Class.method`), with its decorators.
fn symbol_lines<'a>(lines: &[&'a str], path: &str) -> Result<Vec<&'a str>, Error> {
    symbol_span(lines, path).map(|(a, b)| lines[a..b].to_vec())
}

/// Where symbol `path` is: lines `[first, end)`, decorators included.
fn symbol_span(lines: &[&str], path: &str) -> Result<(usize, usize), Error> {
    let cx = contexts(lines);
    let missing = || Error::Invalid(format!("no `def` or `class` named `{path}`"));
    let (mut from, mut to) = (0, lines.len());
    let mut start = None;
    for part in path.split('.') {
        let found = (from..to).find(|&i| cx[i].string.is_none() && cx[i].depth == 0 && defines(lines[i], part)).ok_or_else(missing)?;
        let end = block_end(lines, &cx, found);
        start = Some(found);
        (from, to) = (found + 1, end);
    }
    let start = start.ok_or_else(missing)?;
    let own = indent(lines[start]);
    let mut first = start;
    while first > 0 && cx[first - 1].string.is_none() && lines[first - 1].trim_start().starts_with('@') && indent(lines[first - 1]) == own {
        first -= 1;
    }
    Ok((first, to))
}

// ---- Indentation -----------------------------------------------------------------------------

/// The leading whitespace every non-blank line shares.
fn common_indent<'a>(lines: &[&'a str]) -> &'a str {
    let common = lines.iter().filter(|l| !blank(l)).map(|l| &l[..l.len() - l.trim_start().len()]).reduce(|a, b| {
        let n = a.chars().zip(b.chars()).take_while(|(x, y)| x == y).count();
        &a[..a.char_indices().nth(n).map_or(a.len(), |(i, _)| i)]
    });
    common.unwrap_or("")
}

/// The lines joined, with the leading whitespace every non-blank line shares removed.
fn dedent(lines: &[&str]) -> String {
    let cut = common_indent(lines).len();
    lines.iter().map(|l| if blank(l) { l.trim_start_matches([' ', '\t']) } else { &l[cut..] }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn region(r: &str) -> Select {
        Select::Region { region: r.into() }
    }

    fn symbol(s: &str) -> Select {
        Select::Symbol { symbol: s.into() }
    }

    const MIXED: &str = "\
import cv2

# region: load
img = cv2.imread('a.png')
#region blur
blur = cv2.GaussianBlur(img, (5, 5), 0)
#endregion
# endregion

def run():
    // tag::inner[]
    x = 1
    // end::inner[]
";

    #[test]
    fn the_three_marker_styles_select_their_lines_and_markers_never_show() {
        assert_eq!(extract(MIXED, &region("blur")).unwrap(), "blur = cv2.GaussianBlur(img, (5, 5), 0)\n");
        assert_eq!(extract(MIXED, &region("load")).unwrap(), "img = cv2.imread('a.png')\nblur = cv2.GaussianBlur(img, (5, 5), 0)\n");
        assert_eq!(extract(MIXED, &region("inner")).unwrap(), "x = 1\n", "indentation removed");
        let whole = extract(MIXED, &Select::Whole {}).unwrap();
        assert!(!whole.contains("region") && !whole.contains("tag::") && whole.contains("def run():"));
        assert_eq!(regions(MIXED), ["load", "blur", "inner"]);
    }

    #[test]
    fn c_style_and_markup_markers_and_repeated_tags() {
        let c =
            "// #region setup\nint a = 0;\n// #endregion\n/* tag::t[] */\nint b;\n/* end::t[] */\nint c;\n/* tag::t[] */\nint d;\n/* end::t[] */\n";
        assert_eq!(extract(c, &region("setup")).unwrap(), "int a = 0;\n");
        assert_eq!(extract(c, &region("t")).unwrap(), "int b;\nint d;\n", "occurrences are joined");
        let html = "<!-- tag::nav[] -->\n<nav></nav>\n<!-- end::nav[] -->\n";
        assert_eq!(extract(html, &region("nav")).unwrap(), "<nav></nav>\n");
    }

    #[test]
    fn ordinary_comments_are_not_markers() {
        let text = "# region of interest is computed here\n# the endregion word\nx = 1\n";
        assert!(regions(text).is_empty());
        assert_eq!(extract(text, &Select::Whole {}).unwrap(), text);
    }

    #[test]
    fn missing_and_unterminated_regions_are_errors_that_name_the_known_ones() {
        let Err(Error::Invalid(msg)) = extract(MIXED, &region("nope")) else { panic!() };
        assert!(msg.contains("load") && msg.contains("blur"), "{msg}");
        assert!(extract("#region a\nx\n", &region("a")).is_err());
    }

    const PY: &str = r#"import functools


@functools.cache
@staticmethod
def fib(n):
    """Fibonacci.

def not_a_def(): this is inside the docstring
"""
    if n < 2:
        return n
# a comment at column 0 inside the body
    return fib(n - 1) + fib(n - 2)

# about the next class
class Shape:
    def area(
        self,
    ):
        return 0

    async def draw(self):
        pass


def after():
    pass
"#;

    #[test]
    fn a_python_function_comes_with_its_decorators_docstring_and_inner_comments() {
        let f = extract(PY, &symbol("fib")).unwrap();
        assert!(f.starts_with("@functools.cache\n@staticmethod\ndef fib(n):"), "{f}");
        assert!(f.contains("not_a_def") && f.contains("a comment at column 0"));
        assert!(f.trim_end().ends_with("return fib(n - 1) + fib(n - 2)"), "{f}");
        assert!(!f.contains("about the next class"), "a trailing comment belongs to what follows");
    }

    #[test]
    fn methods_are_reached_by_dotted_names_and_dedented() {
        assert_eq!(extract(PY, &symbol("Shape.area")).unwrap(), "def area(\n    self,\n):\n    return 0\n");
        assert_eq!(extract(PY, &symbol("Shape.draw")).unwrap(), "async def draw(self):\n    pass\n");
        let class = extract(PY, &symbol("Shape")).unwrap();
        assert!(class.starts_with("class Shape:") && class.contains("async def draw") && !class.contains("after"));
        assert!(extract(PY, &symbol("not_a_def")).is_err(), "names inside strings don't count");
        assert!(extract(PY, &symbol("Shape.missing")).is_err());
        assert!(extract(PY, &symbol("after.area")).is_err(), "a method is looked up inside its class only");
    }

    #[test]
    fn line_ranges_are_checked_and_clamped_at_the_end() {
        let text = "a\n  b\n  c\nd\n";
        assert_eq!(extract(text, &Select::Lines { lines: [2, 3] }).unwrap(), "b\nc\n");
        assert_eq!(extract(text, &Select::Lines { lines: [4, 99] }).unwrap(), "d\n");
        for bad in [[0, 1], [3, 2], [5, 6]] {
            assert!(extract(text, &Select::Lines { lines: bad }).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn selections_read_back_from_the_payload_shapes() {
        for (json, want) in [
            (r#"{"region": "gauss"}"#, region("gauss")),
            (r#"{"symbol": "main"}"#, symbol("main")),
            (r#"{"lines": [12, 40]}"#, Select::Lines { lines: [12, 40] }),
            ("{}", Select::Whole {}),
        ] {
            let got: Select = serde_json::from_str(json).unwrap();
            assert_eq!(got, want);
            assert_eq!(serde_json::to_string(&got).unwrap().replace(' ', ""), json.replace(' ', ""));
        }
    }

    #[test]
    fn hostile_text_never_panics_and_keeps_line_endings() {
        let crlf = "#region a\r\nx = 1\r\n#endregion\r\n";
        assert_eq!(extract(crlf, &region("a")).unwrap(), "x = 1\r\n");
        let samples = [
            "",
            "\n",
            "def",
            "def f(:\n  '''\n",
            "\"\"\"",
            "((((",
            "))))",
            "#region\n",
            "tag::[]\n",
            "é\tè\n\t\u{0}x",
            "class A:\n\tdef b(self): pass\n",
        ];
        for text in samples {
            for select in [Select::Whole {}, region("a"), symbol("A.b"), symbol("f"), Select::Lines { lines: [1, 3] }] {
                let _ = extract(text, &select);
            }
        }
    }

    #[test]
    fn writing_back_the_extracted_code_gives_the_file_back() {
        let cases = [
            (MIXED, region("blur")),
            (MIXED, region("inner")),
            (PY, symbol("fib")),
            (PY, symbol("Shape.area")),
            (PY, Select::Lines { lines: [17, 21] }),
            ("a\r\n    b\r\nc", Select::Lines { lines: [2, 3] }),
        ];
        for (file, select) in cases {
            let code = extract(file, &select).unwrap();
            assert_eq!(replace(file, &select, &code).unwrap(), file, "{select:?}");
        }
    }

    #[test]
    fn written_back_code_is_reindented_with_the_files_line_endings() {
        let new = replace(PY, &symbol("Shape.area"), "def area(self):\n\n    return 1\n").unwrap();
        assert!(new.contains("    def area(self):\n\n        return 1\n\n    async def draw"), "{new}");
        assert!(new.starts_with("import functools") && new.ends_with("def after():\n    pass\n"));
        let crlf = replace("x\r\n  a\r\n  b\r\ny\r\n", &Select::Lines { lines: [2, 3] }, "c\nd\ne\n").unwrap();
        assert_eq!(crlf, "x\r\n  c\r\n  d\r\n  e\r\ny\r\n");
    }

    #[test]
    fn parts_that_cannot_be_written_back_whole_are_refused() {
        assert!(replace(MIXED, &region("load"), "x\n").is_err(), "a nested region's markers would be lost");
        assert!(replace(MIXED, &Select::Whole {}, "x\n").is_err());
        let twice = "// tag::t[]\na\n// end::t[]\n// tag::t[]\nb\n// end::t[]\n";
        assert!(replace(twice, &region("t"), "x\n").is_err());
        assert!(replace(MIXED, &region("nope"), "x\n").is_err());
        assert!(replace("#region a\nx\n", &region("a"), "x\n").is_err());
    }
}
