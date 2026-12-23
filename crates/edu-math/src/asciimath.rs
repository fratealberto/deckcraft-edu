//! # asciimath — AsciiMath → Typst math (F7a, D-043)
//!
//! ## What it does
//! [`to_typst`] converts AsciiMath (the plain-text notation of asciimath.org: `sum_(i=1)^n i^2`,
//! `[[a,b],[c,d]]`, `sqrt(x)/2`) to Typst math, which the engine lays out — as for LaTeX (D-077).
//! A name the engine can't draw, or a construct it doesn't support (`color`, `cancel`), is an
//! error with a message, never a silent approximation.
//!
//! The grammar is AsciiMath's: an expression is a run of *intermediates* (`I`), an intermediate is
//! a *simple* (`S`) with an optional sub- and superscript, and `I/I` is a fraction. A simple is a
//! symbol, a bracketed expression, a unary function and its argument (`sqrt x`), or a binary one
//! and its two (`frac a b`). Brackets around a fraction's parts, a script, or a function's argument
//! only group, so they are dropped.
//!
//! ## Rust concepts used here
//! - Two passes: the tokenizer finds the longest table entry at each position (`max_by_key`), and
//!   a recursive-descent parser builds a small tree ([`N`]) that is written out as Typst text. The
//!   tree is needed because a bracket's meaning (group, matrix, `|x|`) depends on what it contains.
//! - `&'static str` in the tables: the strings are compiled into the program, so tokens can borrow
//!   them for ever without copying.

use crate::{Error, MAX_NEST};

/// What a table entry does.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    /// A symbol: its Typst text.
    Sym,
    /// An opening bracket: its Typst delimiter, or "" for an invisible one.
    Open,
    Close,
    /// A function of one argument: the Typst function.
    Unary,
    /// A function of two arguments.
    Binary,
    /// Text that keeps its letters (`text(…)`, `mbox(…)`): read raw up to the matching bracket.
    Text,
    /// A name the engine can't draw yet.
    Unsupported,
}

use Kind::{Binary, Close, Open, Sym, Text, Unary, Unsupported};

