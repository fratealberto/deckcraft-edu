//! # notes — speaker notes read as book text (F15, D-092, FORMATS §8)
//!
//! ## What it does
//! [`parse`] splits a slide's notes into [`Part`]s: headings (`#`, `##`, `###`), placements
//! (`![Caption](@code#1)`, `![Caption](@slide)`, `![Caption](imgs/x.png)` alone in a paragraph) and
//! Markdown paragraphs, each with the fenced div it sits in (`::: it`, `::: speaker`). Fenced code
//! (```` ``` ````, `~~~`) is one paragraph, blank lines and all, and nothing inside it is read
//! as book syntax. [`refs`] finds the `@label` references of a paragraph and [`link_refs`]
//! replaces them with links.
//!
//! ## Rust concepts used here
//! - `Option<&str>` for "maybe a div": `as_deref` turns the stored `Option<String>` into it
//!   without copying.

/// What a placement shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    /// An element by its label (`code#1`, `fig#2.2`, `img#3`).
    Label(String),
    /// The slide's picture.
    Slide,
    /// A picture file, relative to the deck's folder.
    File(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Block {
    Heading {
        level: u8,
        text: String,
    },
    Place {
        target: Target,
        caption: String,
    },
    /// Markdown, as written.
    Para(String),
}

/// A block and the fenced div it is in (`None`: common text).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Part {
    pub div: Option<String>,
    pub block: Block,
}

impl Part {
    /// Exported in `lang`? Common text always; a language div when it is `lang`; never the
    /// speaker's div.
    pub fn shown_in(&self, lang: Option<&str>) -> bool {
        match self.div.as_deref() {
            None => true,
            Some("speaker") => false,
            Some(d) => lang.is_none_or(|l| l.eq_ignore_ascii_case(d)),
        }
    }
}

/// The notes `text` as parts, in order.
pub fn parse(text: &str) -> Vec<Part> {
    let mut parts = Vec::new();
    let mut div: Option<String> = None;
    let mut fence: Option<String> = None;
    let mut chunk: Vec<&str> = Vec::new();
    let flush = |chunk: &mut Vec<&str>, div: &Option<String>, parts: &mut Vec<Part>| {
        if !chunk.is_empty() {
            parts.push(Part { div: div.clone(), block: block(&chunk.join("\n")) });
            chunk.clear();
        }
    };
    for line in text.lines() {
        let t = line.trim();
        if let Some(open) = &fence {
            chunk.push(line);
            if t.starts_with(open.as_str()) && t.chars().all(|c| c == open.chars().next().unwrap_or('`')) {
                fence = None;
            }
            continue;
        }
        let ticks: String = t.chars().take_while(|&c| c == '`' || c == '~').collect();
        if ticks.len() >= 3 && ticks.chars().all(|c| c == ticks.chars().next().unwrap_or('`')) {
            fence = Some(ticks);
            chunk.push(line);
            continue;
        }
        if let Some(rest) = t.strip_prefix(":::") {
            flush(&mut chunk, &div, &mut parts);
            let name = rest.trim().trim_start_matches('{').trim_end_matches('}').trim().trim_start_matches('.').to_lowercase();
            div = if name.is_empty() { None } else { Some(name) };
            continue;
        }
        if t.is_empty() {
            flush(&mut chunk, &div, &mut parts);
            continue;
        }
        if heading(t).is_some() {
            flush(&mut chunk, &div, &mut parts);
            chunk.push(line);
            flush(&mut chunk, &div, &mut parts);
            continue;
        }
        chunk.push(line);
    }
    flush(&mut chunk, &div, &mut parts);
    parts
}

/// `# Title` → (1, "Title"), up to level 3.
fn heading(line: &str) -> Option<(u8, &str)> {
    let hashes = line.chars().take_while(|&c| c == '#').count();
    let rest = line[hashes..].strip_prefix(' ')?;
    (1..=3).contains(&hashes).then(|| (hashes as u8, rest.trim().trim_end_matches('#').trim()))
}

fn block(chunk: &str) -> Block {
    let t = chunk.trim();
    if let Some((level, text)) = heading(t).filter(|_| !t.contains('\n')) {
        return Block::Heading { level, text: text.to_string() };
    }
    if let Some((caption, target)) = placement(t) {
        return Block::Place { target, caption };
    }
    Block::Para(chunk.to_string())
}

/// `![caption](target)` filling the whole paragraph.
fn placement(t: &str) -> Option<(String, Target)> {
    let rest = t.strip_prefix("![")?;
    // The last `](`: a caption may hold brackets and links of its own.
    let close = rest.rfind("](")?;
    let target = rest[close + 2..].strip_suffix(')')?.trim();
    if target.is_empty() || target.contains(char::is_whitespace) {
        return None;
    }
    let caption = rest[..close].trim().to_string();
    let target = match target.strip_prefix('@') {
        Some("slide") => Target::Slide,
        Some(label) if is_label(label) => Target::Label(label.to_string()),
        Some(_) => return None,
        None if target.contains("://") || target.starts_with('/') || target.contains("..") => return None,
        None => Target::File(target.to_string()),
    };
    Some((caption, target))
}

