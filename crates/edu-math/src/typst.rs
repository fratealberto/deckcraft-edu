//! # typst — Typst math notation → [`Node`] tree
//!
//! ## What it does
//! Reads the part of Typst's math notation that papers need (D-077): single letters are variables,
//! longer names are symbols (`alpha`, `arrow.r`), operators (`sin`) or functions (`frac(a, b)`);
//! `a/b` is a fraction of the units around the slash; `_` and `^` attach scripts; brackets that
//! pair up grow with what they hold; `"text"` is upright text; `\` breaks a display line and `&`
//! aligns lines. Anything else is an error naming what was not understood, so the caller can show
//! the source instead (rule 15).
//!
//! ## Rust concepts used here
//! - A recursive-descent parser over a `Vec<char>` with a cursor; each method returns
//!   `Result<…, Error>` and `?` stops at the first error.
//! - `matches!(x, a | b)` tests a value against patterns without a full `match`.

use crate::Error;
use crate::ast::{Align, Class, Mark, Node, Style};
use crate::symbols;

/// Parse `src` (Typst math, without the `$`).
pub fn parse(src: &str) -> Result<Node, Error> {
    let mut p = Parser { s: src.chars().collect(), i: 0, nest: 0 };
    let mut lines: Vec<Vec<Node>> = Vec::new();
    let mut cells: Vec<Node> = Vec::new();
    loop {
        let (row, end) = p.row(Ctx::Top)?;
        cells.push(row_or_one(row));
        match end {
            End::Amp => {}
            End::Break => lines.push(std::mem::take(&mut cells)),
            End::Eof => {
                lines.push(cells);
                break;
            }
            End::Close(c) => return Err(Error(format!("`{c}` closes nothing"))),
            End::Comma | End::Semi => return Err(Error("unexpected `,` or `;`".into())),
        }
    }
    // A line break at the very end adds nothing.
    if lines.len() > 1 && lines.last().is_some_and(|l| l.iter().all(|c| matches!(c, Node::Row(r) if r.is_empty()))) {
        lines.pop();
    }
    Ok(match lines.len() {
        1 if lines[0].len() == 1 => lines.remove(0).remove(0),
        _ => Node::Lines(lines),
    })
}

/// Where a row stops.
#[derive(Clone, Copy, Debug, PartialEq)]
enum End {
    Eof,
    Close(char),
    Comma,
    Semi,
    Amp,
    Break,
}

/// What surrounds the row being read.
#[derive(Clone, Copy, PartialEq)]
enum Ctx {
    Top,
    /// Inside a bracket pair.
    Group,
    /// A function's argument.
    Arg,
}

struct Parser {
    s: Vec<char>,
    i: usize,
    /// Rows open inside each other, at most [`crate::MAX_NEST`], so hostile input cannot exhaust the stack.
    nest: usize,
}

fn err(msg: impl Into<String>) -> Error {
    Error(msg.into())
}

/// `node` without the parentheses around it (Typst drops them from fraction and script operands).
fn unparen(node: Node) -> Node {
    match node {
        Node::Delim { open: Some('('), close: Some(')'), body } => *body,
        other => other,
    }
}

/// A cases row split at its alignment points into cells.
fn columns(cell: Node) -> Vec<Node> {
    let Node::Row(items) = cell else { return vec![cell] };
    let mut out = vec![Vec::new()];
    for item in items {
        match item {
            Node::AlignPoint => out.push(Vec::new()),
            n => {
                if let Some(last) = out.last_mut() {
                    last.push(n);
                }
            }
        }
    }
    out.into_iter().map(row_or_one).collect()
}

/// The delimiter `node` is when it opens (or closes) an `lr` group.
fn edge(node: &Node, open: bool) -> Option<char> {
    let Node::Sym { text, .. } = node else { return None };
    let mut chars = text.chars();
    let c = chars.next()?;
    let fits = if open { symbols::is_open(c) } else { symbols::is_close(c) };
    (chars.next().is_none() && (fits || matches!(c, '|' | '‖'))).then_some(c)
}

fn row_or_one(mut nodes: Vec<Node>) -> Node {
    if nodes.len() == 1 { nodes.remove(0) } else { Node::Row(nodes) }
}

impl Parser {
    fn peek(&self) -> Option<char> {
        self.s.get(self.i).copied()
    }

    fn at(&self, k: usize) -> Option<char> {
        self.s.get(self.i + k).copied()
    }

    fn skip_ws(&mut self) {
        while self.peek().is_some_and(char::is_whitespace) {
            self.i += 1;
        }
    }