/// AsciiMath name → (kind, Typst). Several names may give the same Typst; LaTeX names work too.
const TABLE: &[(&str, Kind, &str)] = &[
    // Greek.
    ("alpha", Sym, "alpha"),
    ("beta", Sym, "beta"),
    ("gamma", Sym, "gamma"),
    ("Gamma", Sym, "Gamma"),
    ("delta", Sym, "delta"),
    ("Delta", Sym, "Delta"),
    ("epsilon", Sym, "epsilon"),
    ("varepsilon", Sym, "epsilon.alt"),
    ("zeta", Sym, "zeta"),
    ("eta", Sym, "eta"),
    ("theta", Sym, "theta"),
    ("Theta", Sym, "Theta"),
    ("vartheta", Sym, "theta.alt"),
    ("iota", Sym, "iota"),
    ("kappa", Sym, "kappa"),
    ("lambda", Sym, "lambda"),
    ("Lambda", Sym, "Lambda"),
    ("mu", Sym, "mu"),
    ("nu", Sym, "nu"),
    ("xi", Sym, "xi"),
    ("Xi", Sym, "Xi"),
    ("pi", Sym, "pi"),
    ("Pi", Sym, "Pi"),
    ("rho", Sym, "rho"),
    ("sigma", Sym, "sigma"),
    ("Sigma", Sym, "Sigma"),
    ("tau", Sym, "tau"),
    ("upsilon", Sym, "upsilon"),
    ("phi", Sym, "phi"),
    ("varphi", Sym, "phi.alt"),
    ("Phi", Sym, "Phi"),
    ("chi", Sym, "chi"),
    ("psi", Sym, "psi"),
    ("Psi", Sym, "Psi"),
    ("omega", Sym, "omega"),
    ("Omega", Sym, "Omega"),
    // Operations.
    ("+", Sym, "+"),
    ("-", Sym, "-"),
    ("*", Sym, "dot.op"),
    ("cdot", Sym, "dot.op"),
    ("**", Sym, "ast"),
    ("ast", Sym, "ast"),
    ("***", Sym, "star"),
    ("star", Sym, "star"),
    ("//", Sym, "\\/"),
    ("\\\\", Sym, "backslash"),
    ("backslash", Sym, "backslash"),
    ("setminus", Sym, "without"),
    ("xx", Sym, "times"),
    ("times", Sym, "times"),
    ("-:", Sym, "div"),
    ("divide", Sym, "div"),
    ("@", Sym, "circle.small"),
    ("circ", Sym, "circle.small"),
    ("o+", Sym, "plus.circle"),
    ("oplus", Sym, "plus.circle"),
    ("ox", Sym, "times.circle"),
    ("otimes", Sym, "times.circle"),
    ("o.", Sym, "dot.circle"),
    ("odot", Sym, "dot.circle"),
    ("sum", Sym, "sum"),
    ("prod", Sym, "product"),
    ("^^", Sym, "and"),
    ("wedge", Sym, "and"),
    ("vv", Sym, "or"),
    ("vee", Sym, "or"),
    ("nn", Sym, "sect"),
    ("cap", Sym, "sect"),
    ("nnn", Sym, "sect.big"),
    ("bigcap", Sym, "sect.big"),
    ("uu", Sym, "union"),
    ("cup", Sym, "union"),
    ("uuu", Sym, "union.big"),
    ("bigcup", Sym, "union.big"),
    // Relations.
    ("=", Sym, "="),
    ("!=", Sym, "eq.not"),
    ("ne", Sym, "eq.not"),
    ("neq", Sym, "eq.not"),
    ("<", Sym, "<"),
    ("lt", Sym, "<"),
    (">", Sym, ">"),
    ("gt", Sym, ">"),
    ("<=", Sym, "lt.eq"),
    ("le", Sym, "lt.eq"),
    ("leq", Sym, "lt.eq"),
    (">=", Sym, "gt.eq"),
    ("ge", Sym, "gt.eq"),
    ("geq", Sym, "gt.eq"),
    ("mlt", Sym, "lt.double"),
    ("ll", Sym, "lt.double"),
    ("mgt", Sym, "gt.double"),
    ("gg", Sym, "gt.double"),
    ("in", Sym, "in"),
    ("!in", Sym, "in.not"),
    ("notin", Sym, "in.not"),
    ("sub", Sym, "subset"),
    ("subset", Sym, "subset"),
    ("sup", Sym, "supset"),
    ("supset", Sym, "supset"),
    ("sube", Sym, "subset.eq"),
    ("subseteq", Sym, "subset.eq"),
    ("supe", Sym, "supset.eq"),
    ("supseteq", Sym, "supset.eq"),
    ("-=", Sym, "equiv"),
    ("equiv", Sym, "equiv"),
    ("~=", Sym, "tilde.equiv"),
    ("cong", Sym, "tilde.equiv"),
    ("~~", Sym, "approx"),
    ("approx", Sym, "approx"),
    ("~", Sym, "tilde.op"),
    ("sim", Sym, "tilde.op"),
    ("prop", Sym, "prop"),
    ("propto", Sym, "prop"),
    (":=", Sym, ":="),
    // Logic.
    ("and", Sym, "space \"and\" space"),
    ("or", Sym, "space \"or\" space"),
    ("if", Sym, "space \"if\" space"),
    ("not", Sym, "not"),
    ("neg", Sym, "not"),
    ("=>", Sym, "arrow.r.double"),
    ("implies", Sym, "arrow.r.double"),
    ("<=>", Sym, "arrow.l.r.double"),
    ("iff", Sym, "arrow.l.r.double"),
    ("AA", Sym, "forall"),
    ("forall", Sym, "forall"),
    ("EE", Sym, "exists"),
    ("exists", Sym, "exists"),
    ("_|_", Sym, "bot"),
    ("bot", Sym, "bot"),
    ("TT", Sym, "top"),
    ("top", Sym, "top"),
    ("|--", Sym, "tack.r"),
    ("vdash", Sym, "tack.r"),
    ("|==", Sym, "models"),
    ("models", Sym, "models"),
    // Miscellaneous.
    ("int", Sym, "integral"),
    ("oint", Sym, "integral.cont"),
    ("del", Sym, "diff"),
    ("partial", Sym, "diff"),
    ("grad", Sym, "nabla"),
    ("nabla", Sym, "nabla"),
    ("+-", Sym, "plus.minus"),
    ("pm", Sym, "plus.minus"),
    ("-+", Sym, "minus.plus"),
    ("mp", Sym, "minus.plus"),
    ("O/", Sym, "emptyset"),
    ("emptyset", Sym, "emptyset"),
    ("oo", Sym, "infinity"),
    ("infty", Sym, "infinity"),
    ("aleph", Sym, "aleph"),
    ("...", Sym, "dots.h"),
    ("ldots", Sym, "dots.h"),
    ("cdots", Sym, "dots.c"),
    ("vdots", Sym, "dots.v"),
    ("ddots", Sym, "dots.down"),
    (":.", Sym, "therefore"),
    ("therefore", Sym, "therefore"),
    (":'", Sym, "because"),
    ("because", Sym, "because"),
    ("/_", Sym, "angle"),
    ("angle", Sym, "angle"),
    ("/_\\", Sym, "triangle.t"),
    ("triangle", Sym, "triangle.t"),
    ("'", Sym, "prime"),
    ("prime", Sym, "prime"),
    ("\\ ", Sym, "space"),
    ("quad", Sym, "quad"),
    ("qquad", Sym, "wide"),
    ("square", Sym, "square"),
    ("|__", Sym, "floor.l"),
    ("lfloor", Sym, "floor.l"),
    ("__|", Sym, "floor.r"),
    ("rfloor", Sym, "floor.r"),
    ("|~", Sym, "ceil.l"),
    ("lceiling", Sym, "ceil.l"),
    ("~|", Sym, "ceil.r"),
    ("rceiling", Sym, "ceil.r"),
    ("CC", Sym, "CC"),
    ("NN", Sym, "NN"),
    ("QQ", Sym, "QQ"),
    ("RR", Sym, "RR"),
    ("ZZ", Sym, "ZZ"),
    ("hbar", Sym, "planck.reduce"),
    ("hslash", Sym, "planck.reduce"),
    ("ell", Sym, "ell"),
    ("deg", Sym, "deg"),
    (",", Sym, ","),
    (":", Sym, ":"),
    // Function names (upright, operator spacing).
    ("sin", Sym, "sin"),
    ("cos", Sym, "cos"),
    ("tan", Sym, "tan"),
    ("sec", Sym, "sec"),
    ("csc", Sym, "csc"),
    ("cot", Sym, "cot"),
    ("arcsin", Sym, "arcsin"),
    ("arccos", Sym, "arccos"),
    ("arctan", Sym, "arctan"),
    ("sinh", Sym, "sinh"),
    ("cosh", Sym, "cosh"),
    ("tanh", Sym, "tanh"),
    ("coth", Sym, "coth"),
    ("exp", Sym, "exp"),
    ("log", Sym, "log"),
    ("ln", Sym, "ln"),
    ("det", Sym, "det"),
    ("dim", Sym, "dim"),
    ("ker", Sym, "ker"),
    ("mod", Sym, "mod"),
    ("gcd", Sym, "gcd"),
    ("lcm", Sym, "lcm"),
    ("min", Sym, "min"),
    ("max", Sym, "max"),
    ("inf", Sym, "inf"),
    ("lim", Sym, "lim"),
    ("Lim", Sym, "lim"),
    ("Pr", Sym, "Pr"),
    ("tr", Sym, "tr"),
    // Arrows.
    ("uarr", Sym, "arrow.t"),
    ("uparrow", Sym, "arrow.t"),
    ("darr", Sym, "arrow.b"),
    ("downarrow", Sym, "arrow.b"),
    ("rarr", Sym, "arrow.r"),
    ("rightarrow", Sym, "arrow.r"),
    ("->", Sym, "arrow.r"),
    ("to", Sym, "arrow.r"),
    ("|->", Sym, "arrow.r.bar"),
    ("mapsto", Sym, "arrow.r.bar"),
    ("larr", Sym, "arrow.l"),
    ("leftarrow", Sym, "arrow.l"),
    ("harr", Sym, "arrow.l.r"),
    ("leftrightarrow", Sym, "arrow.l.r"),
    ("rArr", Sym, "arrow.r.double"),
    ("Rightarrow", Sym, "arrow.r.double"),
    ("lArr", Sym, "arrow.l.double"),
    ("Leftarrow", Sym, "arrow.l.double"),
    ("hArr", Sym, "arrow.l.r.double"),
    ("Leftrightarrow", Sym, "arrow.l.r.double"),
    // Brackets.
    ("(", Open, "\\("),
    (")", Close, "\\)"),
    ("[", Open, "\\["),
    ("]", Close, "\\]"),
    ("{", Open, "\\{"),
    ("}", Close, "\\}"),
    ("(:", Open, "angle.l"),
    (":)", Close, "angle.r"),
    ("<<", Open, "angle.l"),
    (">>", Close, "angle.r"),
    ("langle", Open, "angle.l"),
    ("rangle", Close, "angle.r"),
    ("{:", Open, ""),
    (":}", Close, ""),
    // Functions.
    ("sqrt", Unary, "sqrt"),
    ("abs", Unary, "abs"),
    ("norm", Unary, "norm"),
    ("floor", Unary, "floor"),
    ("ceil", Unary, "ceil"),
    ("hat", Unary, "hat"),
    ("bar", Unary, "overline"),
    ("overline", Unary, "overline"),
    ("ul", Unary, "underline"),
    ("underline", Unary, "underline"),
    ("vec", Unary, "arrow"),
    ("tilde", Unary, "tilde"),
    ("dot", Unary, "dot"),
    ("ddot", Unary, "dot.double"),
    ("obrace", Unary, "overbrace"),
    ("overbrace", Unary, "overbrace"),
    ("ubrace", Unary, "underbrace"),
    ("underbrace", Unary, "underbrace"),
    ("bb", Unary, "bold"),
    ("mathbf", Unary, "bold"),
    ("bbb", Unary, "bb"),
    ("mathbb", Unary, "bb"),
    ("mathrm", Unary, "upright"),
    ("cc", Unary, "cal"),
    ("mathcal", Unary, "cal"),
    ("tt", Unary, "mono"),
    ("mathtt", Unary, "mono"),
    ("fr", Unary, "frak"),
    ("mathfrak", Unary, "frak"),
    ("sf", Unary, "sans"),
    ("mathsf", Unary, "sans"),
    ("frac", Binary, "frac"),
    ("root", Binary, "root"),
    ("stackrel", Binary, "t"),
    ("overset", Binary, "t"),
    ("underset", Binary, "b"),
    ("text", Text, ""),
    ("mbox", Text, ""),
    // Known AsciiMath names the engine can't draw yet: an error, not letters.
    ("color", Unsupported, ""),
    ("cancel", Unsupported, ""),
    ("bigwedge", Unsupported, ""),
    ("bigvee", Unsupported, ""),
    ("diamond", Unsupported, ""),
    ("|><", Unsupported, ""),
    ("><|", Unsupported, ""),
    ("|><|", Unsupported, ""),
    ("-<", Unsupported, ""),
    (">-", Unsupported, ""),
    ("-<=", Unsupported, ""),
    (">-=", Unsupported, ""),
    (">->", Unsupported, ""),
    ("->>", Unsupported, ""),
    (">->>", Unsupported, ""),
    ("frown", Unsupported, ""),
];

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    /// A table entry: the AsciiMath it was written as, its kind, and its Typst.
    Entry(&'static str, Kind, &'static str),
    /// A number, a letter, or another character: its Typst text.
    Atom(String),
    /// Quoted text, unquoted.
    Quoted(String),
    Slash,
    Under,
    Caret,
    Bar,
    DoubleBar,
}

