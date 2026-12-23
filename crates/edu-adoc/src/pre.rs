//! # pre — includes, conditionals and attributes resolved before reading (F11c, D-085)
//!
//! What Asciidoctor's preprocessor does, for the subset lessons use: `include::` of other
//! AsciiDoc files is replaced by their lines (followed to [`MAX_DEPTH`] levels), `ifdef`,
//! `ifndef` and `ifeval` keep or drop the lines up to their `endif`, and `{name}` attribute
//! references are replaced by their values outside literal blocks. The CSS of `<style>`
//! passthrough blocks, and the class rules of the course's `clsstyle::name[declarations]`
//! macro, are collected for [`crate::css`] instead of being passed on. Include lines
//! of other files (source code) stay, with their target resolved.
//!
//! ## Rust concepts used here
//! - `Vec<bool>` as a stack of conditions: a line is kept when every open condition holds
//!   (`iter().all`).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// How deep includes are followed.
const MAX_DEPTH: usize = 8;
/// Largest included file read, in bytes.
const MAX_BYTES: u64 = 4 << 20;

/// A lesson with its includes and conditionals resolved.
#[derive(Debug, Default)]
pub struct Source {
    pub text: String,
    /// The CSS of the lesson's `<style>` blocks, each with the folder of the file it came from
    /// (`url(…)` in it is relative to that folder).
    pub css: Vec<(String, PathBuf)>,
    /// Every attribute as last set (names in lower case).
    pub attrs: BTreeMap<String, String>,
    /// Includes that could not be read.
    pub missing: Vec<String>,
}

struct Pre {
    out: Vec<String>,
    attrs: BTreeMap<String, String>,
    css: Vec<(String, PathBuf)>,
    missing: Vec<String>,
    /// One entry per open `ifdef`/`ifndef`/`ifeval`: whether its lines are kept.
    conds: Vec<bool>,
    /// The closing delimiter of the literal block we are in: no substitution there.
    verbatim: Option<String>,
    /// The last attribute line was a source/listing style: a following `--` opens a literal block.
    source_attrs: bool,
}

/// Resolve `text`, the lesson at `path`, starting from the attributes `given` (`-a name=value`
/// on Asciidoctor's command line). Defaults make it read as the reveal.js backend does.
pub fn expand(path: &Path, text: &str, given: &BTreeMap<String, String>) -> Source {
    let dir = path.parent().unwrap_or(Path::new(".")).to_path_buf();
    let slash = |p: &Path| p.to_string_lossy().replace('\\', "/");
    let mut attrs: BTreeMap<String, String> = [
        ("backend", "revealjs"),
        ("backend-revealjs", ""),
        ("basebackend", "html"),
        ("basebackend-html", ""),
        ("doctype", "article"),
        ("empty", ""),
        ("sp", " "),
        ("nbsp", "\u{a0}"),
        ("zwsp", "\u{200b}"),
        ("amp", "&"),
        ("lt", "<"),
        ("gt", ">"),
        ("plus", "+"),
        ("vbar", "|"),
        ("startsb", "["),
        ("endsb", "]"),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v.to_string()))
    .collect();
    attrs.insert("docdir".into(), slash(&dir));
    attrs.insert("docfile".into(), slash(path));
    attrs.insert("docname".into(), path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default());
    for (k, v) in given {
        attrs.insert(k.to_ascii_lowercase(), v.clone());
    }
    let mut pre = Pre { out: Vec::new(), attrs, css: Vec::new(), missing: Vec::new(), conds: Vec::new(), verbatim: None, source_attrs: false };
    pre.file(&dir, text, 0);
    Source { text: pre.out.join("\n"), css: pre.css, attrs: pre.attrs, missing: pre.missing }
}

/// A preprocessor directive: `name::target[inner]`.
fn directive<'a>(line: &'a str, name: &str) -> Option<(&'a str, &'a str)> {
    let rest = line.strip_prefix(name)?.strip_prefix("::")?;
    let open = rest.find('[')?;
    let inner = rest[open + 1..].strip_suffix(']')?;
    Some((&rest[..open], inner))
}

/// A literal block's delimiter (`----`, `....`, a ``` fence, `++++`).
fn literal(t: &str) -> bool {
    let same = |c: char| t.len() >= 4 && t.chars().all(|x| x == c);
    same('-') || same('.') || same('+') || t.starts_with("```")
}

/// `ifeval::[a op b]`: the two sides compared as numbers when both are, else as text.
fn eval(expr: &str) -> bool {
    for op in ["==", "!=", "<=", ">=", "<", ">"] {
        if let Some((a, b)) = expr.split_once(op) {
            let clean = |s: &str| s.trim().trim_matches(['"', '\'']).trim().to_string();
            let (a, b) = (clean(a), clean(b));
            let ord = match (a.parse::<f64>(), b.parse::<f64>()) {
                (Ok(x), Ok(y)) => x.partial_cmp(&y),
                _ => Some(a.cmp(&b)),
            };
            let Some(ord) = ord else { return false };
            return match op {
                "==" => ord.is_eq(),
                "!=" => ord.is_ne(),
                "<=" => ord.is_le(),
                ">=" => ord.is_ge(),
                "<" => ord.is_lt(),
                _ => ord.is_gt(),
            };
        }
    }
    false
}

