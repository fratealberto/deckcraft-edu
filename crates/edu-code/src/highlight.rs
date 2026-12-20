//! # highlight — code text to coloured spans (D-031)
//!
//! ## What it does
//! A small lexer that splits code into lines of [`Span`]s coloured by token class (keyword, type,
//! function, string, comment, number, decorator), ready for [`edu_core::fallback::text_lines`].
//! It knows a dozen languages through [`Lang`] tables; any other language is plain text.
//! It colours, it does not parse: slides need readable code, not an editor's precision.
//!
//! ## Libraries used and why
//! None. `syntect` was the plan, but the grammars it bundles carry a licence outside the Craft
//! allowlist (AGENTS.md rule 26), `tree-sitter` needs C grammars (no plain wasm32 build), and
//! `egui_extras::syntax_highlighting` returns egui layout jobs (the headless path must not need
//! the GUI toolkit). Keyword lists and palettes here are our own.
//!
//! ## Rust concepts used here
//! - `&'static [&'static [&str]]`: a slice of keyword slices, so TypeScript reuses JavaScript's
//!   list plus its own without allocating.
//! - The lexer works on a `Vec<char>` with an index: slicing a `&str` by byte index would panic
//!   in the middle of a multi-byte character, an index into chars cannot.
//!
//! ## Upstream touch points
//! None.

use edu_core::Error;
use edu_core::fallback::{Rgb, Span};

/// The palette used when the element names none.
pub const DEFAULT_THEME: &str = "light";

/// What a piece of code is, for colouring.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Class {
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
    colors: [(Class, Rgb); 8],
}

const PALETTES: &[Palette] = &[
    Palette {
        name: "light",
        background: [250, 250, 248],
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
        colors: [
            (Class::Plain, [222, 222, 218]),
            (Class::Keyword, [204, 150, 240]),
            (Class::Type, [96, 206, 206]),
            (Class::Function, [126, 174, 250]),
            (Class::String, [150, 206, 120]),
            (Class::Comment, [146, 154, 166]),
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

/// How `'` behaves in a language.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Apostrophe {
    /// Opens a string, like `"`.
    String,
    /// Opens a one-character literal (`'a'`, `'\n'`); otherwise plain (Rust lifetimes).
    Char,
    /// Opens a string unless it follows a value, where it is the transpose operator (MATLAB).
    Transpose,
}

/// What the lexer needs to know about a language.
struct Lang {
    name: &'static str,
    /// Names and file extensions that select it, lower case.
    aliases: &'static [&'static str],
    line_comment: &'static [&'static str],
    block_comment: Option<(&'static str, &'static str)>,
    /// Characters other than `'` that open a string.
    quotes: &'static str,
    apostrophe: Apostrophe,
    /// `"""` and `'''` strings (Python).
    triple_quotes: bool,
    /// Identifier prefixes glued to a string: `f"…"`, `r"…"`, `b'…'`.
    string_prefixes: &'static [&'static str],
    /// `@name` is a decorator or annotation.
    at_meta: bool,
    /// A line starting with `#` is a preprocessor directive (C, C++).
    hash_directive: bool,
    /// `#[…]` and `#![…]` are attributes; `name!` is a macro call (Rust).
    rust_attributes: bool,
    keywords: &'static [&'static [&'static str]],
    types: &'static [&'static str],
}