fn tokenize(src: &str) -> Result<Vec<Tok>, Error> {
    let s: Vec<char> = src.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < s.len() {
        let c = s[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        // LaTeX habits in AsciiMath (D-097): `\theta` is `theta`, and `\]` is AsciiDoc's escaped
        // bracket inside `stem:[…]`. MathJax reads both so; the backslash is not drawn.
        if c == '\\' && s.get(i + 1).is_some_and(|n| n.is_ascii_alphabetic() || "[](){}|".contains(*n)) {
            i += 1;
            continue;
        }
        let starts = |t: &str| t.chars().enumerate().all(|(k, tc)| s.get(i + k) == Some(&tc));
        let entry = TABLE.iter().filter(|(t, ..)| starts(t)).max_by_key(|(t, ..)| t.len());
        if let Some(&(text, kind, typst)) = entry {
            i += text.chars().count();
            if kind == Unsupported {
                return Err(Error(format!("AsciiMath `{text}` is not supported yet")));
            }
            if kind == Text {
                let (raw, next) = raw_group(&s, i).ok_or_else(|| Error(format!("`{text}` needs its text in brackets")))?;
                out.push(Tok::Quoted(raw));
                i = next;
            } else {
                out.push(Tok::Entry(text, kind, typst));
            }
            continue;
        }
        i += 1;
        out.push(match c {
            '/' => Tok::Slash,
            '_' => Tok::Under,
            '^' => Tok::Caret,
            '|' if s.get(i) == Some(&'|') => {
                i += 1;
                Tok::DoubleBar
            }
            '|' => Tok::Bar,
            '"' => {
                let end = s[i..].iter().position(|&q| q == '"').ok_or_else(|| Error("a `\"` text is not closed".into()))?;
                let text: String = s[i..i + end].iter().collect();
                i += end + 1;
                Tok::Quoted(text)
            }
            d if d.is_ascii_digit() => {
                let start = i - 1;
                while s.get(i).is_some_and(char::is_ascii_digit) || (s.get(i) == Some(&'.') && s.get(i + 1).is_some_and(char::is_ascii_digit)) {
                    i += 1;
                }
                Tok::Atom(s[start..i].iter().collect())
            }
            // One letter is one variable: `xy` is x times y.
            l if l.is_alphabetic() => Tok::Atom(l.to_string()),
            '!' | '.' | ';' | '?' | '&' | '#' | '$' | '%' | '\\' | '`' => Tok::Atom(quote(&c.to_string())),
            other => Tok::Atom(format!("\\{other}")),
        });
    }
    Ok(out)
}

/// The raw text inside the bracket group starting at `at` (after spaces), and the index after it.
fn raw_group(s: &[char], mut at: usize) -> Option<(String, usize)> {
    while s.get(at).is_some_and(|c| c.is_whitespace()) {
        at += 1;
    }
    let close = match s.get(at)? {
        '(' => ')',
        '[' => ']',
        '{' => '}',
        _ => return None,
    };
    let end = s[at + 1..].iter().position(|&c| c == close)?;
    Some((s[at + 1..at + 1 + end].iter().collect(), at + end + 2))
}

/// A Typst string.
fn quote(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

/// The parsed formula.
#[derive(Clone, Debug)]
enum N {
    /// Typst text, and whether it is a comma (a matrix's column break).
    Atom(String, bool),
    /// A bracketed expression; "" for an invisible bracket.
    Group {
        open: &'static str,
        close: &'static str,
        items: Vec<N>,
    },
    Call {
        f: &'static str,
        args: Vec<N>,
    },
    /// `stackrel`, `overset` (`t`) and `underset` (`b`): the second argument with the first above or below.
    Over {
        at: &'static str,
        mark: Box<N>,
        base: Box<N>,
    },
    Frac(Box<N>, Box<N>),
    Scripts {
        base: Box<N>,
        sub: Option<Box<N>>,
        sup: Option<Box<N>>,
    },
}

/// `src` is LaTeX, though given as AsciiMath: it has an environment (`\begin{…}`), sized
/// delimiters (`\left`, `\right`) or a command with a braced argument (`\frac{`, `\mathbf{`).
/// A bare `\pi` or `\sqrt(x)` is AsciiMath with a LaTeX habit and stays AsciiMath.
pub fn is_latex(src: &str) -> bool {
    let b = src.as_bytes();
    b.iter().enumerate().any(|(i, &c)| {
        if c != b'\\' || i.checked_sub(1).is_some_and(|p| b[p] == b'\\') {
            return false;
        }
        let name: Vec<u8> = b[i + 1..].iter().take_while(|c| c.is_ascii_alphabetic()).copied().collect();
        name.len() >= 2 && (matches!(name.as_slice(), b"begin" | b"left" | b"right") || b.get(i + 1 + name.len()) == Some(&b'{'))
    })
}

/// `src` (AsciiMath) as Typst math, or why it can't be.
pub fn to_typst(src: &str) -> Result<String, Error> {
    let mut p = Parser { toks: tokenize(src)?, i: 0, depth: 0 };
    let items = p.expr(Stop::End)?;
    Ok(row(&items, false))
}

/// Where an expression ends.
#[derive(Clone, Copy, PartialEq)]
enum Stop {
    End,
    /// At a closing bracket (left for the caller).
    Close,
    /// At `|` or `||`.
    Bar(bool),
}

struct Parser {
    toks: Vec<Tok>,
    i: usize,
    depth: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.i)
    }

    fn ends(&self, stop: Stop) -> bool {
        matches!(
            (self.peek(), stop),
            (None, _)
                | (Some(Tok::Entry(_, Close, _)), Stop::Close | Stop::Bar(_))
                | (Some(Tok::Bar), Stop::Bar(false))
                | (Some(Tok::DoubleBar), Stop::Bar(true))
        )
    }

    /// E ::= I E | I/I E
    fn expr(&mut self, stop: Stop) -> Result<Vec<N>, Error> {
        let mut items = Vec::new();
        while !self.ends(stop) {
            let mut item = self.intermediate(stop)?;
            if self.peek() == Some(&Tok::Slash) {
                self.i += 1;
                let den = if self.ends(stop) { N::Atom(String::new(), false) } else { self.intermediate(stop)? };
                item = N::Frac(Box::new(strip(item)), Box::new(strip(den)));
            }
            items.push(item);
        }
        Ok(items)
    }

    /// I ::= S | S_S | S^S | S_S^S
    fn intermediate(&mut self, stop: Stop) -> Result<N, Error> {
        let base = if matches!(self.peek(), Some(Tok::Under | Tok::Caret)) { N::Atom("\"\"".into(), false) } else { self.simple(stop)? };
        let mut sub = None;
        let mut sup = None;
        if self.peek() == Some(&Tok::Under) {
            self.i += 1;
            sub = Some(Box::new(self.script(stop)?));
        }
        if self.peek() == Some(&Tok::Caret) {
            self.i += 1;
            sup = Some(Box::new(self.script(stop)?));
        }
        Ok(if sub.is_some() || sup.is_some() { N::Scripts { base: Box::new(base), sub, sup } } else { base })
    }

    /// A script: a simple, with `-1` read as one (`x^-1`).
    fn script(&mut self, stop: Stop) -> Result<N, Error> {
        if self.ends(stop) {
            return Err(Error("a `_` or `^` has nothing after it".into()));
        }
        let first = self.simple(stop)?;
        if matches!(&first, N::Atom(t, _) if t == "-") && !self.ends(stop) && matches!(self.peek(), Some(Tok::Atom(_))) {
            let next = self.simple(stop)?;
            return Ok(N::Group { open: "", close: "", items: vec![first, next] });
        }
        Ok(strip(first))
    }

    /// S ::= v | l E r | u S | b S S. Every nesting passes here, so the depth is checked here.
    fn simple(&mut self, stop: Stop) -> Result<N, Error> {
        self.depth += 1;
        if self.depth > MAX_NEST {
            return Err(Error("the formula is nested too deeply".into()));
        }
        let n = self.simple_inner(stop);
        self.depth -= 1;
        n
    }

    fn simple_inner(&mut self, stop: Stop) -> Result<N, Error> {
        let Some(tok) = self.peek().cloned() else { return Err(Error("the formula ends too early".into())) };
        self.i += 1;
        Ok(match tok {
            Tok::Atom(t) => N::Atom(t, false),
            Tok::Quoted(t) => N::Atom(quote(&t), false),
            Tok::Entry(text, Sym, typst) => N::Atom(typst.into(), text == ","),
            Tok::Entry(_, Open, open) => {
                let items = self.expr(Stop::Close)?;
                match self.peek() {
                    Some(&Tok::Entry(_, Close, close)) => {
                        self.i += 1;
                        N::Group { open, close, items }
                    }
                    // An unclosed bracket is a symbol, as in AsciiMath.
                    _ => {
                        let mut all = vec![N::Atom(if open.is_empty() { String::new() } else { open.into() }, false)];
                        all.extend(items);
                        N::Group { open: "", close: "", items: all }
                    }
                }
            }
            Tok::Entry(_, Close, close) => N::Atom(close.into(), false),
            Tok::Entry(_, Unary, f) => {
                let arg = self.operand(stop, f)?;
                N::Call { f, args: vec![arg] }
            }
            Tok::Entry(_, Binary, f) => {
                let a = self.operand(stop, f)?;
                let b = self.operand(stop, f)?;
                match f {
                    "t" | "b" => N::Over { at: f, mark: Box::new(a), base: Box::new(b) },
                    _ => N::Call { f, args: vec![a, b] },
                }
            }
            Tok::Entry(..) => return Err(Error("an AsciiMath name is not supported".into())),
            Tok::Bar | Tok::DoubleBar => {
                let double = tok == Tok::DoubleBar;
                let (open, close) = if double { ("bar.v.double", "bar.v.double") } else { ("bar.v", "bar.v") };
                let save = self.i;
                let items = self.expr(Stop::Bar(double))?;
                if !items.is_empty() && self.peek() == Some(if double { &Tok::DoubleBar } else { &Tok::Bar }) {
                    self.i += 1;
                    N::Group { open, close, items }
                } else {
                    self.i = save;
                    N::Atom(open.into(), false)
                }
            }
            Tok::Slash => N::Atom("\\/".into(), false),
            Tok::Under | Tok::Caret => return Err(Error("a `_` or `^` has nothing before it".into())),
        })
    }

    fn operand(&mut self, stop: Stop, f: &str) -> Result<N, Error> {
        if self.ends(stop) {
            return Err(Error(format!("`{f}` needs an argument")));
        }
        Ok(strip(self.simple(stop)?))
    }
}

