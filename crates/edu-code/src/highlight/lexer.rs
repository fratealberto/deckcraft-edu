//! The lexer core and the `Code`/`Css` modes. Markup modes live in `markup.rs`.
//!
//! The lexer walks a `Vec<char>` with an index and emits `(Class, text)` runs that, joined, give
//! back the input exactly. Every branch consumes at least one character (`emit` enforces it), so
//! no input can stall it; embedded languages nest at most [`MAX_DEPTH`] deep.

use super::Class;
use super::lang::{Apostrophe, Lang, Mode};

/// How deep embedded code may nest (Markdown fence → HTML → `<script>`).
const MAX_DEPTH: u8 = 3;

pub(super) fn ident_start(c: char) -> bool {
    c.is_alphabetic() || c == '_'
}

pub(super) fn ident_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Tokens of `text` in `lang`.
pub(super) fn lex(text: &str, lang: &'static Lang) -> Vec<(Class, String)> {
    Lexer::new(text.chars().collect(), lang, 0).run()
}

pub(super) struct Lexer {
    pub c: Vec<char>,
    pub i: usize,
    pub lang: &'static Lang,
    out: Vec<(Class, String)>,
    depth: u8,
    /// CSS: the open `{` blocks, `true` for an at-rule's block (`@media {…}` holds rules, not
    /// declarations).
    blocks: Vec<bool>,
    /// CSS: the current block header starts with an at-rule.
    at_rule: bool,
    /// AsciiDoc: the language of the next listing block, from `[source,lang]`.
    pub pending: Option<&'static Lang>,
}

impl Lexer {
    fn new(c: Vec<char>, lang: &'static Lang, depth: u8) -> Self {
        Lexer { c, i: 0, lang, out: Vec::new(), depth, blocks: Vec::new(), at_rule: false, pending: None }
    }

    fn run(mut self) -> Vec<(Class, String)> {
        match self.lang.mode {
            Mode::Code | Mode::Css => self.code(),
            Mode::Markup => self.markup(),
            Mode::Markdown => self.markdown(),
            Mode::AsciiDoc => self.asciidoc(),
        }
        self.out
    }

    pub fn at(&self, k: usize) -> Option<char> {
        self.c.get(self.i + k).copied()
    }

    pub fn prev(&self) -> Option<char> {
        self.i.checked_sub(1).and_then(|k| self.c.get(k)).copied()
    }

    pub fn starts_with(&self, s: &str) -> bool {
        s.chars().enumerate().all(|(k, ch)| self.at(k) == Some(ch))
    }

    fn push(&mut self, class: Class, text: &str) {
        match self.out.last_mut() {
            Some((last, run)) if *last == class => run.push_str(text),
            _ => self.out.push((class, text.to_string())),
        }
    }

    /// Emit the next `n` characters (at least one, fewer at the end) as `class`.
    pub fn emit(&mut self, class: Class, n: usize) {
        let end = (self.i + n.max(1)).min(self.c.len());
        let text: String = self.c[self.i..end].iter().collect();
        self.i = end;
        self.push(class, &text);
    }

    /// Emit the next `n` characters coloured as `lang`, or as a string when there is none (or the
    /// nesting is too deep).
    pub fn embed(&mut self, n: usize, lang: Option<&'static Lang>) {
        let end = (self.i + n).min(self.c.len());
        match lang.filter(|_| self.depth < MAX_DEPTH) {
            Some(lang) if end > self.i => {
                let sub = Lexer::new(self.c[self.i..end].to_vec(), lang, self.depth + 1).run();
                for (class, text) in sub {
                    self.push(class, &text);
                }
                self.i = end;
            }
            _ if end > self.i => self.emit(Class::String, end - self.i),
            _ => {}
        }
    }

    /// Characters from here to the end of the line (the line break excluded).
    pub fn rest_of_line(&self) -> usize {
        self.c[self.i..].iter().position(|&ch| ch == '\n').unwrap_or(self.c.len() - self.i)
    }

