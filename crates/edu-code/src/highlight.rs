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
/// The palette made from the deck's theme colours ([`deck_palette`]).
pub const DECK_THEME: &str = "deck";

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

/// The names of the palettes: the built-in ones and [`DECK_THEME`].
pub fn theme_names() -> Vec<&'static str> {
    PALETTES.iter().map(|p| p.name).chain(std::iter::once(DECK_THEME)).collect()
}

/// WCAG contrast ratio of two sRGB colours (1 to 21).
pub(crate) fn contrast(a: Rgb, b: Rgb) -> f64 {
    let lum = |c: Rgb| {
        let ch = |v: u8| {
            let v = v as f64 / 255.0;
            if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * ch(c[0]) + 0.7152 * ch(c[1]) + 0.0722 * ch(c[2])
    };
    let (x, y) = (lum(a), lum(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

/// `a` moved a share `t` (0–1) of the way to `b`.
fn mix(a: Rgb, b: Rgb, t: f64) -> Rgb {
    std::array::from_fn(|i| (a[i] as f64 + (b[i] as f64 - a[i] as f64) * t).round() as u8)
}

/// `color` moved toward `ink` until it reads at 4.5:1 on every colour of `under`.
fn readable(color: Rgb, ink: Rgb, under: &[Rgb]) -> Rgb {
    (0..=10).map(|k| mix(color, ink, k as f64 / 10.0)).find(|c| under.iter().all(|u| contrast(*c, *u) >= 4.5)).unwrap_or(ink)
}

/// A palette from a deck's twelve theme colours (dark 1, light 1, dark 2, light 2, accents 1–6,
/// links): the light 1 background, dark 1 text and accents for the token classes, each moved
/// toward the text colour as far as needed to read at 4.5:1 on the background and on the band.
fn deck_palette(c: &[Rgb; 12]) -> Palette {
    let background = c[1];
    // The text colour: dark 1, or black or white when dark 1 doesn't read on light 1.
    let extreme = if contrast([0, 0, 0], background) >= contrast([255, 255, 255], background) { [0, 0, 0] } else { [255, 255, 255] };
    let plain = readable(c[0], extreme, &[background]);
    let band = mix(background, c[6], 0.22);
    let ink = |rgb: Rgb| readable(rgb, extreme, &[background, band]);
    Palette {
        name: DECK_THEME,
        background,
        band,
        colors: [
            (Class::Plain, ink(plain)),
            (Class::Keyword, ink(c[4])),
            (Class::Type, ink(c[5])),
            (Class::Function, ink(c[8])),
            (Class::String, ink(c[9])),
            (Class::Comment, ink(mix(plain, background, 0.45))),
            (Class::Number, ink(c[6])),
            (Class::Meta, ink(c[7])),
        ],
    }
}

/// The names of the languages with their own colouring, as shown to users.
pub fn language_names() -> Vec<&'static str> {
    lang::LANGS.iter().map(|l| l.name).collect()
}

/// The canonical name of `language` (a name, alias or file extension), if the highlighter knows it.
pub fn language_name(language: &str) -> Option<&'static str> {
    lang::find(language).map(|l| l.name)
}

/// The names and file extensions `language` is known by (empty when it is unknown).
pub fn aliases(language: &str) -> &'static [&'static str] {
    lang::find(language).map_or(&[], |l| l.aliases)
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
    highlight_in(text, language, theme, None)
}

/// [`highlight`] in a deck whose theme colours are `deck`, for the [`DECK_THEME`] palette.
pub fn highlight_in(text: &str, language: &str, theme: &str, deck: Option<&[Rgb; 12]>) -> Result<Highlighted, Error> {
    let made;
    let palette = if theme == DECK_THEME {
        made = deck_palette(deck.ok_or_else(|| Error::Invalid("the deck has no theme colours for the `deck` theme".into()))?);
        &made
    } else {
        PALETTES
            .iter()
            .find(|p| p.name == theme)
            .ok_or_else(|| Error::Invalid(format!("unknown theme `{theme}`; known: {}", theme_names().join(", "))))?
    };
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