/// A bracket group used as an argument only groups: drop the brackets.
fn strip(n: N) -> N {
    match n {
        N::Group { open: "\\(" | "\\[" | "\\{", close: "\\)" | "\\]" | "\\}", items } => N::Group { open: "", close: "", items },
        n => n,
    }
}

/// Items as Typst; in an argument (`arg`), commas and semicolons are text, not separators.
fn row(items: &[N], arg: bool) -> String {
    items.iter().map(|n| write(n, arg)).filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" ")
}

fn write(n: &N, arg: bool) -> String {
    match n {
        N::Atom(_, true) if arg => "\",\"".into(),
        N::Atom(t, _) => t.clone(),
        N::Group { open, close, items } => matrix(open, close, items).unwrap_or_else(|| format!("lr({open} {} {close})", row(items, false))),
        N::Call { f, args } => format!("{f}({})", args.iter().map(unwrap_group).collect::<Vec<_>>().join(", ")),
        N::Over { at, mark, base } => format!("attach({}, {at}: {})", unwrap_group(base), unwrap_group(mark)),
        N::Frac(a, b) => format!("frac({}, {})", unwrap_group(a), unwrap_group(b)),
        N::Scripts { base, sub, sup } => {
            let mut out = write(base, arg);
            if let Some(s) = sub {
                out.push_str(&format!("_({})", unwrap_group(s)));
            }
            if let Some(s) = sup {
                out.push_str(&format!("^({})", unwrap_group(s)));
            }
            out
        }
    }
}