const PY_KW: &[&str] = &[
    "False", "None", "True", "and", "as", "assert", "async", "await", "break", "case", "class", "continue", "def", "del", "elif", "else", "except",
    "finally", "for", "from", "global", "if", "import", "in", "is", "lambda", "match", "nonlocal", "not", "or", "pass", "raise", "return", "try",
    "while", "with", "yield",
];
const PY_TYPES: &[&str] = &[
    "bool",
    "bytes",
    "cls",
    "dict",
    "enumerate",
    "float",
    "int",
    "isinstance",
    "len",
    "list",
    "max",
    "min",
    "object",
    "open",
    "print",
    "range",
    "self",
    "set",
    "sorted",
    "str",
    "sum",
    "super",
    "tuple",
    "type",
    "zip",
];
const C_KW: &[&str] = &[
    "auto", "bool", "break", "case", "char", "const", "continue", "default", "do", "double", "else", "enum", "extern", "false", "float", "for",
    "goto", "if", "inline", "int", "long", "register", "restrict", "return", "short", "signed", "sizeof", "static", "struct", "switch", "true",
    "typedef", "union", "unsigned", "void", "volatile", "while",
];
const CPP_KW: &[&str] = &[
    "alignas",
    "alignof",
    "catch",
    "class",
    "co_await",
    "co_return",
    "co_yield",
    "concept",
    "const_cast",
    "constexpr",
    "decltype",
    "delete",
    "dynamic_cast",
    "explicit",
    "export",
    "final",
    "friend",
    "mutable",
    "namespace",
    "new",
    "noexcept",
    "nullptr",
    "operator",
    "override",
    "private",
    "protected",
    "public",
    "reinterpret_cast",
    "requires",
    "static_assert",
    "static_cast",
    "template",
    "this",
    "thread_local",
    "throw",
    "try",
    "typeid",
    "typename",
    "using",
    "virtual",
];
const C_TYPES: &[&str] = &["FILE", "NULL", "int8_t", "int16_t", "int32_t", "int64_t", "size_t", "std", "uint8_t", "uint16_t", "uint32_t", "uint64_t"];
const RUST_KW: &[&str] = &[
    "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern", "false", "fn", "for", "if", "impl", "in", "let",
    "loop", "match", "mod", "move", "mut", "pub", "ref", "return", "self", "Self", "static", "struct", "super", "trait", "true", "type", "unsafe",
    "use", "where", "while",
];
const RUST_TYPES: &[&str] =
    &["bool", "char", "f32", "f64", "i8", "i16", "i32", "i64", "i128", "isize", "str", "u8", "u16", "u32", "u64", "u128", "usize"];
const JS_KW: &[&str] = &[
    "async",
    "await",
    "break",
    "case",
    "catch",
    "class",
    "const",
    "continue",
    "debugger",
    "default",
    "delete",
    "do",
    "else",
    "export",
    "extends",
    "false",
    "finally",
    "for",
    "function",
    "if",
    "import",
    "in",
    "instanceof",
    "let",
    "new",
    "null",
    "of",
    "return",
    "static",
    "super",
    "switch",
    "this",
    "throw",
    "true",
    "try",
    "typeof",
    "undefined",
    "var",
    "void",
    "while",
    "yield",
];
const TS_KW: &[&str] = &[
    "abstract",
    "any",
    "as",
    "declare",
    "enum",
    "implements",
    "interface",
    "keyof",
    "namespace",
    "never",
    "private",
    "protected",
    "public",
    "readonly",
    "type",
    "unknown",
];
const JS_TYPES: &[&str] = &["boolean", "console", "number", "string"];
const JAVA_KW: &[&str] = &[
    "abstract",
    "assert",
    "boolean",
    "break",
    "byte",
    "case",
    "catch",
    "char",
    "class",
    "continue",
    "default",
    "do",
    "double",
    "else",
    "enum",
    "extends",
    "false",
    "final",
    "finally",
    "float",
    "for",
    "if",
    "implements",
    "import",
    "instanceof",
    "int",
    "interface",
    "long",
    "native",
    "new",
    "null",
    "package",
    "private",
    "protected",
    "public",
    "record",
    "return",
    "short",
    "static",
    "super",
    "switch",
    "synchronized",
    "this",
    "throw",
    "throws",
    "transient",
    "true",
    "try",
    "var",
    "void",
    "volatile",
    "while",
];
const GO_KW: &[&str] = &[
    "break",
    "case",
    "chan",
    "const",
    "continue",
    "default",
    "defer",
    "else",
    "fallthrough",
    "false",
    "for",
    "func",
    "go",
    "goto",
    "if",
    "import",
    "interface",
    "iota",
    "map",
    "nil",
    "package",
    "range",
    "return",
    "select",
    "struct",
    "switch",
    "true",
    "type",
    "var",
];
const GO_TYPES: &[&str] = &[
    "any", "bool", "byte", "error", "float32", "float64", "int", "int8", "int16", "int32", "int64", "rune", "string", "uint", "uint8", "uint16",
    "uint32", "uint64",
];
const SH_KW: &[&str] = &[
    "break", "case", "continue", "do", "done", "elif", "else", "esac", "exit", "export", "fi", "for", "function", "if", "in", "local", "return",
    "source", "then", "until", "while",
];
const SH_TYPES: &[&str] = &["cd", "echo", "printf", "read", "set", "test", "unset"];
const M_KW: &[&str] = &[
    "break",
    "case",
    "catch",
    "classdef",
    "continue",
    "else",
    "elseif",
    "end",
    "false",
    "for",
    "function",
    "global",
    "if",
    "otherwise",
    "parfor",
    "persistent",
    "return",
    "switch",
    "true",
    "try",
    "while",
];
const JSON_KW: &[&str] = &["false", "null", "true"];

