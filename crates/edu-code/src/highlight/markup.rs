//! The `Markup` (HTML, XML, SVG), `Markdown` and `AsciiDoc` modes.
//!
//! Markup is read tag by tag; Markdown and AsciiDoc line by line, because their structure is in
//! how a line starts. Code inside them (`<script>`, `<style>`, fenced blocks, `[source,lang]`
//! listings) is handed to the lexer of its own language through `Lexer::embed`.

use super::Class;
use super::lang::{self, Lang};
use super::lexer::{Lexer, ident_char, ident_start};

/// The fence of a Markdown code block opening a line: its character and length.
fn fence(trimmed: &str) -> Option<(char, usize)> {
    let ch = trimmed.chars().next().filter(|c| *c == '`' || *c == '~')?;
    let n = trimmed.chars().take_while(|c| *c == ch).count();
    (n >= 3).then_some((ch, n))
}

/// A line made only of `ch`, at least `min` times (trailing blanks allowed).
fn only(line: &str, ch: char, min: usize) -> bool {
    let line = line.trim_end();
    line.chars().count() >= min && line.chars().all(|c| c == ch)
}

impl Lexer {
    /// The current line, from the cursor, as a `String`.
    fn line(&self) -> String {
        self.c[self.i..self.i + self.rest_of_line()].iter().collect()
    }

    /// Offset from the cursor of the start of the first later line for which `pred` holds.
    fn find_line(&self, pred: impl Fn(&str) -> bool) -> Option<usize> {
        let mut p = self.i + self.rest_of_line() + 1;
        while p < self.c.len() {
            let end = self.c[p..].iter().position(|&c| c == '\n').map_or(self.c.len(), |k| p + k);
            let line: String = self.c[p..end].iter().collect();
            if pred(&line) {
                return Some(p - self.i);
            }
            p = end + 1;
        }
        None
    }

    /// A block: the opening line as `Meta`, the body coloured as `body` up to the first line for
    /// which `closes` holds (or to the end), and that closing line as `Meta`.
    fn block(&mut self, body: Option<&'static Lang>, closes: impl Fn(&str) -> bool) {
        let open = self.rest_of_line();
        let close = self.find_line(closes);
        self.emit(Class::Meta, open);
        if self.at(0) == Some('\n') {
            self.emit(Class::Plain, 1);
        }
        match close {
            Some(at) => {
                self.embed(at.saturating_sub(open + 1), body);
                let n = self.rest_of_line();
                self.emit(Class::Meta, n);
            }
            None => self.embed(self.c.len() - self.i, body),
        }
    }

    fn newline(&mut self) {
        if self.at(0) == Some('\n') {
            self.emit(Class::Plain, 1);
        }
    }

    // ---- HTML, XML, SVG ----

    pub(super) fn markup(&mut self) {
        while let Some(ch) = self.at(0) {
            if self.starts_with("<!--") {
                let n = self.through(4, "-->");
                self.emit(Class::Comment, n);
            } else if self.starts_with("<![CDATA[") {
                let n = self.through(9, "]]>");
                self.emit(Class::String, n);
            } else if ch == '<' && matches!(self.at(1), Some('!' | '?')) {
                let n = self.through(2, ">");
                self.emit(Class::Meta, n);
            } else if ch == '<' && self.at(1).is_some_and(|c| c == '/' || c.is_alphabetic()) {
                self.tag();
            } else if ch == '&' {
                let n = self.c[self.i + 1..].iter().take(10).position(|&c| c == ';').filter(|&k| k > 0).map_or(1, |k| k + 2);
                let entity = n > 1 && self.c[self.i + 1..self.i + n - 1].iter().all(|&c| c.is_alphanumeric() || c == '#');
                self.emit(if entity { Class::Number } else { Class::Plain }, if entity { n } else { 1 });
            } else {
                let n = self.c[self.i..].iter().take_while(|&&c| c != '<' && c != '&').count();
                self.emit(Class::Plain, n);
            }
        }
    }

