//! The language tables: what the lexer needs to know about each language (D-031).
//!
//! A language is one [`Lang`] value. Most are built with struct-update syntax
//! (`Lang { name: "Go", ..C_LIKE }`), which copies every field not named from another constant,
//! so a new language usually states only what differs. Keyword lists are our own.

/// How the lexer reads a language.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mode {
    /// Programming and configuration languages: tokens by the flags below.
    Code,
    /// CSS: like `Code`, plus selectors outside braces and properties inside them.
    Css,
    /// HTML, XML, SVG: tags, attributes, comments, entities; `<script>`/`<style>` embedded.
    Markup,
    /// Markdown: block structure by line, inline code and emphasis, fenced code embedded.
    Markdown,
    /// AsciiDoc: block structure by line, attributes, `[source,lang]` listings embedded.
    AsciiDoc,
}

/// How `'` behaves in a language.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Apostrophe {
    /// Opens a string, like `"`.
    String,
    /// Opens a one-character literal (`'a'`, `'\n'`); otherwise plain (Rust lifetimes).
    Char,
    /// Opens a string unless it follows a value, where it is the transpose operator (MATLAB).
    Transpose,
    /// Plain text.
    Plain,
}

pub(super) struct Lang {
    pub name: &'static str,
    /// Names and file extensions that select it, lower case.
    pub aliases: &'static [&'static str],
    pub mode: Mode,
    pub line_comment: &'static [&'static str],
    pub block_comment: Option<(&'static str, &'static str)>,
    /// A line comment marker counts only at the start of a line or after a blank (`a#b` is no
    /// comment in shells, YAML and TOML).
    pub comment_needs_space: bool,
    /// Characters other than `'` that open a string.
    pub quotes: &'static str,
    pub apostrophe: Apostrophe,
    /// The character that escapes the next one inside a string.
    pub escape: Option<char>,
    /// `"""` and `'''` strings (Python, TOML).
    pub triple_quotes: bool,
    /// PowerShell here-strings: `@"…"@` and `@'…'@`.
    pub here_strings: bool,
    /// Identifier prefixes glued to a string: `f"…"`, `r"…"`, `b'…'`.
    pub string_prefixes: &'static [&'static str],
    /// `@name` is a decorator, annotation or at-rule.
    pub at_meta: bool,
    /// A line starting with `#` is a preprocessor directive (C, C++).
    pub hash_directive: bool,
    /// `#[…]` and `#![…]` are attributes; `name!` is a macro call (Rust).
    pub rust_attributes: bool,
    /// Keywords match in any case (PowerShell).
    pub case_insensitive: bool,
    /// `-` continues an identifier (`font-size`, `Get-ChildItem`).
    pub dash_idents: bool,
    /// `$name`, `${…}`, `$1`, `$?` are variables (shells).
    pub dollar_vars: bool,
    /// ` -name` and ` --name` after a blank are options (shells).
    pub dash_options: bool,
    /// A name followed by this character is a key (`:` YAML, `=` TOML and INI).
    pub key_sep: Option<char>,
    /// A line starting with `[` is a section header (TOML, INI).
    pub section_lines: bool,
    /// `---` and `...` document markers, `&anchor`, `*alias` and `!tag` (YAML).
    pub yaml_sigils: bool,
    pub keywords: &'static [&'static [&'static str]],
    pub types: &'static [&'static str],
}

/// No comments, `"` strings with `\` escapes, nothing else: the base of every table.
const BASE: Lang = Lang {
    name: "",
    aliases: &[],
    mode: Mode::Code,
    line_comment: &[],
    block_comment: None,
    comment_needs_space: false,
    quotes: "\"",
    apostrophe: Apostrophe::Plain,
    escape: Some('\\'),
    triple_quotes: false,
    here_strings: false,
    string_prefixes: &[],
    at_meta: false,
    hash_directive: false,
    rust_attributes: false,
    case_insensitive: false,
    dash_idents: false,
    dollar_vars: false,
    dash_options: false,
    key_sep: None,
    section_lines: false,
    yaml_sigils: false,
    keywords: &[],
    types: &[],
};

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
    "select", "source", "then", "until", "while",
];
const SH_TYPES: &[&str] = &["alias", "cd", "echo", "eval", "exec", "printf", "pwd", "read", "set", "shift", "test", "trap", "unset", "wait"];
const PS_KW: &[&str] = &[
    "begin",
    "break",
    "catch",
    "class",
    "continue",
    "data",
    "do",
    "dynamicparam",
    "else",
    "elseif",
    "end",
    "enum",
    "exit",
    "filter",
    "finally",
    "for",
    "foreach",
    "function",
    "if",
    "in",
    "param",
    "process",
    "return",
    "switch",
    "throw",
    "trap",
    "try",
    "until",
    "using",
    "while",
];
const PS_TYPES: &[&str] =
    &["array", "bool", "byte", "char", "datetime", "double", "hashtable", "int", "long", "object", "pscustomobject", "string", "void", "xml"];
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
const YAML_KW: &[&str] = &["FALSE", "False", "NULL", "Null", "TRUE", "True", "false", "no", "null", "off", "on", "true", "yes"];
const TOML_KW: &[&str] = &["false", "inf", "nan", "true"];

