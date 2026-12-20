//! # highlight — code text to coloured spans (D-031)
//!
//! ## What it does
//! A small table-driven lexer that splits code into lines of [`Span`]s coloured by token class
//! (keyword, type, function, string, comment, number, meta), ready for
//! [`edu_core::fallback::text_lines`]. It colours, it does not parse: slides need readable code,
//! not an editor's precision. Languages are tables in `lang` (programming, shell, configuration,
//! style and markup languages); `lexer` reads code and CSS, `markup` reads HTML/XML/SVG, Markdown
//! and AsciiDoc and hands embedded code (`<script>`, fences, `[source,lang]`) to its own language.
//! Any other language is plain text.
//!
//! ## Libraries used and why
//! None. `syntect` was the plan, but the grammars it bundles carry a licence outside the Craft
//! allowlist (AGENTS.md rule 26), `tree-sitter` needs C grammars (no plain wasm32 build), and
//! `egui_extras::syntax_highlighting` returns egui layout jobs (the headless path must not need
//! the GUI toolkit). Keyword lists and palettes here are our own.
//!
//! ## Rust concepts used here
//! - `mod lang;` in `highlight.rs` loads `highlight/lang.rs`: a module file can have child modules
//!   in a folder of the same name. `pub(super)` makes an item visible to the parent module only.
//! - `&'static [&'static [&str]]`: a slice of keyword slices, so TypeScript reuses JavaScript's
//!   list plus its own without allocating.
//! - The lexer works on a `Vec<char>` with an index: slicing a `&str` by byte index would panic
//!   in the middle of a multi-byte character, an index into chars cannot.
//!
//! ## Upstream touch points
//! None.

mod lang;
mod lexer;
mod markup;

use edu_core::Error;
use edu_core::fallback::{Rgb, Span};

/// The palette used when the element names none.
pub const DEFAULT_THEME: &str = "light";

/// What a piece of code is, for colouring.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    Plain,
    Keyword,
    Type,
    Function,
    String,
    Comment,
    Number,
    /// Decorators, annotations, attributes and preprocessor lines.
    Meta,
}

/// A background and one colour per [`Class`].
struct Palette {
    name: &'static str,
    background: Rgb,
    /// Behind highlighted lines; every text colour stays readable on it.
    band: Rgb,
    colors: [(Class, Rgb); 8],
}

const PALETTES: &[Palette] = &[
    Palette {
        name: "light",
        background: [250, 250, 248],
        band: [255, 238, 170],
        colors: [
            (Class::Plain, [32, 34, 38]),
            (Class::Keyword, [138, 28, 158]),
            (Class::Type, [0, 104, 116]),
            (Class::Function, [29, 78, 200]),
            (Class::String, [10, 118, 40]),
            (Class::Comment, [100, 108, 118]),
            (Class::Number, [172, 72, 0]),
            (Class::Meta, [160, 40, 70]),
        ],
    },
    Palette {
        name: "dark",
        background: [30, 32, 36],
        band: [60, 56, 30],
        colors: [
            (Class::Plain, [222, 222, 218]),
            (Class::Keyword, [204, 150, 240]),
            (Class::Type, [96, 206, 206]),
            (Class::Function, [126, 174, 250]),
            (Class::String, [150, 206, 120]),
            (Class::Comment, [162, 170, 182]),
            (Class::Number, [242, 168, 100]),
            (Class::Meta, [240, 140, 160]),
        ],
    },
];

impl Palette {
    fn color(&self, class: Class) -> Rgb {
        self.colors.iter().find(|(c, _)| *c == class).map_or(self.colors[0].1, |(_, rgb)| *rgb)
    }
}

/// The names of the built-in palettes.
pub fn theme_names() -> Vec<&'static str> {
    PALETTES.iter().map(|p| p.name).collect()
}

/// The names of the languages with their own colouring, as shown to users.
pub fn language_names() -> Vec<&'static str> {
    lang::LANGS.iter().map(|l| l.name).collect()
}

/// Code split into coloured lines, with the palette's background and the language actually used.
pub struct Highlighted {
    pub lines: Vec<Vec<Span>>,
    pub background: Option<Rgb>,
    /// The band behind highlighted lines.
    pub band: Rgb,
    /// The muted colour of comments, also used for line numbers.
    pub muted: Rgb,
    /// The language's name; "Plain Text" when `language` matched none.
    pub syntax: String,
}

/// Colour `text` as `language` (a name or a file extension, any case) with palette `theme`.
pub fn highlight(text: &str, language: &str, theme: &str) -> Result<Highlighted, Error> {
    let palette = PALETTES
        .iter()
        .find(|p| p.name == theme)
        .ok_or_else(|| Error::Invalid(format!("unknown theme `{theme}`; known: {}", theme_names().join(", "))))?;
    let lang = lang::find(language);
    let tokens = match lang {
        Some(lang) => lexer::lex(text, lang),
        None => vec![(Class::Plain, text.to_string())],
    };
    Ok(Highlighted {
        lines: lines(&tokens, palette),
        background: Some(palette.background),
        band: palette.band,
        muted: palette.color(Class::Comment),
        syntax: lang.map_or("Plain Text", |l| l.name).to_string(),
    })
}

/// The byte ranges of `text` and their class as `language` (a name or file extension), for an
/// editor that colours code with its own palette. Plain text is left out.
pub fn classes(text: &str, language: &str) -> Vec<(Class, std::ops::Range<usize>)> {
    let Some(lang) = lang::find(language) else { return Vec::new() };
    let mut at = 0;
    let mut out = Vec::new();
    for (class, piece) in lexer::lex(text, lang) {
        let range = at..at + piece.len();
        at = range.end;
        if class != Class::Plain && !piece.is_empty() {
            out.push((class, range));
        }
    }
    out
}

/// Tokens cut at line breaks into lines of coloured spans; a final line break ends the last line.
fn lines(tokens: &[(Class, String)], palette: &Palette) -> Vec<Vec<Span>> {
    let mut lines = vec![Vec::new()];
    for (class, text) in tokens {
        for (n, piece) in text.split('\n').enumerate() {
            if n > 0 {
                lines.push(Vec::new());
            }
            let piece = piece.trim_end_matches('\r');
            if piece.is_empty() {
                continue;
            }
            if let Some(line) = lines.last_mut() {
                line.push(Span { text: piece.to_string(), color: palette.color(*class) });
            }
        }
    }
    if lines.len() > 1 && lines.last().is_some_and(Vec::is_empty) {
        lines.pop();
    }
    lines
}

#[cfg(test)]
mod tests;