    fn starts(&self, text: &str) -> bool {
        text.chars().enumerate().all(|(k, c)| self.at(k) == Some(c))
    }

    /// Items up to the end of the row.
    fn row(&mut self, ctx: Ctx) -> Result<(Vec<Node>, End), Error> {
        if self.nest >= crate::MAX_NEST {
            return Err(err("the formula is nested too deeply"));
        }
        self.nest += 1;
        let row = self.row_items(ctx);
        self.nest -= 1;
        row
    }

    fn row_items(&mut self, ctx: Ctx) -> Result<(Vec<Node>, End), Error> {
        let mut out = Vec::new();
        loop {
            self.skip_ws();
            let Some(c) = self.peek() else {
                return if ctx == Ctx::Top { Ok((out, End::Eof)) } else { Err(err("a bracket or an argument list is not closed")) };
            };
            match c {
                ')' | ']' | '}' if ctx != Ctx::Top => {
                    self.i += 1;
                    return Ok((out, End::Close(c)));
                }
                ',' if ctx == Ctx::Arg => {
                    self.i += 1;
                    return Ok((out, End::Comma));
                }
                ';' if ctx == Ctx::Arg => {
                    self.i += 1;
                    return Ok((out, End::Semi));
                }
                '&' if ctx == Ctx::Top => {
                    self.i += 1;
                    return Ok((out, End::Amp));
                }
                // In a function's arguments (cases) `&` is an alignment point.
                '&' => {
                    self.i += 1;
                    out.push(Node::AlignPoint);
                }
                '\\' if self.at(1).is_none_or(char::is_whitespace) => {
                    self.i += 1;
                    if ctx == Ctx::Top {
                        return Ok((out, End::Break));
                    }
                    // A break inside an argument (a subscript of several lines) stacks them.
                    let (rest, end) = self.row(ctx)?;
                    let lines = vec![vec![Node::Row(std::mem::take(&mut out))], vec![Node::Row(rest)]];
                    return Ok((vec![Node::Lines(lines)], end));
                }
                _ => out.push(self.fraction()?),
            }
        }
    }

    /// Units joined by `/`.
    fn fraction(&mut self) -> Result<Node, Error> {
        let mut left = self.attached()?;
        // `a/b/c` nests to the left: a long chain is as deep as nested brackets.
        for _ in 0..=crate::MAX_NEST {
            let save = self.i;
            self.skip_ws();
            if self.peek() == Some('/') {
                self.i += 1;
                self.skip_ws();
                let right = self.attached()?;
                left = Node::Frac { num: Box::new(unparen(left)), den: Box::new(unparen(right)), line: true };
            } else {
                self.i = save;
                return Ok(left);
            }
        }
        Err(err("the formula is nested too deeply"))
    }

    /// A primary with its scripts and primes.
    fn attached(&mut self) -> Result<Node, Error> {
        let base = self.primary()?;
        let (mut sub, mut sup): (Option<Node>, Option<Vec<Node>>) = (None, None);
        loop {
            match self.peek() {
                Some('_') => {
                    self.i += 1;
                    sub = Some(self.script()?);
                }
                Some('^') => {
                    self.i += 1;
                    let s = self.script()?;
                    sup.get_or_insert_with(Vec::new).push(s);
                }
                Some('\'') => {
                    self.i += 1;
                    sup.get_or_insert_with(Vec::new).insert(0, Node::sym("′", Class::Ord));
                }
                _ => break,
            }
        }
        if sub.is_none() && sup.is_none() {
            return Ok(base);
        }
        Ok(Node::Scripts { base: Box::new(base), sub: sub.map(Box::new), sup: sup.map(|s| Box::new(row_or_one(s))) })
    }

    /// The operand of `_` or `^`: a unit, its parentheses dropped; a sign may lead it (`x^-1`).
    fn script(&mut self) -> Result<Node, Error> {
        if let Some(sign @ ('-' | '+')) = self.peek() {
            self.i += 1;
            let rest = self.primary()?;
            let sign = if sign == '-' { "−" } else { "+" };
            return Ok(Node::Row(vec![Node::sym(sign, Class::Ord), unparen(rest)]));
        }
        Ok(unparen(self.primary()?))
    }