const C_LIKE: Lang = Lang {
    name: "C",
    aliases: &["c", "h"],
    line_comment: &["//"],
    block_comment: Some(("/*", "*/")),
    quotes: "\"",
    apostrophe: Apostrophe::Char,
    triple_quotes: false,
    string_prefixes: &[],
    at_meta: false,
    hash_directive: true,
    rust_attributes: false,
    keywords: &[C_KW],
    types: C_TYPES,
};

const LANGS: &[Lang] = &[
    Lang {
        name: "Python",
        aliases: &["python", "python3", "py", "pyw"],
        line_comment: &["#"],
        block_comment: None,
        quotes: "\"",
        apostrophe: Apostrophe::String,
        triple_quotes: true,
        string_prefixes: &["f", "r", "b", "u", "rb", "br", "fr", "rf"],
        at_meta: true,
        hash_directive: false,
        rust_attributes: false,
        keywords: &[PY_KW],
        types: PY_TYPES,
    },
    C_LIKE,
    Lang { name: "C++", aliases: &["c++", "cpp", "cc", "cxx", "hpp", "hh", "hxx"], keywords: &[C_KW, CPP_KW], ..C_LIKE },
    Lang {
        name: "Rust",
        aliases: &["rust", "rs"],
        string_prefixes: &["r", "b", "br"],
        hash_directive: false,
        rust_attributes: true,
        keywords: &[RUST_KW],
        types: RUST_TYPES,
        ..C_LIKE
    },
    Lang {
        name: "JavaScript",
        aliases: &["javascript", "js", "mjs", "cjs", "jsx"],
        quotes: "\"`",
        apostrophe: Apostrophe::String,
        hash_directive: false,
        keywords: &[JS_KW],
        types: JS_TYPES,
        ..C_LIKE
    },
    Lang {
        name: "TypeScript",
        aliases: &["typescript", "ts", "tsx"],
        quotes: "\"`",
        apostrophe: Apostrophe::String,
        at_meta: true,
        hash_directive: false,
        keywords: &[JS_KW, TS_KW],
        types: JS_TYPES,
        ..C_LIKE
    },
    Lang { name: "Java", aliases: &["java"], at_meta: true, hash_directive: false, keywords: &[JAVA_KW], types: &[], ..C_LIKE },
    Lang { name: "Go", aliases: &["go", "golang"], quotes: "\"`", hash_directive: false, keywords: &[GO_KW], types: GO_TYPES, ..C_LIKE },
    Lang {
        name: "Shell",
        aliases: &["shell", "sh", "bash", "zsh"],
        line_comment: &["#"],
        block_comment: None,
        apostrophe: Apostrophe::String,
        hash_directive: false,
        keywords: &[SH_KW],
        types: SH_TYPES,
        ..C_LIKE
    },
    Lang {
        name: "MATLAB",
        aliases: &["matlab", "octave", "m"],
        line_comment: &["%"],
        block_comment: Some(("%{", "%}")),
        apostrophe: Apostrophe::Transpose,
        hash_directive: false,
        keywords: &[M_KW],
        types: &[],
        ..C_LIKE
    },
    Lang {
        name: "JSON",
        aliases: &["json"],
        line_comment: &[],
        block_comment: None,
        apostrophe: Apostrophe::Char,
        hash_directive: false,
        keywords: &[JSON_KW],
        types: &[],
        ..C_LIKE
    },
];

/// Code split into coloured lines, with the palette's background and the language actually used.
pub struct Highlighted {
    pub lines: Vec<Vec<Span>>,
    pub background: Option<Rgb>,
    /// The language's name; "Plain Text" when `language` matched none.
    pub syntax: String,
}