impl Pre {
    fn kept(&self) -> bool {
        self.conds.iter().all(|c| *c)
    }

    /// `{name}` references replaced by their values; unknown ones stay as written.
    fn subst(&self, line: &str) -> String {
        if !line.contains('{') {
            return line.to_string();
        }
        let mut out = String::with_capacity(line.len());
        let mut rest = line;
        while let Some(open) = rest.find('{') {
            out.push_str(&rest[..open]);
            let after = &rest[open + 1..];
            let name = after
                .find('}')
                .map(|close| &after[..close])
                .filter(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-'));
            match name.and_then(|n| self.attrs.get(&n.to_ascii_lowercase()).map(|v| (n, v))) {
                Some((n, value)) if !out.ends_with('\\') => {
                    out.push_str(value);
                    rest = &after[n.len() + 1..];
                }
                _ => {
                    out.push('{');
                    rest = after;
                }
            }
        }
        out.push_str(rest);
        out
    }

    /// The defined-ness test of `ifdef::a,b[]` (any) or `ifdef::a+b[]` (all).
    fn defined(&self, names: &str) -> bool {
        let has = |n: &str| self.attrs.contains_key(&n.trim().to_ascii_lowercase());
        if names.contains('+') { names.split('+').all(has) } else { names.split(',').any(has) }
    }

    /// A conditional line: pushes, pops or emits a one-line body. Returns whether it was one.
    fn conditional(&mut self, t: &str) -> bool {
        if t.starts_with("endif::") && t.ends_with(']') {
            self.conds.pop();
            return true;
        }
        let test = if let Some((names, inner)) = directive(t, "ifdef") {
            Some((self.defined(names), inner))
        } else if let Some((names, inner)) = directive(t, "ifndef") {
            Some((!self.defined(names), inner))
        } else if let Some(("", expr)) = directive(t, "ifeval") {
            Some((eval(&self.subst(expr)), ""))
        } else {
            None
        };
        let Some((holds, inner)) = test else { return false };
        if inner.is_empty() {
            self.conds.push(holds);
        } else if holds && self.kept() {
            // `ifdef::name[text]`: the text alone, on its line.
            let line = self.subst(inner);
            self.out.push(line);
        }
        true
    }

    /// `:name: value`, `:name!:` or `:!name:`: recorded, and passed on with the value resolved.
    fn attribute(&mut self, t: &str) -> bool {
        let Some(rest) = t.strip_prefix(':') else { return false };
        let Some((name, value)) = rest.split_once(':') else { return false };
        if name.is_empty() || name.contains(char::is_whitespace) {
            return false;
        }
        let (name, unset) = match (name.strip_prefix('!'), name.strip_suffix('!')) {
            (Some(n), _) | (_, Some(n)) => (n, true),
            _ => (name, false),
        };
        let key = name.to_ascii_lowercase();
        if unset {
            self.attrs.remove(&key);
            return true;
        }
        let value = self.subst(value.trim());
        self.out.push(format!(":{name}: {value}"));
        self.attrs.insert(key, value);
        true
    }

    fn file(&mut self, dir: &Path, text: &str, depth: usize) {
        let lines: Vec<&str> = text.lines().collect();
        let mut i = 0;
        while i < lines.len() {
            let line = lines[i];
            let t = line.trim_end();
            i += 1;
            if self.conditional(t) || !self.kept() {
                continue;
            }
            if let Some(close) = &self.verbatim {
                if t == close {
                    self.verbatim = None;
                } else if let Some(resolved) = self.include_line(dir, t) {
                    // An include in a listing is the file's code: left for the reader.
                    self.out.push(resolved);
                    continue;
                }
                self.out.push(line.to_string());
                continue;
            }
            // A `<style>` passthrough: its CSS kept apart, nothing passed on.
            if t.len() >= 4 && t.chars().all(|c| c == '+') {
                let end = lines[i..].iter().position(|l| l.trim_end() == t).map_or(lines.len(), |p| i + p);
                let body = lines[i..end].join("\n");
                if body.contains("<style") {
                    self.style(&body, dir);
                    i = (end + 1).min(lines.len());
                    continue;
                }
                self.verbatim = Some(t.to_string());
                self.out.push(line.to_string());
                continue;
            }
            if literal(t) || t == "--" && self.source_attrs {
                self.verbatim = Some(if t.starts_with("```") { "```".to_string() } else { t.to_string() });
                self.source_attrs = false;
                self.out.push(line.to_string());
                continue;
            }
            if t.starts_with('[') && t.ends_with(']') && !t.starts_with("[[") {
                let style = t[1..].split([',', ']', '.', '#', '%']).next().unwrap_or_default();
                self.source_attrs = matches!(style, "source" | "listing" | "runcode" | "literal");
            } else if !t.trim().is_empty() {
                self.source_attrs = false;
            }
            if self.attribute(t) {
                continue;
            }
            // The course's `clsstyle::fit[width: fit-content;]` writes `.fit { … }` into the page.
            if let Some((class, decls)) = directive(t, "clsstyle") {
                self.css.push((format!(".{} {{ {decls} }}", class.trim()), dir.to_path_buf()));
                continue;
            }
            if let Some((target, _)) = directive(t, "include") {
                let target = self.subst(target);
                if let Some(found) = self.adoc_include(dir, &target) {
                    if depth >= MAX_DEPTH {
                        self.missing.push(format!("{target} (included too deep)"));
                        continue;
                    }
                    match read(&found) {
                        Some(body) => {
                            let inner = found.parent().unwrap_or(dir).to_path_buf();
                            self.file(&inner, &body, depth + 1);
                        }
                        None => self.missing.push(target),
                    }
                    continue;
                }
            }
            if let Some(resolved) = self.include_line(dir, t) {
                self.out.push(resolved);
                continue;
            }
            let resolved = self.subst(line);
            self.out.push(resolved);
        }
    }

    /// An `include::` of AsciiDoc: the file, resolved against the including file's folder.
    fn adoc_include(&self, dir: &Path, target: &str) -> Option<PathBuf> {
        let is_adoc = [".adoc", ".asciidoc", ".asc", ".ad"].iter().any(|e| target.to_ascii_lowercase().ends_with(e));
        if !is_adoc || target.contains("://") {
            return None;
        }
        // A file that can't be read is reported by the caller, and its line dropped as
        // Asciidoctor drops an unresolved include.
        Some(dir.join(target))
    }

    /// Any other include line with its target resolved: relative to the including file when the
    /// file is there (an included style file's own folder), else as written.
    fn include_line(&self, dir: &Path, t: &str) -> Option<String> {
        let (target, inner) = directive(t, "include")?;
        let target = self.subst(target);
        let here = dir.join(&target);
        let target = if !target.contains("://") && here.is_file() && Path::new(&target).is_relative() {
            here.to_string_lossy().replace('\\', "/")
        } else {
            target
        };
        Some(format!("include::{target}[{inner}]"))
    }

    /// The CSS between `<style>` and `</style>` tags of `body`.
    fn style(&mut self, body: &str, dir: &Path) {
        let mut rest = body;
        while let Some(open) = rest.find("<style") {
            let Some(start) = rest[open..].find('>').map(|k| open + k + 1) else { break };
            let end = rest[start..].find("</style>").map_or(rest.len(), |k| start + k);
            self.css.push((rest[start..end].to_string(), dir.to_path_buf()));
            rest = &rest[end..];
            if let Some(after) = rest.strip_prefix("</style>") {
                rest = after;
            }
        }
    }
}

fn read(path: &Path) -> Option<String> {
    let size = std::fs::metadata(path).ok()?.len();
    if size > MAX_BYTES {
        return None;
    }
    std::fs::read_to_string(path).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn includes_conditionals_and_attributes_are_resolved_and_style_blocks_are_kept_apart() {
        let dir = std::env::temp_dir().join(format!("edu-adoc-pre-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("styles")).unwrap();
        std::fs::write(
            dir.join("styles/style.adoc"),
            "ifeval::[ \"{backend}\" == \"revealjs\" ]\n:theme: solarized\nendif::[]\nifdef::nothing[]\n:theme: wrong\nendif::[]\n\
             :imgdir: {docdir}/imgs\nifdef::backend-revealjs[]\n++++\n<style>.sN2 { width: 50% }</style>\n++++\nendif::[]\n= {DOCTITLE}\n",
        )
        .unwrap();
        let lesson = dir.join("lesson.adoc");
        let text = ":DOCTITLE: Filters\ninclude::styles/style.adoc[]\n\n== A\nimage::{imgdir}/a.png[]\n[source,python]\n----\nprint(f\"{theme}\")\n----\nifndef::mystyle[]\nplain\nendif::[]\n";
        let src = expand(&lesson, text, &BTreeMap::new());
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(src.attrs.get("theme").map(String::as_str), Some("solarized"));
        assert!(src.text.contains("= Filters"), "{}", src.text);
        assert!(src.text.contains(&format!("image::{}/imgs/a.png[]", dir.to_string_lossy().replace('\\', "/"))), "{}", src.text);
        assert!(src.text.contains("print(f\"{theme}\")"), "code is left as written");
        assert!(src.text.contains("plain") && !src.text.contains("<style>"));
        assert!(src.css.len() == 1 && src.css[0].0.contains(".sN2"));
        let cls = expand(&lesson, "clsstyle::centering[margin:auto !important; width: 50%;]\ntext\n", &BTreeMap::new());
        let mut sheet = crate::css::Sheet::default();
        sheet.add(&cls.css[0].0, &dir);
        assert!(!cls.text.contains("clsstyle") && sheet.get(".centering", "width").is_some(), "{:?}", cls.css);
        let with = expand(&lesson, "ifndef::mystyle[]\nplain\nendif::[]\n", &[("mystyle".to_string(), String::new())].into());
        assert!(!with.text.contains("plain"), "a given attribute counts as defined");
    }
}
