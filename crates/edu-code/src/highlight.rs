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

/// A palette given by its background, text and accent colours; [`seeded`] makes every colour read
/// at 4.5:1 on the background and the band (D-067). Solarized's values are its published palette.
struct Seed {
    name: &'static str,
    background: Rgb,
    plain: Rgb,
    /// Keyword, type, function, string, number and meta colours.
    accents: [Rgb; 6],
    /// Mixed into the background for the highlighted-line band.
    band: Rgb,
}

const SOLAR: [Rgb; 6] = [[0x85, 0x99, 0x00], [0xb5, 0x89, 0x00], [0x26, 0x8b, 0xd2], [0x2a, 0xa1, 0x98], [0xd3, 0x36, 0x82], [0xcb, 0x4b, 0x16]];

const SEEDS: &[Seed] = &[
    Seed { name: "solarized-light", background: [0xfd, 0xf6, 0xe3], plain: [0x58, 0x6e, 0x75], accents: SOLAR, band: [0xb5, 0x89, 0x00] },
    Seed { name: "solarized-dark", background: [0x00, 0x2b, 0x36], plain: [0x93, 0xa1, 0xa1], accents: SOLAR, band: [0xb5, 0x89, 0x00] },
    Seed {
        name: "ocean-light",
        background: [240, 246, 252],
        plain: [24, 40, 64],
        accents: [[0, 92, 197], [0, 128, 148], [88, 64, 200], [16, 120, 96], [196, 84, 20], [150, 40, 110]],
        band: [0, 120, 212],
    },
    Seed {
        name: "ocean-dark",
        background: [16, 26, 40],
        plain: [214, 226, 240],
        accents: [[110, 170, 255], [90, 210, 220], [170, 150, 255], [130, 220, 170], [255, 170, 110], [240, 140, 190]],
        band: [60, 130, 220],
    },
    Seed {
        name: "forest-light",
        background: [244, 249, 241],
        plain: [30, 44, 30],
        accents: [[36, 110, 40], [0, 110, 110], [60, 90, 170], [130, 100, 0], [180, 70, 20], [140, 50, 110]],
        band: [90, 160, 60],
    },
    Seed {
        name: "forest-dark",
        background: [20, 32, 22],
        plain: [214, 230, 210],
        accents: [[140, 220, 120], [110, 210, 190], [150, 190, 255], [230, 210, 120], [255, 170, 110], [230, 150, 200]],
        band: [80, 150, 70],
    },
    Seed {
        name: "amber-light",
        background: [253, 248, 236],
        plain: [54, 40, 20],
        accents: [[170, 80, 0], [0, 110, 120], [40, 90, 180], [90, 120, 0], [190, 40, 40], [130, 60, 150]],
        band: [230, 160, 40],
    },
    Seed {
        name: "amber-dark",
        background: [36, 28, 18],
        plain: [240, 226, 200],
        accents: [[255, 180, 90], [120, 210, 200], [140, 180, 255], [200, 220, 120], [255, 140, 120], [220, 160, 240]],
        band: [200, 140, 40],
    },
    Seed {
        name: "violet-light",
        background: [248, 245, 252],
        plain: [40, 30, 60],
        accents: [[120, 40, 180], [0, 110, 140], [60, 70, 200], [30, 120, 70], [190, 70, 40], [170, 40, 110]],
        band: [140, 100, 220],
    },
    Seed {
        name: "violet-dark",
        background: [28, 22, 40],
        plain: [228, 220, 244],
        accents: [[200, 150, 255], [110, 210, 230], [150, 170, 255], [150, 220, 160], [255, 170, 130], [255, 140, 200]],
        band: [130, 90, 210],
    },
    Seed {
        name: "rose-light",
        background: [253, 245, 247],
        plain: [60, 30, 40],
        accents: [[180, 30, 90], [0, 110, 130], [90, 60, 190], [40, 120, 60], [190, 80, 0], [140, 60, 160]],
        band: [230, 110, 150],
    },
    Seed {
        name: "rose-dark",
        background: [40, 22, 28],
        plain: [244, 222, 228],
        accents: [[255, 140, 180], [110, 210, 220], [180, 160, 255], [160, 220, 150], [255, 180, 110], [220, 160, 255]],
        band: [200, 80, 120],
    },
];

/// The palette of `seed`, every colour readable on its background and band.
fn seeded(seed: &Seed) -> Palette {
    build(seed.name, seed.background, seed.plain, seed.accents, seed.band, 0.25)
}

/// A palette from a background, a text colour and six accents (keyword, type, function, string,
/// number, meta): the band mixes `tint` into the background, and every colour is moved toward
/// black or white as far as needed to read at 4.5:1 on the background and the band.
fn build(name: &'static str, background: Rgb, plain: Rgb, accents: [Rgb; 6], tint: Rgb, band_share: f64) -> Palette {
    let extreme = if contrast([0, 0, 0], background) >= contrast([255, 255, 255], background) { [0, 0, 0] } else { [255, 255, 255] };
    let plain = readable(plain, extreme, &[background]);
    let band = mix(background, tint, band_share);
    let ink = |rgb: Rgb| readable(rgb, extreme, &[background, band]);
    let [k, t, f, st, n, m] = accents;
    Palette {
        name,
        background,
        band,
        colors: [
            (Class::Plain, ink(plain)),
            (Class::Keyword, ink(k)),
            (Class::Type, ink(t)),
            (Class::Function, ink(f)),
            (Class::String, ink(st)),
            (Class::Comment, ink(mix(plain, background, 0.45))),
            (Class::Number, ink(n)),
            (Class::Meta, ink(m)),
        ],
    }
}

impl Palette {
    fn color(&self, class: Class) -> Rgb {
        self.colors.iter().find(|(c, _)| *c == class).map_or(self.colors[0].1, |(_, rgb)| *rgb)
    }
}

/// The names of the palettes: the built-in ones and [`DECK_THEME`].
pub fn theme_names() -> Vec<&'static str> {
    PALETTES.iter().map(|p| p.name).chain(SEEDS.iter().map(|s| s.name)).chain(std::iter::once(DECK_THEME)).collect()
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
    build(DECK_THEME, c[1], c[0], [c[4], c[5], c[8], c[9], c[6], c[7]], c[6], 0.22)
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
    } else if let Some(seed) = SEEDS.iter().find(|s| s.name == theme) {
        made = seeded(seed);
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