    /// Characters from here through the first `end` after `skip` characters, or to the end.
    pub fn through(&self, skip: usize, end: &str) -> usize {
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
    pub fn string_len(&self, skip: usize, quote: char) -> usize {
        let mut k = skip + 1;
        while let Some(ch) = self.at(k) {
            if Some(ch) == self.lang.escape {
                k += 2;
            } else if ch == '\n' && quote != '`' {
                return k;
            } else if ch == quote {
                return k + 1;
            } else {
                k += 1;
            }
        }
        self.c.len() - self.i
    }

    pub fn at_line_start(&self) -> bool {
        self.c[..self.i].iter().rev().take_while(|&&ch| ch != '\n').all(|ch| ch.is_whitespace())
    }

    /// Length of the identifier starting `skip` characters ahead.
    fn ident_len(&self, skip: usize) -> usize {
        self.c[(self.i + skip).min(self.c.len())..].iter().take_while(|&&c| ident_char(c) || (self.lang.dash_idents && c == '-')).count()
    }

    fn code(&mut self) {
        while let Some(ch) = self.at(0) {
            let lang = self.lang;
            let css = lang.mode == Mode::Css;
            let blank_before = self.prev().is_none_or(char::is_whitespace);
            if lang.hash_directive && ch == '#' && self.at_line_start() {
                let n = self.rest_of_line();
                self.emit(Class::Meta, n);
            } else if (lang.section_lines && ch == '[' && self.at_line_start())
                || (lang.rust_attributes && ch == '#' && matches!(self.at(1), Some('[' | '!')))
            {
                let n = self.through(1, "]").min(self.rest_of_line());
                self.emit(Class::Meta, n);
            } else if let Some(q) = self.at(1).filter(|q| lang.here_strings && ch == '@' && matches!(q, '"' | '\'')) {
                let n = self.through(2, &format!("{q}@"));
                self.emit(Class::String, n);
            } else if let Some((open, close)) = lang.block_comment.filter(|(open, _)| self.starts_with(open)) {
                let n = self.through(open.chars().count(), close);
                self.emit(Class::Comment, n);
            } else if lang.line_comment.iter().any(|m| self.starts_with(m)) && (blank_before || !lang.comment_needs_space) {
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
            } else if lang.dollar_vars && ch == '$' {
                let n = self.variable_len();
                self.emit(if n > 1 { Class::Type } else { Class::Plain }, n);
            } else if lang.dash_options && ch == '-' && blank_before && self.at(1).is_some_and(|c| c.is_alphabetic() || c == '-') {
                let n = 1 + self.c[self.i + 1..].iter().take_while(|&&c| ident_char(c) || c == '-').count();
                self.emit(Class::Meta, n);
            } else if lang.yaml_sigils && (self.starts_with("---") || self.starts_with("...")) && self.at_line_start() {
                self.emit(Class::Meta, 3);
            } else if lang.yaml_sigils && matches!(ch, '&' | '*' | '!') && blank_before && self.at(1).is_some_and(|c| !c.is_whitespace()) {
                let n = self.c[self.i..].iter().take_while(|c| !c.is_whitespace() && **c != ',').count();
                self.emit(Class::Meta, n);
            } else if css && !self.in_declarations() && matches!(ch, '.' | '#') && self.at(1).is_some_and(|c| ident_start(c) || c == '-') {
                let n = 1 + self.ident_len(1);
                self.emit(Class::Function, n);
            } else if css && ch == '#' && self.at(1).is_some_and(|c| c.is_ascii_hexdigit()) {
                let n = 1 + self.c[self.i + 1..].iter().take_while(|c| c.is_ascii_alphanumeric()).count();
                self.emit(Class::Number, n);
            } else if css && self.starts_with("!important") {
                self.emit(Class::Meta, 10);
            } else if lang.at_meta && ch == '@' && self.at(1).is_some_and(ident_start) {
                let n = 1 + self.c[self.i + 1..].iter().take_while(|&&c| ident_char(c) || c == '.' || (css && c == '-')).count();
                self.at_rule = css;
                self.emit(Class::Meta, n);
            } else if ch.is_ascii_digit() || (ch == '.' && self.at(1).is_some_and(|c| c.is_ascii_digit())) {
                let n = self.number_len();
                self.emit(Class::Number, n);
            } else if ident_start(ch) {
                self.identifier();
            } else {
                match ch {
                    '{' => {
                        self.blocks.push(self.at_rule);
                        self.at_rule = false;
                    }
                    '}' => {
                        self.blocks.pop();
                        self.at_rule = false;
                    }
                    ';' => self.at_rule = false,
                    _ => {}
                }
                self.emit(Class::Plain, 1);
            }
        }
    }

    /// CSS: inside a rule's `{…}`, where `name:` is a property rather than a selector.
    fn in_declarations(&self) -> bool {
        self.blocks.last() == Some(&false)
    }

    fn apostrophe_opens_string(&self) -> bool {
        match self.lang.apostrophe {
            Apostrophe::String => true,
            Apostrophe::Char | Apostrophe::Plain => false,
            Apostrophe::Transpose => !self.prev().is_some_and(|c| ident_char(c) || ")]}'.".contains(c)),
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

    /// Length of a shell variable here: `${…}`, `$name`, `$env:Path`, `$1`, `$?`; 1 for a lone `$`.
    fn variable_len(&self) -> usize {
        match self.at(1) {
            Some('{') => self.through(2, "}").min(self.rest_of_line()),
            Some(c) if ident_start(c) => {
                let mut k = 1;
                while let Some(c) = self.at(k) {
                    if ident_char(c) || (c == ':' && self.at(k + 1).is_some_and(ident_start)) {
                        k += 1;
                    } else {
                        break;
                    }
                }
                k
            }
            Some(c) if c.is_ascii_digit() || "?$#@!*-".contains(c) => 2,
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
        let lang = self.lang;
        let n = self.ident_len(0);
        let word: String = self.c[self.i..self.i + n].iter().collect();
        let next = self.at(n);
        // `f"…"`, `r'…'`, `b"…"`: the prefix belongs to the string.
        if let Some(q) = next.filter(|&q| q == '"' || q == '\'')
            && lang.string_prefixes.contains(&word.to_lowercase().as_str())
        {
            let len = self.string_len(n, q);
            self.emit(Class::String, len);
            return;
        }
        // The first character after the word on this line that is not a space or tab.
        let gap = self.c[self.i + n..].iter().take_while(|c| **c == ' ' || **c == '\t').count();
        let after = self.at(n + gap);
        let is_key = lang.key_sep.is_some_and(|sep| after == Some(sep) && (sep != ':' || self.at(n + gap + 1).is_none_or(char::is_whitespace)));
        let key = if lang.case_insensitive { word.to_lowercase() } else { word.clone() };
        let class = if lang.mode == Mode::Css {
            if !self.in_declarations() {
                Class::Keyword
            } else if after == Some(':') {
                Class::Type
            } else if after == Some('(') {
                Class::Function
            } else {
                Class::Plain
            }
        } else if is_key {
            Class::Type
        } else if lang.keywords.iter().any(|list| list.contains(&key.as_str())) {
            Class::Keyword
        } else if lang.types.contains(&key.as_str()) {
            Class::Type
        } else if after == Some('(') || (lang.rust_attributes && next == Some('!')) || (lang.dash_idents && word.contains('-')) {
            Class::Function
        } else if lang.key_sep.is_none() && word.starts_with(|c: char| c.is_uppercase()) {
            Class::Type
        } else {
            Class::Plain
        };
        self.emit(class, n);
    }
}