const C_LIKE: Lang = Lang {
    name: "C",
    aliases: &["c", "h"],
    line_comment: &["//"],
    block_comment: Some(("/*", "*/")),
    apostrophe: Apostrophe::Char,
    hash_directive: true,
    keywords: &[C_KW],
    types: C_TYPES,
    ..BASE
};

const SHELL: Lang = Lang {
    name: "Bash",
    aliases: &["bash", "shell", "sh", "zsh", "console"],
    line_comment: &["#"],
    comment_needs_space: true,
    apostrophe: Apostrophe::String,
    dollar_vars: true,
    dash_options: true,
    keywords: &[SH_KW],
    types: SH_TYPES,
    ..BASE
};

const MARKUP: Lang = Lang { name: "HTML", aliases: &["html", "htm", "xhtml"], mode: Mode::Markup, ..BASE };

const CSS: Lang = Lang {
    name: "CSS",
    aliases: &["css"],
    mode: Mode::Css,
    block_comment: Some(("/*", "*/")),
    apostrophe: Apostrophe::String,
    at_meta: true,
    dash_idents: true,
    ..BASE
};

pub(super) const LANGS: &[Lang] = &[
    Lang {
        name: "Python",
        aliases: &["python", "python3", "py", "pyw"],
        line_comment: &["#"],
        apostrophe: Apostrophe::String,
        triple_quotes: true,
        string_prefixes: &["f", "r", "b", "u", "rb", "br", "fr", "rf"],
        at_meta: true,
        keywords: &[PY_KW],
        types: PY_TYPES,
        ..BASE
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
    SHELL,
    Lang {
        name: "PowerShell",
        aliases: &["powershell", "pwsh", "ps1", "psm1", "psd1", "ps"],
        block_comment: Some(("<#", "#>")),
        escape: Some('`'),
        here_strings: true,
        case_insensitive: true,
        dash_idents: true,
        keywords: &[PS_KW],
        types: PS_TYPES,
        ..SHELL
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
    Lang { name: "JSON", aliases: &["json"], keywords: &[JSON_KW], ..BASE },
    Lang {
        name: "YAML",
        aliases: &["yaml", "yml"],
        line_comment: &["#"],
        comment_needs_space: true,
        apostrophe: Apostrophe::String,
        dash_idents: true,
        key_sep: Some(':'),
        yaml_sigils: true,
        keywords: &[YAML_KW],
        ..BASE
    },
    Lang {
        name: "TOML",
        aliases: &["toml"],
        line_comment: &["#"],
        comment_needs_space: true,
        apostrophe: Apostrophe::String,
        triple_quotes: true,
        dash_idents: true,
        key_sep: Some('='),
        section_lines: true,
        keywords: &[TOML_KW],
        ..BASE
    },
    Lang {
        name: "INI",
        aliases: &["ini", "cfg", "properties"],
        line_comment: &["#", ";"],
        comment_needs_space: true,
        dash_idents: true,
        key_sep: Some('='),
        section_lines: true,
        ..BASE
    },
    CSS,
    Lang { name: "SCSS", aliases: &["scss", "less"], line_comment: &["//"], dollar_vars: true, ..CSS },
    MARKUP,
    Lang { name: "XML", aliases: &["xml", "xsd", "xsl", "xslt", "plist", "csproj"], ..MARKUP },
    Lang { name: "SVG", aliases: &["svg"], ..MARKUP },
    Lang { name: "Markdown", aliases: &["markdown", "md"], mode: Mode::Markdown, ..BASE },
    Lang { name: "AsciiDoc", aliases: &["asciidoc", "adoc", "asc"], mode: Mode::AsciiDoc, ..BASE },
];

/// The language named `name` (a name or file extension, any case, with or without a leading dot).
pub(super) fn find(name: &str) -> Option<&'static Lang> {
    let wanted = name.trim().trim_start_matches('.').to_lowercase();
    LANGS.iter().find(|l| l.aliases.contains(&wanted.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_alias_selects_two_languages() {
        let mut seen = std::collections::HashSet::new();
        for alias in LANGS.iter().flat_map(|l| l.aliases.iter()) {
            assert!(seen.insert(*alias), "{alias} is listed twice");
        }
    }
}