    fn primary(&mut self) -> Result<Node, Error> {
        self.skip_ws();
        let Some(c) = self.peek() else { return Err(err("something is missing at the end")) };
        if c.is_ascii_alphabetic() {
            return self.word();
        }
        if c.is_ascii_digit() {
            let start = self.i;
            while self.peek().is_some_and(|d| d.is_ascii_digit()) || (self.peek() == Some('.') && self.at(1).is_some_and(|d| d.is_ascii_digit())) {
                self.i += 1;
            }
            return Ok(Node::sym(self.s[start..self.i].iter().collect::<String>(), Class::Ord));
        }
        if c == '"' {
            return Ok(Node::Text(self.string()?));
        }
        if c == '\\' {
            self.i += 1;
            let Some(e) = self.peek() else { return Err(err("`\\` at the end")) };
            self.i += 1;
            let class = if symbols::is_open(e) {
                Class::Open
            } else if symbols::is_close(e) {
                Class::Close
            } else {
                symbols::char_class(e)
            };
            return Ok(Node::sym(e.to_string(), class));
        }
        if c == '#' {
            self.i += 1;
            let word = self.ident();
            return match word.as_str() {
                "none" => Ok(Node::Row(vec![])),
                "true" | "false" => Ok(Node::sym(word, Class::Ord)),
                _ => Err(err(format!("`#{word}` is not supported in formulas"))),
            };
        }
        if let Some((text, sym, class)) = symbols::SHORTHANDS.iter().find(|(t, ..)| self.starts(t)) {
            // `||` around a body is a norm, not a symbol.
            if *text != "||" || !self.pairs_up('|') {
                self.i += text.chars().count();
                return Ok(Node::sym(*sym, *class));
            }
        }
        if matches!(c, '(' | '[' | '{') {
            self.i += 1;
            let (body, end) = self.row(Ctx::Group)?;
            let End::Close(close) = end else { return Err(err(format!("`{c}` is not closed"))) };
            return Ok(Node::Delim { open: Some(c), close: Some(close), body: Box::new(Node::Row(body)) });
        }
        if c == '|' {
            if self.pairs_up('|') {
                return self.bars();
            }
            self.i += 1;
            return Ok(Node::sym("|", Class::Ord));
        }
        self.i += 1;
        Ok(match c {
            '-' => Node::sym("−", Class::Bin),
            '*' => Node::sym("∗", Class::Bin),
            ')' | ']' | '}' => Node::sym(c.to_string(), Class::Close),
            _ => Node::sym(c.to_string(), symbols::char_class(c)),
        })
    }

    /// Whether a second `bar` follows at this nesting depth before the row ends.
    fn pairs_up(&self, bar: char) -> bool {
        let double = bar == '|' && self.starts("||");
        let skip = if double { 2 } else { 1 };
        let mut depth = 0i32;
        let mut k = self.i + skip;
        while let Some(&c) = self.s.get(k) {
            match c {
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' if depth == 0 => return false,
                ')' | ']' | '}' => depth -= 1,
                ',' | ';' | '&' if depth == 0 => return false,
                '|' if depth == 0 => return !double || self.s.get(k + 1) == Some(&'|'),
                _ => {}
            }
            k += 1;
        }
        false
    }

    /// `|x|` or `||x||`: the body between the bars, grown like brackets.
    fn bars(&mut self) -> Result<Node, Error> {
        let double = self.starts("||");
        let (mark, width) = if double { ('‖', 2) } else { ('|', 1) };
        self.i += width;
        let start = self.i;
        let mut depth = 0i32;
        while let Some(c) = self.peek() {
            match c {
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' => depth -= 1,
                '|' if depth == 0 => break,
                _ => {}
            }
            self.i += 1;
        }
        let inner: String = self.s[start..self.i].iter().collect();
        self.i += width;
        let body = match parse(&inner)? {
            Node::Lines(_) => return Err(err("a line break inside bars")),
            n => n,
        };
        Ok(Node::Delim { open: Some(mark), close: Some(mark), body: Box::new(body) })
    }

    fn string(&mut self) -> Result<String, Error> {
        self.i += 1;
        let mut text = String::new();
        loop {
            match self.peek() {
                None => return Err(err("a `\"` text is not closed")),
                Some('"') => {
                    self.i += 1;
                    return Ok(text);
                }
                Some('\\') if self.at(1).is_some() => {
                    text.extend(self.at(1));
                    self.i += 2;
                }
                Some(c) => {
                    text.push(c);
                    self.i += 1;
                }
            }
        }
    }