    /// One tag with its attributes; the body of `<script>` and `<style>` in its own language.
    fn tag(&mut self) {
        let closing = self.at(1) == Some('/');
        self.emit(Class::Plain, if closing { 2 } else { 1 });
        let n = self.c[self.i..].iter().take_while(|&&c| ident_char(c) || "-:.".contains(c)).count();
        let name: String = self.c[self.i..self.i + n].iter().collect::<String>().to_lowercase();
        if n > 0 {
            self.emit(Class::Keyword, n);
        }
        let mut value_next = false;
        loop {
            match self.at(0) {
                None => return,
                Some('>') => {
                    self.emit(Class::Plain, 1);
                    break;
                }
                Some('/') if self.at(1) == Some('>') => {
                    self.emit(Class::Plain, 2);
                    return;
                }
                Some('=') => {
                    self.emit(Class::Plain, 1);
                    value_next = true;
                }
                Some(c) if c.is_whitespace() || c == '/' => self.emit(Class::Plain, 1),
                Some(q @ ('"' | '\'')) => {
                    let n = self.through(1, &q.to_string());
                    self.emit(Class::String, n);
                    value_next = false;
                }
                Some(_) => {
                    let n = self.c[self.i..].iter().take_while(|&&c| !c.is_whitespace() && !"=>/\"'".contains(c)).count();
                    self.emit(if value_next { Class::String } else { Class::Type }, n);
                    value_next = false;
                }
            }
        }
        let body = match name.as_str() {
            "script" => lang::find("javascript"),
            "style" => lang::find("css"),
            _ => return,
        };
        if !closing {
            let end = format!("</{name}");
            let n = (0..self.c.len() - self.i)
                .find(|&k| end.chars().enumerate().all(|(j, e)| self.at(k + j).is_some_and(|c| c.to_ascii_lowercase() == e)))
                .unwrap_or(self.c.len() - self.i);
            self.embed(n, body);
        }
    }

    // ---- Markdown ----

    pub(super) fn markdown(&mut self) {
        while self.i < self.c.len() {
            let line = self.line();
            let trimmed = line.trim_start();
            let indent = line.chars().count() - trimmed.chars().count();
            let hashes = trimmed.chars().take_while(|c| *c == '#').count();
            if let Some((ch, n)) = fence(trimmed) {
                let info: String = trimmed.chars().skip(n).collect();
                let body = info.split(|c: char| c.is_whitespace() || c == '{' || c == ',').find(|w| !w.is_empty()).and_then(lang::find);
                self.block(body, |l| fence(l.trim_start()).is_some_and(|(c, m)| c == ch && m >= n) && l.trim().chars().all(|c| c == ch));
            } else if (1..=6).contains(&hashes) && trimmed.chars().nth(hashes).is_none_or(char::is_whitespace) {
                self.emit(Class::Keyword, line.chars().count());
            } else if trimmed.starts_with('>') {
                self.emit(Class::Comment, line.chars().count());
            } else if ['-', '*', '_']
                .iter()
                .any(|&c| trimmed.chars().filter(|x| !x.is_whitespace()).all(|x| x == c) && trimmed.matches(c).count() >= 3)
            {
                self.emit(Class::Meta, line.chars().count());
            } else {
                if indent > 0 {
                    self.emit(Class::Plain, indent);
                }
                self.list_marker(trimmed, &['-', '*', '+']);
                let end = self.i + self.rest_of_line();
                self.inline(end, false);
            }
            self.newline();
        }
    }

    /// A list marker (`- `, `* `, `1. `, `2) `) at the cursor, as `Meta`.
    fn list_marker(&mut self, trimmed: &str, bullets: &[char]) {
        let first = trimmed.chars().next();
        let run = trimmed.chars().take_while(|c| Some(*c) == first).count();
        let digits = trimmed.chars().take_while(char::is_ascii_digit).count();
        let n = if first.is_some_and(|c| bullets.contains(&c)) && trimmed.chars().nth(run).is_some_and(char::is_whitespace) {
            run
        } else if digits > 0
            && matches!(trimmed.chars().nth(digits), Some('.' | ')'))
            && trimmed.chars().nth(digits + 1).is_some_and(char::is_whitespace)
        {
            digits + 1
        } else {
            0
        };
        if n > 0 {
            self.emit(Class::Meta, n);
        }
    }

    /// Offset of the first `pat` from `skip` characters ahead and before `end`.
    fn find_before(&self, skip: usize, pat: &str, end: usize) -> Option<usize> {
        let len = pat.chars().count();
        (skip..end.saturating_sub(self.i).saturating_sub(len - 1)).find(|&k| pat.chars().enumerate().all(|(j, p)| self.at(k + j) == Some(p)))
    }