/// An argument's text: an invisible group's items directly, anything else as itself.
fn unwrap_group(n: &N) -> String {
    match n {
        N::Group { open: "", close: "", items } => row(items, true),
        n => write(n, true),
    }
}

/// `((a,b),(c,d))`, `[[a,b],[c,d]]`, `{(x, x>0),(0, x<=0):}`: a group of two or more bracketed
/// rows separated by commas, with the same number of cells, is a matrix (or cases).
fn matrix(open: &str, close: &str, items: &[N]) -> Option<String> {
    let mut rows: Vec<Vec<String>> = Vec::new();
    for (k, item) in items.iter().enumerate() {
        match item {
            N::Atom(_, true) if k % 2 == 1 => continue,
            N::Group { open: "\\(" | "\\[", close: "\\)" | "\\]", items: cells } if k % 2 == 0 => {
                let split: Vec<&[N]> = cells.split(|c| matches!(c, N::Atom(_, true))).collect();
                rows.push(split.iter().map(|c| if c.is_empty() { "\"\"".to_string() } else { row(c, true) }).collect());
            }
            _ => return None,
        }
    }
    let width = rows.first()?.len();
    if rows.len() < 2 || items.len().is_multiple_of(2) || rows.iter().any(|r| r.len() != width) {
        return None;
    }
    let body = |sep: &str| rows.iter().map(|r| r.join(sep)).collect::<Vec<_>>().join(if sep == ", " { "; " } else { ", " });
    let delim = match (open, close) {
        ("\\{", "") => return Some(format!("cases({})", body(" & "))),
        ("\\(", "\\)") => "\"(\"",
        ("\\[", "\\]") => "\"[\"",
        ("\\{", "\\}") => "\"{\"",
        ("bar.v", "bar.v") => "\"|\"",
        ("bar.v.double", "bar.v.double") => "\"||\"",
        ("angle.l", "angle.r") => "\"<\"",
        ("", "") => "#none",
        _ => return None,
    };
    Some(format!("mat(delim: {delim}, {})", body(", ")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Notation, Request, engine};

    fn lays_out(src: &str) -> crate::Formula {
        let typst = to_typst(src).unwrap_or_else(|e| panic!("{src}: {e}"));
        let r = Request { source: &typst, notation: Notation::Typst, display: true, size_pt: 20.0, family: "Liberation Serif" };
        engine().layout(&r).unwrap_or_else(|e| panic!("{src} → {typst}: {e}"))
    }

    #[test]
    fn common_asciimath_lays_out_with_nothing_missing() {
        for src in [
            "sum_(i=1)^n i^3=((n(n+1))/2)^2",
            "int_0^1 f(x) dx",
            "lim_(x->oo) (1+1/x)^x = e",
            "sqrt(x^2+1)/root(3)(y) + abs(x) - norm(vec v)",
            "[[a,b],[c,d]]",
            "f(x) = {(x, if x >= 0),(-x, if x < 0):}",
            "AA x in RR, EE y in NN : x <= y",
            "hat x, bar y, ul z, ddot q, bb A, bbb R, cc L, tt code, text(for all) n",
            "(a, b] uu [c, d) sub RR",
            "e^(i pi) + 1 = 0, x^-1, stackrel(def)(=)",
            "|x| + ||v|| = (: u, v :)",
        ] {
            let f = lays_out(src);
            assert!(f.width > 0.0 && f.missing.is_empty(), "{src}: {:?}", f.missing);
        }
    }

    #[test]
    fn latex_backslashes_and_escaped_brackets_are_not_drawn() {
        for (with, without) in [("\\theta + \\mu m", "theta + mu m"), ("[[1, 0\\], [0, 1\\]]", "[[1, 0], [0, 1]]"), ("\\mathbf{K}", "bb{K}")] {
            assert_eq!(to_typst(with).ok(), to_typst(without).ok(), "{with}");
        }
        assert!(to_typst("a \\ b").is_ok_and(|t| t.contains("space")), "`\\ ` stays a space");
    }

    #[test]
    fn brackets_around_fraction_parts_and_scripts_only_group() {
        let grouped = lays_out("(a+b)/(c+d)");
        let plain = lays_out("frac(a+b)(c+d)");
        assert!((grouped.width - plain.width).abs() < 0.01, "the parentheses are dropped");
        let kept = lays_out("((a+b))/(c+d)");
        assert!(kept.width > grouped.width, "a second pair stays");
    }

    #[test]
    fn rows_of_brackets_make_a_matrix_and_a_brace_with_invisible_close_makes_cases() {
        assert!(to_typst("[[1,2],[3,4]]").is_ok_and(|t| t.starts_with("mat(delim: \"[\"")));
        assert!(to_typst("{(1, x>0),(0, x<=0):}").is_ok_and(|t| t.starts_with("cases(")));
        let m = lays_out("((1,2),(3,4))");
        let pair = lays_out("(1,2)");
        assert!(m.ascent + m.descent > 1.5 * (pair.ascent + pair.descent), "two rows stack");
    }

    #[test]
    fn letters_are_variables_and_unsupported_or_broken_input_is_refused() {
        assert!(lays_out("xy").width > lays_out("x").width);
        for bad in ["color(red)(x)", "cancel(x)", "x^", "\"open", "sqrt"] {
            assert!(to_typst(bad).is_err(), "{bad}");
        }
        let deep = format!("{}x{}", "(".repeat(20_000), ")".repeat(20_000));
        assert!(to_typst(&deep).is_err(), "deep nesting is refused, not a stack overflow");
    }
}