    /// Letters and digits, with `.name` parts (`arrow.r.double`).
    fn ident(&mut self) -> String {
        let start = self.i;
        while self.peek().is_some_and(|c| c.is_ascii_alphanumeric()) {
            self.i += 1;
        }
        while self.peek() == Some('.') && self.at(1).is_some_and(|c| c.is_ascii_alphabetic()) && self.i - start > 1 {
            self.i += 1;
            while self.peek().is_some_and(|c| c.is_ascii_alphanumeric()) {
                self.i += 1;
            }
        }
        self.s[start..self.i].iter().collect()
    }

    /// A letter (a variable) or a name.
    fn word(&mut self) -> Result<Node, Error> {
        let one = !self.at(1).is_some_and(|c| c.is_ascii_alphabetic());
        if one {
            // `x2` is x times 2: only the letter is taken.
            let c = self.peek().unwrap_or('x');
            self.i += 1;
            return Ok(Node::sym(c.to_string(), Class::Ord));
        }
        let name = self.ident();
        if self.peek() == Some('(')
            && let Some(node) = self.call(&name)?
        {
            return Ok(node);
        }
        if let Some((text, class)) = symbols::name(&name) {
            return Ok(Node::sym(text, class));
        }
        if let Some((_, limits)) = symbols::OPERATORS.iter().find(|(n, _)| *n == name) {
            return Ok(Node::Op { name, limits: *limits });
        }
        if let Some((_, em)) = symbols::SPACES.iter().find(|(n, _)| *n == name) {
            return Ok(Node::Space(*em));
        }
        if let "dif" | "Dif" = name.as_str() {
            // The differential: an upright d after a thin space (`dif x`).
            let letter = if name == "Dif" { "D" } else { "d" };
            let d = Node::Styled { style: Style::Upright, body: Box::new(Node::sym(letter, Class::Ord)) };
            return Ok(Node::Row(vec![Node::Space(1.0 / 6.0), d]));
        }
        Err(err(format!("unknown name `{name}`")))
    }

    /// The arguments of a call: positional rows of cells (`;` starts a row) and named values.
    fn args(&mut self) -> Result<(Vec<Vec<Node>>, Vec<(String, Node)>), Error> {
        self.i += 1;
        let mut rows: Vec<Vec<Node>> = vec![Vec::new()];
        let mut named = Vec::new();
        loop {
            self.skip_ws();
            // `name: value` (not `:=`).
            let save = self.i;
            let key = if self.peek().is_some_and(|c| c.is_ascii_alphabetic()) { Some(self.ident()) } else { None };
            let named_key = match key {
                Some(k) if self.peek() == Some(':') && self.at(1) != Some('=') => {
                    self.i += 1;
                    Some(k)
                }
                _ => {
                    self.i = save;
                    None
                }
            };
            let (value, end) = self.row(Ctx::Arg)?;
            let empty = value.is_empty();
            let value = row_or_one(value);
            match named_key {
                Some(k) => named.push((k, value)),
                None if empty && matches!(end, End::Close(_)) && rows.iter().all(Vec::is_empty) => {}
                None => {
                    if let Some(last) = rows.last_mut() {
                        last.push(value);
                    }
                }
            }
            match end {
                End::Comma => {}
                End::Semi => rows.push(Vec::new()),
                End::Close(')') => break,
                _ => return Err(err("an argument list must end with `)`")),
            }
        }
        if rows.last().is_some_and(Vec::is_empty) && rows.len() > 1 {
            rows.pop();
        }
        Ok((rows, named))
    }