/// Colour `text` as `language` (a name or a file extension, any case) with palette `theme`.
pub fn highlight(text: &str, language: &str, theme: &str) -> Result<Highlighted, Error> {
    let palette = PALETTES
        .iter()
        .find(|p| p.name == theme)
        .ok_or_else(|| Error::Invalid(format!("unknown theme `{theme}`; known: {}", theme_names().join(", "))))?;
    let wanted = language.trim().trim_start_matches('.').to_lowercase();
    let lang = LANGS.iter().find(|l| l.aliases.contains(&wanted.as_str()));
    let tokens = match lang {
        Some(lang) => Lexer { c: text.chars().collect(), i: 0, lang, out: Vec::new() }.run(),
        None => vec![(Class::Plain, text.to_string())],
    };
    Ok(Highlighted {
        lines: lines(&tokens, palette),
        background: Some(palette.background),
        syntax: lang.map_or("Plain Text", |l| l.name).to_string(),
    })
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

fn ident_start(c: char) -> bool {
    c.is_alphabetic() || c == '_'
}

fn ident_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

struct Lexer<'a> {
    c: Vec<char>,
    i: usize,
    lang: &'a Lang,
    out: Vec<(Class, String)>,
}

impl Lexer<'_> {
    fn at(&self, k: usize) -> Option<char> {
        self.c.get(self.i + k).copied()
    }

    fn starts_with(&self, s: &str) -> bool {
        s.chars().enumerate().all(|(k, ch)| self.at(k) == Some(ch))
    }

    /// Emit the next `n` characters (fewer at the end) as `class`, merging with a same-class run.
    fn emit(&mut self, class: Class, n: usize) {
        let end = (self.i + n).min(self.c.len());
        let text: String = self.c[self.i..end].iter().collect();
        self.i = end;
        match self.out.last_mut() {
            Some((last, run)) if *last == class => run.push_str(&text),
            _ => self.out.push((class, text)),
        }
    }

    /// Characters from here to the end of the line (the line break excluded).
    fn rest_of_line(&self) -> usize {
        self.c[self.i..].iter().position(|&ch| ch == '\n').unwrap_or(self.c.len() - self.i)
    }

    /// Characters from here through the first `end` after `skip` characters, or to the end.
    fn through(&self, skip: usize, end: &str) -> usize {
        let mut k = skip;
        while self.i + k < self.c.len() {
            if end.chars().enumerate().all(|(j, ch)| self.at(k + j) == Some(ch)) {
                return k + end.chars().count();
            }
            k += 1;
        }
        self.c.len() - self.i
    }

    /// Characters of a string opened by `quote` at `skip`: through the closing quote, skipping
    /// escapes, or to the end of the line when unclosed (backtick strings may span lines).
    fn string_len(&self, skip: usize, quote: char) -> usize {
        let mut k = skip + 1;
        while let Some(ch) = self.at(k) {
            match ch {
                '\\' => k += 2,
                '\n' if quote != '`' => return k,
                _ if ch == quote => return k + 1,
                _ => k += 1,
            }
        }
        self.c.len() - self.i
    }

    fn at_line_start(&self) -> bool {
        self.c[..self.i].iter().rev().take_while(|&&ch| ch != '\n').all(|ch| ch.is_whitespace())
    }

    /// Does the character before the cursor end a value (so `'` is MATLAB's transpose)?
    fn after_value(&self) -> bool {
        self.i.checked_sub(1).and_then(|k| self.c.get(k)).is_some_and(|&ch| ident_char(ch) || ")]}'.".contains(ch))
    }

    fn run(mut self) -> Vec<(Class, String)> {
        while let Some(ch) = self.at(0) {
            let lang = self.lang;
            if lang.hash_directive && ch == '#' && self.at_line_start() {
                let n = self.rest_of_line();
                self.emit(Class::Meta, n);
            } else if lang.rust_attributes && ch == '#' && matches!(self.at(1), Some('[' | '!')) {
                let n = self.through(1, "]").min(self.rest_of_line());
                self.emit(Class::Meta, n);
            } else if let Some((open, close)) = lang.block_comment.filter(|(open, _)| self.starts_with(open)) {
                let n = self.through(open.chars().count(), close);
                self.emit(Class::Comment, n);
            } else if lang.line_comment.iter().any(|m| self.starts_with(m)) {
                let n = self.rest_of_line();
                self.emit(Class::Comment, n);
            } else if lang.triple_quotes && (self.starts_with("\"\"\"") || self.starts_with("'''")) {
                let n = self.through(3, if ch == '"' { "\"\"\"" } else { "'''" });
                self.emit(Class::String, n);
            } else if lang.quotes.contains(ch) || (ch == '\'' && self.apostrophe_opens_string()) {
                let n = self.string_len(0, ch);
                self.emit(Class::String, n);
            } else if ch == '\'' && lang.apostrophe == Apostrophe::Char {
                let n = self.char_literal_len();
                self.emit(if n > 1 { Class::String } else { Class::Plain }, n);
            } else if lang.at_meta && ch == '@' && self.at(1).is_some_and(ident_start) {
                let n = 1 + self.c[self.i + 1..].iter().take_while(|&&c| ident_char(c) || c == '.').count();
                self.emit(Class::Meta, n);
            } else if ch.is_ascii_digit() || (ch == '.' && self.at(1).is_some_and(|c| c.is_ascii_digit())) {
                let n = self.number_len();
                self.emit(Class::Number, n);
            } else if ident_start(ch) {
                self.identifier();
            } else {
                self.emit(Class::Plain, 1);
            }
        }
        self.out
    }

    fn apostrophe_opens_string(&self) -> bool {
        match self.lang.apostrophe {
            Apostrophe::String => true,
            Apostrophe::Char => false,
            Apostrophe::Transpose => !self.after_value(),
        }
    }

    /// Length of a `'x'` or `'\n'` literal here, or 1 when the `'` is something else.
    fn char_literal_len(&self) -> usize {
        match (self.at(1), self.at(2)) {
            (Some('\\'), _) => self.c[self.i + 2..].iter().take(10).position(|&c| c == '\'').map_or(1, |k| k + 3),
            (Some(c), Some('\'')) if c != '\n' => 3,
            _ => 1,
        }
    }

    fn number_len(&self) -> usize {
        let hex = self.at(0) == Some('0') && matches!(self.at(1), Some('x' | 'X'));
        let mut k = 0;
        while let Some(c) = self.at(k) {
            let exponent_sign = !hex && matches!(c, '+' | '-') && k > 0 && matches!(self.at(k - 1), Some('e' | 'E'));
            if ident_char(c) || c == '.' || exponent_sign {
                k += 1;
            } else {
                break;
            }
        }
        k
    }

    fn identifier(&mut self) {
        let n = self.c[self.i..].iter().take_while(|&&c| ident_char(c)).count();
        let word: String = self.c[self.i..self.i + n].iter().collect();
        let next = self.at(n);
        // `f"…"`, `r'…'`, `b"…"`: the prefix belongs to the string.
        if let Some(q) = next.filter(|&q| q == '"' || q == '\'')
            && self.lang.string_prefixes.contains(&word.to_lowercase().as_str())
        {
            let len = self.string_len(n, q);
            self.emit(Class::String, len);
            return;
        }
        let after = self.c[self.i + n..].iter().find(|c| !c.is_whitespace()).copied();
        let class = if self.lang.keywords.iter().any(|list| list.contains(&word.as_str())) {
            Class::Keyword
        } else if self.lang.types.contains(&word.as_str()) {
            Class::Type
        } else if after == Some('(') || (self.lang.rust_attributes && next == Some('!')) {
            Class::Function
        } else if word.starts_with(|c: char| c.is_uppercase()) {
            Class::Type
        } else {
            Class::Plain
        };
        self.emit(class, n);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw(text: &str, language: &str) -> Vec<(Class, String)> {
        let lang = LANGS.iter().find(|l| l.aliases.contains(&language)).unwrap();
        Lexer { c: text.chars().collect(), i: 0, lang, out: Vec::new() }.run()
    }

    /// The non-blank tokens, trimmed, as `(class, text)`.
    fn tokens(text: &str, language: &str) -> Vec<(Class, String)> {
        raw(text, language).into_iter().map(|(c, t)| (c, t.trim().to_string())).filter(|(_, t)| !t.is_empty()).collect()
    }

    fn class_of(text: &str, language: &str, piece: &str) -> Option<Class> {
        tokens(text, language).into_iter().find(|(_, t)| t == piece).map(|(c, _)| c)
    }

    #[test]
    fn python_tokens_get_their_classes_and_the_text_survives() {
        let code = "@cache\ndef f(x):\n    \"\"\"Doc\n    more\"\"\"\n    return len(x) + 0x1F  # one\nf'{x}'\n";
        assert_eq!(class_of(code, "py", "@cache"), Some(Class::Meta));
        assert_eq!(class_of(code, "py", "def"), Some(Class::Keyword));
        assert_eq!(class_of(code, "py", "f"), Some(Class::Function));
        assert_eq!(class_of(code, "py", "\"\"\"Doc\n    more\"\"\""), Some(Class::String), "a triple-quoted string spans lines");
        assert_eq!(class_of(code, "py", "len"), Some(Class::Type));
        assert_eq!(class_of(code, "py", "0x1F"), Some(Class::Number));
        assert_eq!(class_of(code, "py", "# one"), Some(Class::Comment));
        assert_eq!(class_of(code, "py", "f'{x}'"), Some(Class::String), "a prefix belongs to its string");
        let h = highlight(code, "Python", DEFAULT_THEME).unwrap();
        let back: Vec<String> = h.lines.iter().map(|l| l.iter().map(|s| s.text.as_str()).collect()).collect();
        assert_eq!(back.join("\n") + "\n", code);
    }

    #[test]
    fn c_like_comments_directives_and_char_literals() {
        let code = "#include <stdio.h>\n/* a\n b */ int main() { char c = '\\n'; return 1.5e-3; }";
        assert_eq!(class_of(code, "c", "#include <stdio.h>"), Some(Class::Meta));
        assert_eq!(class_of(code, "c", "/* a\n b */"), Some(Class::Comment));
        assert_eq!(class_of(code, "c", "'\\n'"), Some(Class::String));
        assert_eq!(class_of(code, "c", "1.5e-3"), Some(Class::Number));
        assert_eq!(class_of(code, "c", "main"), Some(Class::Function));
    }

    #[test]
    fn rust_lifetimes_are_not_strings_and_macros_are_calls() {
        let code = "#[derive(Debug)]\nfn f<'a>(x: &'a str) { println!(\"{x}\"); let c = 'z'; }";
        assert_eq!(class_of(code, "rs", "#[derive(Debug)]"), Some(Class::Meta));
        assert_eq!(class_of(code, "rs", "println"), Some(Class::Function));
        assert_eq!(class_of(code, "rs", "'z'"), Some(Class::String));
        assert!(tokens(code, "rs").iter().all(|(c, t)| *c != Class::String || !t.contains("a>")), "a lifetime opens no string");
    }

    #[test]
    fn matlab_transpose_is_not_a_string() {
        let code = "y = x' * 2; s = 'text'; % note";
        assert_eq!(class_of(code, "m", "'text'"), Some(Class::String));
        assert_eq!(class_of(code, "m", "% note"), Some(Class::Comment));
        assert!(tokens(code, "m").iter().filter(|(c, _)| *c == Class::String).count() == 1);
    }

    #[test]
    fn unknown_languages_are_plain_text_and_unknown_themes_are_errors() {
        let plain = highlight("def x", "no-such-language", DEFAULT_THEME).unwrap();
        assert_eq!(plain.syntax, "Plain Text");
        assert_eq!(plain.lines.iter().flatten().map(|s| s.color).collect::<std::collections::HashSet<_>>().len(), 1);
        assert_eq!(highlight("x", ".PY", "dark").unwrap().syntax, "Python", "extensions match in any case");
        let e = highlight("x", "python", "Nope").err().map(|e| e.to_string()).unwrap_or_default();
        assert!(e.contains(DEFAULT_THEME), "{e}");
    }

    #[test]
    fn unclosed_strings_and_comments_end_safely() {
        for (code, lang) in [("\"abc", "c"), ("/* open", "c"), ("'''open", "py"), ("x = '\\", "py"), ("'", "rs"), ("'\\", "rs"), ("0x", "go")] {
            let joined: String = raw(code, lang).into_iter().map(|(_, t)| t).collect();
            assert_eq!(joined, code);
        }
    }

    /// WCAG relative luminance contrast of two sRGB colours.
    fn contrast(a: Rgb, b: Rgb) -> f64 {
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

    #[test]
    fn every_palette_colour_is_readable_on_its_background() {
        for p in PALETTES {
            for (class, rgb) in p.colors {
                assert!(contrast(rgb, p.background) >= 4.5, "{} {class:?}: {:.2}", p.name, contrast(rgb, p.background));
            }
        }
    }
}