    /// Inline markup up to `end`: code spans, emphasis, links, tags; AsciiDoc adds `{attr}`,
    /// `<<xref>>` and bare URLs.
    fn inline(&mut self, end: usize, asciidoc: bool) {
        while self.i < end {
            let Some(ch) = self.at(0) else { return };
            if ch == '`' {
                let n = self.c[self.i..end].iter().take_while(|&&c| c == '`').count();
                let ticks: String = "`".repeat(n);
                match self.find_before(n, &ticks, end) {
                    Some(k) => self.emit(Class::String, k + n),
                    None => self.emit(Class::Plain, n),
                }
            } else if (ch == '*' || ch == '_') && !(ch == '_' && self.prev().is_some_and(ident_char)) {
                let n = self.c[self.i..end].iter().take_while(|&&c| c == ch).count().min(3);
                let mark: String = ch.to_string().repeat(n);
                match self.find_before(n + 1, &mark, end).filter(|_| self.at(n).is_some_and(|c| !c.is_whitespace())) {
                    Some(k) => self.emit(Class::Type, k + n),
                    None => self.emit(Class::Plain, n),
                }
            } else if !asciidoc && ch == '[' {
                let link = self
                    .find_before(1, "]", end)
                    .filter(|&k| self.at(k + 1) == Some('('))
                    .and_then(|k| self.find_before(k + 2, ")", end).map(|m| (k, m)));
                match link {
                    Some((k, m)) => {
                        self.emit(Class::Function, k + 1);
                        self.emit(Class::String, m - k);
                    }
                    None => self.emit(Class::Plain, 1),
                }
            } else if self.starts_with("<!--") {
                let n = self.through(4, "-->");
                self.emit(Class::Comment, n);
            } else if asciidoc && self.starts_with("<<") {
                let n = self.find_before(2, ">>", end).map_or(2, |k| k + 2);
                self.emit(if n > 2 { Class::Function } else { Class::Plain }, n);
            } else if ch == '<' && self.at(1).is_some_and(|c| c.is_alphabetic() || c == '/') {
                let n = self.find_before(1, ">", end).map_or(1, |k| k + 1);
                self.emit(if n > 1 { Class::Meta } else { Class::Plain }, n);
            } else if asciidoc && ch == '{' && self.at(1).is_some_and(ident_start) {
                let n = self.find_before(1, "}", end).map_or(1, |k| k + 1);
                self.emit(if n > 1 { Class::Type } else { Class::Plain }, n);
            } else if asciidoc && (self.starts_with("https://") || self.starts_with("http://")) {
                let n = self.c[self.i..end].iter().take_while(|&&c| !c.is_whitespace() && c != '[').count();
                self.emit(Class::String, n);
            } else {
                let n = self.c[self.i..end].iter().skip(1).take_while(|&&c| !"`*_[<{h".contains(c)).count() + 1;
                self.emit(Class::Plain, n);
            }
        }
    }

    // ---- AsciiDoc ----

    pub(super) fn asciidoc(&mut self) {
        const ADMONITIONS: [&str; 5] = ["NOTE:", "TIP:", "IMPORTANT:", "WARNING:", "CAUTION:"];
        while self.i < self.c.len() {
            let line = self.line();
            let len = line.chars().count();
            let first = line.chars().next();
            let equals = line.chars().take_while(|c| *c == '=').count();
            if only(&line, '/', 4) {
                let delim = line.trim_end().to_string();
                let n = self.find_line(|l| l.trim_end() == delim).map_or(self.c.len() - self.i, |k| k + delim.chars().count());
                self.emit(Class::Comment, n);
            } else if line.starts_with("//") {
                self.emit(Class::Comment, len);
            } else if only(&line, '-', 4) || only(&line, '.', 4) {
                let delim = line.trim_end().to_string();
                let body = if first == Some('-') { self.pending.take() } else { None };
                self.block(body, |l| l.trim_end() == delim);
            } else if let Some((ch, n)) = fence(&line) {
                let info: String = line.chars().skip(n).collect();
                let body = lang::find(info.trim()).or(self.pending.take());
                self.block(body, |l| fence(l).is_some_and(|(c, m)| c == ch && m >= n));
            } else if first == Some('[') && line.trim_end().ends_with(']') {
                let inner = line.trim().trim_start_matches('[').trim_end_matches(']');
                let mut parts = inner.split(',');
                if matches!(parts.next(), Some("source" | "")) {
                    self.pending = parts.next().and_then(lang::find);
                }
                self.emit(Class::Meta, len);
            } else if (1..=6).contains(&equals) && line.chars().nth(equals) == Some(' ') {
                self.emit(Class::Keyword, len);
            } else if first == Some(':') && line[1..].contains(':') {
                let k = line[1..].find(':').map_or(len, |k| line[..k + 2].chars().count());
                self.emit(Class::Type, k);
                let end = self.i + self.rest_of_line();
                self.inline(end, true);
            } else if first == Some('.') && line.chars().nth(1).is_some_and(|c| !c.is_whitespace() && c != '.') {
                self.emit(Class::Function, len);
            } else if let Some(word) = ADMONITIONS.iter().find(|w| line.starts_with(**w)) {
                self.emit(Class::Keyword, word.len());
                let end = self.i + self.rest_of_line();
                self.inline(end, true);
            } else if line.find("::").is_some_and(|k| k > 0 && line[..k].chars().all(ident_char)) {
                self.emit(Class::Function, len);
            } else if ['=', '*', '_', '+'].iter().any(|&c| only(&line, c, 4)) || line.trim_end() == "|===" {
                self.emit(Class::Meta, len);
            } else {
                let trimmed = line.trim_start();
                let indent = len - trimmed.chars().count();
                if indent > 0 {
                    self.emit(Class::Plain, indent);
                }
                self.list_marker(trimmed, &['*', '.', '-']);
                let end = self.i + self.rest_of_line();
                self.inline(end, true);
            }
            self.newline();
        }
    }
}