    /// A function call, or `None` when `name` is no function (`sin(x)`: the group follows).
    fn call(&mut self, name: &str) -> Result<Option<Node>, Error> {
        const FUNCTIONS: &[&str] = &[
            "frac",
            "binom",
            "sqrt",
            "root",
            "vec",
            "mat",
            "cases",
            "abs",
            "norm",
            "floor",
            "ceil",
            "lr",
            "attach",
            "op",
            "upright",
            "italic",
            "bold",
            "bb",
            "cal",
            "frak",
            "sans",
            "mono",
            "serif",
            "hat",
            "tilde",
            "macron",
            "dot",
            "dot.double",
            "diaer",
            "arrow",
            "overline",
            "underline",
            "overbrace",
            "underbrace",
            "limits",
            "scripts",
            "display",
            "inline",
            "script",
            "sscript",
        ];
        if !FUNCTIONS.contains(&name) {
            return Ok(None);
        }
        let (rows, named) = self.args()?;
        let flat: Vec<Node> = rows.iter().flatten().cloned().collect();
        let arg = |k: usize| flat.get(k).cloned().ok_or_else(|| err(format!("`{name}` needs more arguments")));
        let b = |n: Node| Box::new(n);
        let delim = |default: (Option<char>, Option<char>)| -> Result<(Option<char>, Option<char>), Error> {
            match named.iter().find(|(k, _)| k == "delim") {
                None => Ok(default),
                Some((_, Node::Row(r))) if r.is_empty() => Ok((None, None)),
                Some((_, Node::Text(t))) => Ok(match t.as_str() {
                    "(" => (Some('('), Some(')')),
                    "[" => (Some('['), Some(']')),
                    "{" => (Some('{'), Some('}')),
                    "|" => (Some('|'), Some('|')),
                    "||" | "‖" => (Some('‖'), Some('‖')),
                    "<" | "⟨" => (Some('⟨'), Some('⟩')),
                    _ => return Err(err(format!("unknown delimiter `{t}`"))),
                }),
                Some(_) => Err(err("`delim` must be a text such as \"[\"")),
            }
        };
        let styled = |style: Style| -> Result<Node, Error> { Ok(Node::Styled { style, body: b(arg(0)?) }) };
        let accent = |mark: Mark| -> Result<Node, Error> { Ok(Node::Accent { body: b(arg(0)?), mark, label: flat.get(1).cloned().map(b) }) };
        Ok(Some(match name {
            "frac" => Node::Frac { num: b(arg(0)?), den: b(arg(1)?), line: true },
            "binom" => {
                let inner = Node::Frac { num: b(arg(0)?), den: b(arg(1)?), line: false };
                Node::Delim { open: Some('('), close: Some(')'), body: b(inner) }
            }
            "sqrt" => Node::Root { index: None, body: b(arg(0)?) },
            "root" => Node::Root { index: Some(b(arg(0)?)), body: b(arg(1)?) },
            "vec" => {
                let (open, close) = delim((Some('('), Some(')')))?;
                Node::Matrix { rows: flat.into_iter().map(|c| vec![c]).collect(), open, close, align: Align::Center }
            }
            "mat" => {
                let (open, close) = delim((Some('('), Some(')')))?;
                Node::Matrix { rows, open, close, align: Align::Center }
            }
            "cases" => {
                let (open, _) = delim((Some('{'), None))?;
                let rows: Vec<Vec<Node>> = flat.into_iter().map(columns).collect();
                // A system of equations (`a + b &= 1`) aligns on its relations.
                let equations = rows.iter().all(|r| r.len() >= 2 && r[1..].iter().step_by(2).all(|c| c.lead() == Class::Rel));
                Node::Matrix { rows, open, close: None, align: if equations { Align::Relations } else { Align::Left } }
            }
            "lr" => {
                // `lr(⟨a, b⟩)`: commas inside are text; the first and last atoms are the delimiters.
                let mut items: Vec<Node> = Vec::new();
                for (k, part) in flat.into_iter().enumerate() {
                    if k > 0 {
                        items.push(Node::sym(",", Class::Punct));
                    }
                    match part {
                        Node::Row(r) => items.extend(r),
                        n => items.push(n),
                    }
                }
                if let [Node::Delim { .. }] = items.as_slice() {
                    return Ok(items.pop());
                }
                let open = items.first().and_then(|n| edge(n, true));
                if open.is_some() {
                    items.remove(0);
                }
                let close = items.last().and_then(|n| edge(n, false));
                if close.is_some() {
                    items.pop();
                }
                Node::Delim { open, close, body: b(row_or_one(items)) }
            }
            "abs" => Node::Delim { open: Some('|'), close: Some('|'), body: b(arg(0)?) },
            "norm" => Node::Delim { open: Some('‖'), close: Some('‖'), body: b(arg(0)?) },
            "floor" => Node::Delim { open: Some('⌊'), close: Some('⌋'), body: b(arg(0)?) },
            "ceil" => Node::Delim { open: Some('⌈'), close: Some('⌉'), body: b(arg(0)?) },
            "limits" | "scripts" | "display" | "inline" | "script" | "sscript" => arg(0)?,
            "attach" => {
                let get = |k: &str| named.iter().find(|(n, _)| n == k).map(|(_, v)| b(v.clone()));
                let base = b(arg(0)?);
                let (t, bot, tr, br) = (get("t"), get("b"), get("tr"), get("br"));
                let base = if t.is_some() || bot.is_some() { b(Node::Stack { base, over: t, under: bot }) } else { base };
                if tr.is_some() || br.is_some() { Node::Scripts { base, sub: br, sup: tr } } else { *base }
            }
            "op" => {
                let text = match arg(0)? {
                    Node::Text(t) => t,
                    _ => return Err(err("`op` needs a text such as \"rank\"")),
                };
                let limits = named.iter().any(|(k, v)| k == "limits" && matches!(v, Node::Sym { text, .. } if text == "true"));
                Node::Op { name: text, limits }
            }
            "upright" | "serif" => styled(Style::Upright)?,
            "italic" => styled(Style::Italic)?,
            "bold" => styled(Style::Bold)?,
            "bb" => styled(Style::Blackboard)?,
            "cal" => styled(Style::Calligraphic)?,
            "frak" => styled(Style::Fraktur)?,
            "sans" => styled(Style::Sans)?,
            "mono" => styled(Style::Mono)?,
            "hat" => accent(Mark::Hat)?,
            "tilde" => accent(Mark::Tilde)?,
            "macron" => accent(Mark::Bar)?,
            "dot" => accent(Mark::Dot)?,
            "dot.double" | "diaer" => accent(Mark::DoubleDot)?,
            "arrow" => accent(Mark::Arrow)?,
            "overline" => accent(Mark::Overline)?,
            "underline" => accent(Mark::Underline)?,
            "overbrace" => accent(Mark::Overbrace)?,
            "underbrace" => accent(Mark::Underbrace)?,
            _ => return Err(err(format!("`{name}` is not supported"))),
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slash_makes_a_fraction_of_the_units_around_it_and_drops_their_parentheses() {
        let Node::Row(items) = parse("a + (b + c)/d^2").unwrap() else { panic!() };
        assert_eq!(items.len(), 3, "a, +, and the fraction: {items:?}");
        let Node::Frac { num, den, line: true } = &items[2] else { panic!("{:?}", items[2]) };
        assert!(matches!(**num, Node::Row(ref r) if r.len() == 3), "{num:?}");
        assert!(matches!(**den, Node::Scripts { .. }), "{den:?}");
    }

    #[test]
    fn names_symbols_operators_and_calls_are_told_apart() {
        let n = parse("sum_(i=1)^n alpha_i sin(x) -> frac(1, 2)").unwrap();
        let Node::Row(items) = n else { panic!() };
        assert!(matches!(&items[0], Node::Scripts { base, .. } if **base == Node::sym("∑", Class::Op)));
        assert!(matches!(&items[2], Node::Op { name, .. } if name == "sin"));
        assert!(matches!(&items[3], Node::Delim { open: Some('('), .. }), "sin's group stays a group");
        assert_eq!(items[4], Node::sym("→", Class::Rel));
        assert!(matches!(&items[5], Node::Frac { .. }));
        assert!(parse("integral f(x) dif x").is_ok(), "the differential is a name");
    }

    #[test]
    fn matrices_cases_and_bars_parse_and_mistakes_are_reported() {
        let Node::Matrix { rows, open: Some('['), .. } = parse("mat(delim: \"[\", a, b; c, d)").unwrap() else { panic!() };
        assert_eq!((rows.len(), rows[0].len()), (2, 2));
        let Node::Matrix { rows, align: Align::Left, close: None, .. } = parse("cases(x & \"if\" x > 0, 0 & \"otherwise\")").unwrap() else {
            panic!()
        };
        assert_eq!((rows.len(), rows[0].len()), (2, 2));
        let Node::Matrix { align: Align::Relations, .. } = parse("cases(a + b &= 1, 2a - b &= 5)").unwrap() else { panic!("a system aligns on =") };
        let Node::Delim { open: Some('['), close: Some(']'), .. } = parse("lr(\\[ frac(a, b) \\])").unwrap() else { panic!("lr makes a group") };
        let Node::Delim { open: Some('⟨'), close: Some('⟩'), .. } = parse("lr(angle.l u, v angle.r)").unwrap() else { panic!("lr keeps commas") };
        assert!(
            matches!(parse("|x| + ||v||").unwrap(), Node::Row(r) if matches!(r[0], Node::Delim { open: Some('|'), .. }) && matches!(r[2], Node::Delim { open: Some('‖'), .. }))
        );
        for bad in ["frac(a", "unknownname", "(a + b", "x^", "#let"] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn line_breaks_and_alignment_make_lines() {
        let Node::Lines(lines) = parse("a &= b + c \\ &= d").unwrap() else { panic!() };
        assert_eq!((lines.len(), lines[0].len(), lines[1].len()), (2, 2, 2));
    }
}