/// `prefix#n` or `prefix#n.m`: letters, `#`, digits and dots.
pub fn is_label(s: &str) -> bool {
    let Some((prefix, n)) = s.split_once('#') else { return false };
    !prefix.is_empty()
        && prefix.chars().all(|c| c.is_ascii_alphabetic())
        && n.starts_with(|c: char| c.is_ascii_digit())
        && n.chars().all(|c| c.is_ascii_digit() || c == '.')
        && !n.ends_with('.')
}

/// The `@label` references of `text`, in order: (byte start of the `@`, label). `@slide` is not
/// a reference; an address such as `a@b.c` is not either (a word character before `@`).
pub fn refs(text: &str) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    let mut in_code = false;
    let b = text.as_bytes();
    for (i, c) in text.char_indices() {
        if c == '`' {
            in_code = !in_code;
        }
        if c != '@' || in_code || (i > 0 && (b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'_')) {
            continue;
        }
        let end = text[i + 1..].find(|c: char| !(c.is_ascii_alphanumeric() || c == '#' || c == '.')).map_or(text.len(), |k| i + 1 + k);
        let label = text[i + 1..end].trim_end_matches('.');
        if is_label(label) {
            out.push((i, label.to_string()));
        }
    }
    out
}

/// `text` with every `@label` that `name` knows replaced by its link text.
pub fn link_refs(text: &str, name: impl Fn(&str) -> Option<String>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    for (i, label) in refs(text) {
        if let Some(link) = name(&label) {
            out.push_str(&text[at..i]);
            out.push_str(&link);
            at = i + 1 + label.len();
        }
    }
    out.push_str(&text[at..]);
    out
}

/// Does `text` use book syntax (a heading, a placement or a reference)? Without it D-082 applies.
pub fn is_book(parts: &[Part]) -> bool {
    parts.iter().any(|p| match &p.block {
        Block::Heading { .. } | Block::Place { .. } => true,
        Block::Para(t) => !refs(t).is_empty(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headings_placements_divs_and_fenced_code_are_told_apart() {
        let notes = "# Colours\nThe sensor, see @fig#1.\n\n![Pipeline](@fig#1)\n\n::: it\nTesto.\n:::\n::: speaker\nSay it.\n:::\n\n```python\n# not a heading\n\nx = 1\n```\n\n![Planes](imgs/a.svg)";
        let parts = parse(notes);
        let blocks: Vec<&Block> = parts.iter().map(|p| &p.block).collect();
        assert_eq!(blocks[0], &Block::Heading { level: 1, text: "Colours".into() });
        assert!(matches!(blocks[1], Block::Para(t) if t.contains("@fig#1")));
        assert_eq!(blocks[2], &Block::Place { target: Target::Label("fig#1".into()), caption: "Pipeline".into() });
        assert_eq!(parts[3].div.as_deref(), Some("it"));
        assert!(parts[3].shown_in(Some("it")) && !parts[3].shown_in(Some("en")) && !parts[4].shown_in(None));
        assert!(matches!(blocks[5], Block::Para(t) if t.contains("# not a heading") && t.contains("x = 1")), "one fenced block");
        assert_eq!(blocks[6], &Block::Place { target: Target::File("imgs/a.svg".into()), caption: "Planes".into() });
        assert!(is_book(&parts));
        let linked = block("![Map [Source [Bob](http://b.com/x) ]](@img#5)");
        assert!(
            matches!(&linked, Block::Place { target: Target::Label(l), caption } if l == "img#5" && caption.contains("[Bob](http://b.com/x)")),
            "{linked:?}"
        );
    }

    #[test]
    fn references_skip_addresses_code_spans_and_bad_labels() {
        let r: Vec<String> = refs("See @code#1, @fig#2.2. Mail a@b.it, `@md#1`, @slide, @x#").into_iter().map(|(_, l)| l).collect();
        assert_eq!(r, ["code#1", "fig#2.2"]);
        let linked = link_refs("as @code#1 shows", |l| (l == "code#1").then(|| "[Listing 1](#code-1)".to_string()));
        assert_eq!(linked, "as [Listing 1](#code-1) shows");
        assert!(!is_book(&parse("Plain notes, naming code#1 the old way.")));
    }

    #[test]
    fn a_web_or_outside_path_is_no_placement() {
        for t in ["![x](https://a.b/c.png)", "![x](../secret.png)", "![x](/etc/p.png)", "![x](@nolabel)"] {
            assert!(matches!(block(t), Block::Para(_)), "{t}");
        }
    }
}
