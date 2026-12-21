//! # latex — formulas from docstrings: OpenCV's macros expanded, then LaTeX → Typst math
//!
//! ## What it does
//! Docstrings write formulas in LaTeX. OpenCV's also use macros of its own documentation site
//! (`\vecthreethree`, `\cameramatrix`, `\fork`…) that no math engine knows: [`expand`] replaces
//! them with plain LaTeX. [`to_typst`] then converts the LaTeX to Typst math, the Edu default
//! notation (F7a), when it knows every command; otherwise the caller keeps the LaTeX as text
//! (D-061). [`formula`] does both and returns the Markdown to put in the page.
//!
//! The macro meanings are written here from what the symbols mean in OpenCV's documentation
//! (a camera matrix, distortion coefficients, a two-case definition…), not copied from its files.
//!
//! ## Rust concepts used here
//! - A small recursive-descent parser over a `Vec<char>` with a cursor: each LaTeX construct is a
//!   method that consumes its characters and returns the Typst text, or `Err(Unknown)` for "unknown";
//!   `?` passes that failure up, so one unknown command abandons the whole formula.

/// OpenCV macros: name, argument count, LaTeX with `#1`…`#9` for the arguments.
const MACROS: &[(&str, usize, &str)] = &[
    ("vecthree", 3, r"\begin{bmatrix} #1 \\ #2 \\ #3 \end{bmatrix}"),
    ("vecthreethree", 9, r"\begin{bmatrix} #1 & #2 & #3 \\ #4 & #5 & #6 \\ #7 & #8 & #9 \end{bmatrix}"),
    ("fourfour", 16, r"\begin{bmatrix} #1 & #2 & #3 & #4 \\ #5 & #6 & #7 & #8 \\ #9 & #A & #B & #C \\ #D & #E & #F & #G \end{bmatrix}"),
    ("matTT", 9, r"\begin{vmatrix} #1 & #2 & #3 \\ #4 & #5 & #6 \\ #7 & #8 & #9 \end{vmatrix}"),
    ("cameramatrix", 1, r"#1 = \begin{bmatrix} f_x & 0 & c_x \\ 0 & f_y & c_y \\ 0 & 0 & 1 \end{bmatrix}"),
    ("distcoeffs", 0, r"(k_1, k_2, p_1, p_2[, k_3[, k_4, k_5, k_6 [, s_1, s_2, s_3, s_4[, \tau_x, \tau_y]]]]) \text{ of 4, 5, 8, 12 or 14 elements}"),
    ("fork", 4, r"\begin{cases} #1 & \text{#2} \\ #3 & \text{#4} \end{cases}"),
    ("forkthree", 6, r"\begin{cases} #1 & \text{#2} \\ #3 & \text{#4} \\ #5 & \text{#6} \end{cases}"),
    ("forkfour", 8, r"\begin{cases} #1 & \text{#2} \\ #3 & \text{#4} \\ #5 & \text{#6} \\ #7 & \text{#8} \end{cases}"),
];

/// Argument markers past 9 (only `fourfour` has more).
const MARKS: &str = "123456789ABCDEFG";

/// `src` with the OpenCV macros replaced by plain LaTeX (nested uses too).
pub fn expand(src: &str) -> String {
    let mut text = src.to_string();
    // Each pass expands the outermost uses; the arguments may hold more macros. Few passes suffice.
    for _ in 0..8 {
        let next = expand_once(&text);
        if next == text {
            break;
        }
        text = next;
    }
    text
}

fn expand_once(src: &str) -> String {
    let chars: Vec<char> = src.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '\\' {
            let name: String = chars[i + 1..].iter().take_while(|c| c.is_ascii_alphabetic()).collect();
            if let Some((_, n, body)) = MACROS.iter().find(|(m, _, _)| *m == name) {
                let mut j = i + 1 + name.len();
                let mut args = Vec::new();
                for _ in 0..*n {
                    match raw_arg(&chars, j) {
                        Some((a, end)) => {
                            args.push(a);
                            j = end;
                        }
                        None => break,
                    }
                }
                if args.len() == *n {
                    let mut body = (*body).to_string();
                    for (k, a) in args.iter().enumerate() {
                        let mark: String = MARKS.chars().nth(k).map(|m| format!("#{m}")).unwrap_or_default();
                        body = body.replace(&mark, a);
                    }
                    out.push(' ');
                    out.push_str(&body);
                    out.push(' ');
                    i = j;
                    continue;
                }
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

/// The argument starting at `at` (after spaces): a `{…}` group's inside, or one character or
/// command. Returns it and the index after it.
fn raw_arg(chars: &[char], mut at: usize) -> Option<(String, usize)> {
    while chars.get(at).is_some_and(|c| c.is_whitespace()) {
        at += 1;
    }
    match chars.get(at)? {
        '{' => {
            let mut depth = 0usize;
            let mut k = at;
            while k < chars.len() {
                match chars[k] {
                    // An escaped character (`\{`, `\\`) never opens or closes a group.
                    '\\' => k += 1,
                    '{' => depth += 1,
                    '}' => {
                        depth -= 1;
                        if depth == 0 {
                            return Some((chars[at + 1..k].iter().collect(), k + 1));
                        }
                    }
                    _ => {}
                }
                k += 1;
            }
            None
        }
        '\\' => {
            let name: String = chars[at + 1..].iter().take_while(|c| c.is_ascii_alphabetic()).collect();
            let len = name.len().max(1);
            Some((chars[at..(at + 1 + len).min(chars.len())].iter().collect(), at + 1 + len))
        }
        c => Some((c.to_string(), at + 1)),
    }
}

/// The Markdown for a formula: Typst math (`$…$`, or a `$$` block when `display`) when every
/// command converts, else the LaTeX as text (a code span, or a `latex` code block). The flag says
/// whether it converted.
pub fn formula(latex: &str, display: bool) -> (String, bool) {
    let latex = expand(latex);
    let latex = latex.trim();
    match to_typst(latex) {
        Ok(t) if display => (format!("\n$$\n{t}\n$$\n"), true),
        Ok(t) => (format!("${t}$"), true),
        Err(Unknown) if display => (format!("\n```latex\n{latex}\n```\n"), false),
        Err(Unknown) => {
            let fence = if latex.contains('`') { "``" } else { "`" };
            (format!("{fence}${latex}${fence}"), false)
        }
    }
}

/// The formula uses a command or construct the converter doesn't know.
#[derive(Debug, PartialEq)]
pub struct Unknown;

/// `latex` (math mode, macros already expanded) as Typst math, or `Err` when a command is unknown.
pub fn to_typst(latex: &str) -> Result<String, Unknown> {
    let mut p = Parser { s: latex.chars().collect(), i: 0, depth: 0, extra_cells: 0 };
    let (out, stop) = p.expr(false)?;
    if stop != Stop::Eof {
        return Err(Unknown);
    }
    Ok(out)
}

#[derive(Debug, PartialEq, Clone, Copy)]
enum Stop {
    Eof,
    Close,
    Amp,
    Row,
    End,
}

struct Parser {
    s: Vec<char>,
    i: usize,
    /// How deep inside a Typst function's arguments we are: there `,` and `;` separate arguments.
    depth: usize,
    /// Cells an `\hdotsfor{n}` spans beyond its own, added by the environment around it.
    extra_cells: usize,
}

/// Symbols: LaTeX command → Typst.
const SYMBOLS: &[(&str, &str)] = &[
    ("alpha", "alpha"),
    ("beta", "beta"),
    ("gamma", "gamma"),
    ("delta", "delta"),
    ("epsilon", "epsilon.alt"),
    ("varepsilon", "epsilon"),
    ("zeta", "zeta"),
    ("eta", "eta"),
    ("theta", "theta"),
    ("vartheta", "theta.alt"),
    ("iota", "iota"),
    ("kappa", "kappa"),
    ("lambda", "lambda"),
    ("mu", "mu"),
    ("nu", "nu"),
    ("xi", "xi"),
    ("pi", "pi"),
    ("varpi", "pi.alt"),
    ("rho", "rho"),
    ("varrho", "rho.alt"),
    ("sigma", "sigma"),
    ("varsigma", "sigma.alt"),
    ("tau", "tau"),
    ("upsilon", "upsilon"),
    ("phi", "phi.alt"),
    ("varphi", "phi"),
    ("chi", "chi"),
    ("psi", "psi"),
    ("omega", "omega"),
    ("Gamma", "Gamma"),
    ("Delta", "Delta"),
    ("Theta", "Theta"),
    ("Lambda", "Lambda"),
    ("Xi", "Xi"),
    ("Pi", "Pi"),
    ("Sigma", "Sigma"),
    ("Upsilon", "Upsilon"),
    ("Phi", "Phi"),
    ("Psi", "Psi"),
    ("Omega", "Omega"),
    ("cdot", "dot.op"),
    ("cdotp", "dot.op"),
    ("times", "times"),
    ("div", "div"),
    ("pm", "plus.minus"),
    ("mp", "minus.plus"),
    ("leq", "<="),
    ("le", "<="),
    ("geq", ">="),
    ("ge", ">="),
    ("neq", "!="),
    ("ne", "!="),
    ("approx", "approx"),
    ("equiv", "equiv"),
    ("sim", "tilde.op"),
    ("simeq", "tilde.eq"),
    ("cong", "tilde.equiv"),
    ("propto", "prop"),
    ("infty", "infinity"),
    ("partial", "diff"),
    ("nabla", "nabla"),
    ("sum", "sum"),
    ("prod", "product"),
    ("int", "integral"),
    ("iint", "integral.double"),
    ("oint", "integral.cont"),
    ("leftarrow", "<-"),
    ("gets", "<-"),
    ("rightarrow", "->"),
    ("to", "->"),
    ("Leftarrow", "arrow.l.double"),
    ("Rightarrow", "=>"),
    ("leftrightarrow", "<->"),
    ("Leftrightarrow", "<=>"),
    ("mapsto", "|->"),
    ("cdots", "dots.c"),
    ("ldots", "dots"),
    ("dots", "dots"),
    ("dotsc", "dots"),
    ("dotsb", "dots.c"),
    ("vdots", "dots.v"),
    ("ddots", "dots.down"),
    ("quad", "quad"),
    ("qquad", "wide"),
    (",", "thin"),
    (":", "med"),
    (";", "thick"),
    (" ", "med"),
    ("!", ""),
    ("in", "in"),
    ("notin", "in.not"),
    ("subset", "subset"),
    ("subseteq", "subset.eq"),
    ("supset", "supset"),
    ("cup", "union"),
    ("cap", "sect"),
    ("setminus", "without"),
    ("emptyset", "emptyset"),
    ("forall", "forall"),
    ("exists", "exists"),
    ("neg", "not"),
    ("lnot", "not"),
    ("land", "and"),
    ("wedge", "and"),
    ("lor", "or"),
    ("vee", "or"),
    ("circ", "circle.small"),
    ("ast", "ast"),
    ("star", "star"),
    ("bullet", "bullet"),
    ("angle", "angle"),
    ("perp", "perp"),
    ("parallel", "parallel"),
    ("mid", "divides"),
    ("ll", "<<"),
    ("gg", ">>"),
    ("lfloor", "floor.l"),
    ("rfloor", "floor.r"),
    ("lceil", "ceil.l"),
    ("rceil", "ceil.r"),
    ("langle", "angle.l"),
    ("rangle", "angle.r"),
    ("vert", "|"),
    ("lvert", "|"),
    ("rvert", "|"),
    ("Vert", "||"),
    ("lVert", "||"),
    ("rVert", "||"),
    ("|", "||"),
    ("{", "\\{"),
    ("}", "\\}"),
    ("_", "\\_"),
    ("%", "%"),
    ("&", "\\&"),
    ("#", "\\#"),
    ("$", "\\$"),
    ("colon", ":"),
    ("backslash", "backslash"),
    ("prime", "prime"),
    ("ell", "ell"),
    ("hbar", "planck.reduce"),
    ("Re", "Re"),
    ("Im", "Im"),
    ("aleph", "aleph"),
    ("triangle", "triangle.t"),
    ("square", "square"),
    ("uparrow", "arrow.t"),
    ("downarrow", "arrow.b"),
    ("longrightarrow", "-->"),
    ("longleftarrow", "<--"),
    ("leadsto", "~>"),
    ("oplus", "plus.circle"),
    ("otimes", "times.circle"),
    ("odot", "dot.circle"),
    ("dagger", "dagger"),
    ("top", "top"),
    ("bot", "bot"),
    ("lt", "<"),
    ("gt", ">"),
];

/// Operator names Typst knows under the same name.
const FUNCTIONS: &[&str] = &[
    "sin", "cos", "tan", "cot", "sec", "csc", "arcsin", "arccos", "arctan", "sinh", "cosh", "tanh", "coth", "log", "ln", "lg", "exp", "lim",
    "liminf", "limsup", "max", "min", "sup", "inf", "det", "dim", "ker", "arg", "deg", "gcd", "mod", "Pr", "tr",
];

/// Commands with no visible output.
const IGNORED: &[&str] = &["displaystyle", "textstyle", "scriptstyle", "limits", "nolimits", "nonumber", "notag"];

/// Accents and styles with one argument: LaTeX → Typst function.
const WRAPPERS: &[(&str, &str)] = &[
    ("vec", "arrow"),
    ("overrightarrow", "arrow"),
    ("hat", "hat"),
    ("widehat", "hat"),
    ("bar", "overline"),
    ("overline", "overline"),
    ("underline", "underline"),
    ("tilde", "tilde"),
    ("widetilde", "tilde"),
    ("dot", "dot"),
    ("ddot", "dot.double"),
    ("mathbf", "bold"),
    ("boldsymbol", "bold"),
    ("bm", "bold"),
    ("mathit", "italic"),
    ("mathsf", "sans"),
    ("mathtt", "mono"),
    ("mathcal", "cal"),
    ("mathbb", "bb"),
    ("mathfrak", "frak"),
    ("overbrace", "overbrace"),
    ("underbrace", "underbrace"),
    ("abs", "abs"),
];

impl Parser {
    fn peek(&self) -> Option<char> {
        self.s.get(self.i).copied()
    }

    fn skip_ws(&mut self) {
        while self.peek().is_some_and(char::is_whitespace) {
            self.i += 1;
        }
    }

    fn eat(&mut self, c: char) -> bool {
        self.skip_ws();
        if self.peek() == Some(c) {
            self.i += 1;
            true
        } else {
            false
        }
    }

    /// The command name after a `\`: letters, or one other character.
    fn name(&mut self) -> String {
        let letters: String = self.s[self.i..].iter().take_while(|c| c.is_ascii_alphabetic()).collect();
        if letters.is_empty() {
            let one = self.peek().map(String::from).unwrap_or_default();
            self.i += 1;
            one
        } else {
            self.i += letters.len();
            letters
        }
    }

    /// The raw text of a `{…}` group (for names and text arguments).
    fn raw_group(&mut self) -> Result<String, Unknown> {
        self.skip_ws();
        let (text, end) = raw_arg(&self.s, self.i).ok_or(Unknown)?;
        self.i = end;
        Ok(text)
    }

    /// Convert up to the end, a `}`, or (inside an environment) a `&`, `\\` or `\end`.
    fn expr(&mut self, env: bool) -> Result<(String, Stop), Unknown> {
        let mut out: Vec<String> = Vec::new();
        loop {
            self.skip_ws();
            let Some(c) = self.peek() else { return Ok((out.join(" "), Stop::Eof)) };
            self.i += 1;
            match c {
                '}' => return Ok((out.join(" "), Stop::Close)),
                '{' => {
                    let (inner, stop) = self.expr(env)?;
                    if stop != Stop::Close {
                        return Err(Unknown);
                    }
                    if !inner.is_empty() {
                        out.push(inner);
                    }
                }
                '&' if env => return Ok((out.join(" "), Stop::Amp)),
                '&' => out.push("&".into()),
                '^' | '_' => {
                    let a = self.arg()?;
                    let simple = a.chars().count() == 1 || a.chars().all(|c| c.is_ascii_alphanumeric());
                    let attach = if simple && !a.is_empty() { format!("{c}{a}") } else { format!("{c}({a})") };
                    match out.last_mut() {
                        Some(last) => last.push_str(&attach),
                        None => out.push(format!("\"\"{attach}")),
                    }
                }
                '%' => {
                    while self.peek().is_some_and(|c| c != '\n') {
                        self.i += 1;
                    }
                }
                '\\' => {
                    let name = self.name();
                    match name.as_str() {
                        "\\" if env => return Ok((out.join(" "), Stop::Row)),
                        "\\" => out.push("\\".into()),
                        "end" => {
                            self.raw_group()?;
                            return if env { Ok((out.join(" "), Stop::End)) } else { Err(Unknown) };
                        }
                        _ => {
                            let piece = self.command(&name, env)?;
                            if !piece.is_empty() {
                                out.push(piece);
                            }
                        }
                    }
                }
                c if c.is_ascii_alphabetic() => {
                    // A run of letters is a name in a docstring (`dst`, `maxRadius`): Typst would
                    // read it as one unknown variable, so it becomes text, unless it is an operator.
                    let mut run = c.to_string();
                    while let Some(d) = self.peek().filter(char::is_ascii_alphabetic) {
                        run.push(d);
                        self.i += 1;
                    }
                    // Two letters are usually a product of indices (`jk`), unless capitalised (`Re`).
                    let pair =
                        run.len() == 2 && !(run.starts_with(|c: char| c.is_ascii_uppercase()) && run.ends_with(|c: char| c.is_ascii_lowercase()));
                    out.push(if run.len() == 1 || FUNCTIONS.contains(&run.as_str()) {
                        run
                    } else if pair {
                        run.chars().map(String::from).collect::<Vec<_>>().join(" ")
                    } else {
                        format!("\"{run}\"")
                    });
                }
                c if c.is_ascii_digit() => {
                    let mut n = c.to_string();
                    while let Some(d) =
                        self.peek().filter(|d| d.is_ascii_digit() || (*d == '.' && self.s.get(self.i + 1).is_some_and(char::is_ascii_digit)))
                    {
                        n.push(d);
                        self.i += 1;
                    }
                    out.push(n);
                }
                ',' | ';' if self.depth > 0 => out.push(format!("\"{c}\"")),
                '/' | '"' | '#' | '$' | '@' | '[' | ']' => out.push(format!("\\{c}")),
                '~' => out.push("med".into()),
                c => out.push(c.to_string()),
            }
        }
    }

    /// One argument of a command or of `^`/`_`: a `{…}` group or a single character or command.
    fn arg(&mut self) -> Result<String, Unknown> {
        self.skip_ws();
        self.depth += 1;
        let result = if self.peek() == Some('{') {
            self.i += 1;
            match self.expr(false)? {
                (text, Stop::Close) => Ok(text),
                _ => Err(Unknown),
            }
        } else {
            let Some(c) = self.peek() else {
                self.depth -= 1;
                return Err(Unknown);
            };
            self.i += 1;
            if c == '\\' {
                let name = self.name();
                self.command(&name, false)
            } else if c.is_ascii_alphanumeric() {
                Ok(c.to_string())
            } else {
                Ok(format!("\\{c}"))
            }
        };
        self.depth -= 1;
        result.map(|t| balance(&t))
    }

    fn command(&mut self, name: &str, env: bool) -> Result<String, Unknown> {
        if let Some((_, t)) = SYMBOLS.iter().find(|(n, _)| *n == name) {
            return Ok((*t).to_string());
        }
        if FUNCTIONS.contains(&name) {
            return Ok(name.to_string());
        }
        if let Some((_, f)) = WRAPPERS.iter().find(|(n, _)| *n == name) {
            return Ok(format!("{f}({})", self.arg()?));
        }
        if matches!(name, "left" | "right" | "bigl" | "bigr" | "Bigl" | "Bigr" | "big" | "Big" | "bigg" | "Bigg" | "biggl" | "biggr" | "middle") {
            return self.delimiter(name == "left");
        }
        if IGNORED.contains(&name) {
            return Ok(String::new());
        }
        match name {
            "frac" | "dfrac" | "tfrac" | "cfrac" => {
                let a = self.arg()?;
                let b = self.arg()?;
                Ok(format!("frac({a}, {b})"))
            }
            "binom" => {
                let a = self.arg()?;
                let b = self.arg()?;
                Ok(format!("binom({a}, {b})"))
            }
            "sqrt" => {
                if self.eat('[') {
                    let mut index = String::new();
                    while let Some(c) = self.peek().filter(|c| *c != ']') {
                        index.push(c);
                        self.i += 1;
                    }
                    self.i += 1;
                    let n = to_typst(&index)?;
                    let x = self.arg()?;
                    Ok(format!("root({n}, {x})"))
                } else {
                    Ok(format!("sqrt({})", self.arg()?))
                }
            }
            "overset" | "stackrel" | "underset" => {
                let over = self.arg()?;
                let base = self.arg()?;
                let side = if name == "underset" { "b" } else { "t" };
                Ok(format!("attach({base}, {side}: {over})"))
            }
            "operatorname" => Ok(format!("op({})", quote(&self.raw_group()?)?)),
            "text" | "textrm" | "mbox" | "textnormal" | "hbox" => self.text(""),
            "textit" | "emph" => self.text("italic"),
            "textbf" => self.text("bold"),
            "texttt" => self.text("mono"),
            "mathrm" | "rm" => {
                let raw = self.raw_group()?;
                if raw.chars().all(|c| c.is_ascii_alphanumeric() || c == ' ') {
                    Ok(format!("upright({})", quote(&raw)?))
                } else {
                    Ok(format!("upright({})", balance(&to_typst(&raw)?)))
                }
            }
            "label" | "tag" => self.raw_group().map(|_| String::new()),
            "substack" => {
                let raw = self.raw_group()?;
                let rows: Result<Vec<String>, Unknown> = raw.split("\\\\").map(to_typst).collect();
                Ok(rows?.join(" \\ "))
            }
            "hdotsfor" if env => {
                let n: usize = self.raw_group()?.trim().parse().map_err(|_| Unknown)?;
                self.extra_cells = n.saturating_sub(1);
                Ok("dots.h".into())
            }
            "begin" => self.environment(),
            _ => Err(Unknown),
        }
    }

    /// The delimiter after `\left`, `\right`, `\big`…; `\left\{ … \right.` around an array becomes `cases`.
    fn delimiter(&mut self, left: bool) -> Result<String, Unknown> {
        self.skip_ws();
        let Some(c) = self.peek() else { return Err(Unknown) };
        self.i += 1;
        let d = if c == '\\' {
            let name = self.name();
            if left && name == "{" {
                let save = self.i;
                self.skip_ws();
                if self.s[self.i..].starts_with(&['\\', 'b', 'e', 'g', 'i', 'n']) {
                    self.i += 6;
                    let env = self.raw_group()?;
                    if matches!(env.as_str(), "array" | "matrix" | "aligned") {
                        if env == "array" {
                            self.raw_group()?;
                        }
                        let rows = self.rows()?;
                        let at = self.i;
                        self.skip_ws();
                        if self.s[self.i..].starts_with(&['\\', 'r', 'i', 'g', 'h', 't', '.']) {
                            self.i += 7;
                            let rows: Vec<String> = rows.iter().map(|r| r.join(" & ")).collect();
                            return Ok(format!("cases({})", rows.join(", ")));
                        }
                        self.i = at;
                        return Ok(format!("\\{{ {}", matrix("#none", &rows)));
                    }
                }
                self.i = save;
            }
            match SYMBOLS.iter().find(|(n, _)| *n == name) {
                Some((_, t)) => (*t).to_string(),
                None => return Err(Unknown),
            }
        } else {
            match c {
                '.' => String::new(),
                '[' | ']' => format!("\\{c}"),
                c => c.to_string(),
            }
        };
        Ok(d)
    }

    /// A text argument: words as a Typst string, with `\(…\)` or `$…$` inside converted as math.
    fn text(&mut self, style: &str) -> Result<String, Unknown> {
        let raw = self.raw_group()?;
        let mut parts: Vec<String> = Vec::new();
        let mut rest = raw.as_str();
        while !rest.is_empty() {
            let (open, close) = match (rest.find("\\("), rest.find('$')) {
                (Some(a), Some(b)) if b < a => (b, "$"),
                (Some(a), _) => (a, "\\)"),
                (None, Some(b)) => (b, "$"),
                (None, None) => (rest.len(), ""),
            };
            if open > 0 {
                parts.push(quote(&rest[..open])?);
            }
            if close.is_empty() {
                break;
            }
            let start = open + if close == "$" { 1 } else { 2 };
            let len = rest[start..].find(close).ok_or(Unknown)?;
            parts.push(to_typst(&rest[start..start + len])?);
            rest = &rest[start + len + close.len()..];
        }
        let inner = parts.join(" ");
        Ok(if style.is_empty() { inner } else { format!("{style}({inner})") })
    }

    /// `\begin{name}` read; the environment's body up to its `\end`.
    fn environment(&mut self) -> Result<String, Unknown> {
        let name = self.raw_group()?;
        let delim = match name.trim_end_matches('*') {
            "bmatrix" => "\"[\"",
            "pmatrix" => "\"(\"",
            "Bmatrix" => "\"{\"",
            "vmatrix" => "\"|\"",
            "Vmatrix" => "\"||\"",
            "matrix" | "smallmatrix" | "array" => "#none",
            "cases" => {
                let rows = self.rows()?;
                let rows: Vec<String> = rows.iter().map(|r| r.join(" & ")).collect();
                return Ok(format!("cases({})", rows.join(", ")));
            }
            "aligned" | "align" | "eqnarray" | "split" | "gather" | "gathered" | "alignat" | "equation" => {
                if name.starts_with("alignat") {
                    self.raw_group()?;
                }
                let saved = self.depth;
                self.depth = 0;
                let rows = self.rows();
                self.depth = saved;
                let rows: Vec<String> = rows?.iter().map(|r| r.join(" & ")).collect();
                return Ok(rows.join(" \\ "));
            }
            _ => return Err(Unknown),
        };
        if name == "array" {
            let spec = self.raw_group()?;
            // One column of equations: lines, not a matrix.
            if spec.chars().filter(char::is_ascii_alphabetic).count() == 1 {
                let saved = self.depth;
                self.depth = 0;
                let rows = self.rows();
                self.depth = saved;
                let rows: Vec<String> = rows?.iter().map(|r| r.join(" & ")).collect();
                return Ok(rows.join(" \\ "));
            }
        }
        let rows = self.rows()?;
        Ok(matrix(delim, &rows))
    }

    /// Rows of cells up to `\end{…}`. Trailing empty rows (a final `\\`) are dropped.
    fn rows(&mut self) -> Result<Vec<Vec<String>>, Unknown> {
        let mut rows = vec![Vec::new()];
        self.depth += 1;
        loop {
            let (cell, stop) = self.expr(true)?;
            let row = rows.last_mut().ok_or(Unknown)?;
            row.push(balance(&cell));
            for _ in 0..std::mem::take(&mut self.extra_cells) {
                row.push(String::new());
            }
            match stop {
                Stop::Amp => {}
                Stop::Row => rows.push(Vec::new()),
                Stop::End => break,
                Stop::Eof | Stop::Close => {
                    self.depth -= 1;
                    return Err(Unknown);
                }
            }
        }
        self.depth -= 1;
        while rows.last().is_some_and(|r| r.iter().all(String::is_empty)) {
            rows.pop();
        }
        Ok(rows)
    }
}

fn matrix(delim: &str, rows: &[Vec<String>]) -> String {
    let cell = |c: &String| if c.is_empty() { "\"\"".to_string() } else { c.clone() };
    let body: Vec<String> = rows.iter().map(|r| r.iter().map(cell).collect::<Vec<_>>().join(", ")).collect();
    if delim == "\"(\"" { format!("mat({})", body.join("; ")) } else { format!("mat(delim: {delim}, {})", body.join("; ")) }
}

/// Text as a Typst string; a LaTeX command left in it (other than an escaped character) is unknown.
fn quote(text: &str) -> Result<String, Unknown> {
    let mut out = String::from("\"");
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' => match chars.next() {
                Some(e @ ('_' | '%' | '&' | '#' | '$' | '{' | '}')) => out.push(e),
                Some(' ') => out.push(' '),
                _ => return Err(Unknown),
            },
            '"' => out.push_str("\\\""),
            '{' | '}' => {}
            '~' => out.push(' '),
            c => out.push(c),
        }
    }
    out.push('"');
    Ok(out)
}

/// Inside a function's arguments an unmatched `(` or `)` would end the argument: escape them all
/// when they don't pair up. Strings and escapes are skipped.
fn balance(t: &str) -> String {
    let mut depth = 0i32;
    let mut ok = true;
    let mut in_str = false;
    let mut esc = false;
    for c in t.chars() {
        match (esc, in_str, c) {
            (true, _, _) => esc = false,
            (_, _, '\\') => esc = true,
            (_, _, '"') => in_str = !in_str,
            (_, false, '(') => depth += 1,
            (_, false, ')') => {
                depth -= 1;
                ok &= depth >= 0;
            }
            _ => {}
        }
    }
    if ok && depth == 0 {
        return t.to_string();
    }
    let mut out = String::new();
    let (mut in_str, mut esc) = (false, false);
    for c in t.chars() {
        match (esc, in_str, c) {
            (true, _, _) => esc = false,
            (_, _, '\\') => esc = true,
            (_, _, '"') => in_str = !in_str,
            (_, false, '(' | ')') => out.push('\\'),
            _ => {}
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opencv_macros_expand_to_plain_latex_and_then_convert() {
        let e = expand(r"\vecthreethree{a}{b}{c}{d}{e}{f}{g}{h}{\alpha}");
        assert!(e.contains(r"\begin{bmatrix}") && e.contains(r"g & h & \alpha") && !e.contains("vecthreethree"), "{e}");
        let t = to_typst(&expand(r"\cameramatrix{A}")).unwrap();
        assert!(t.starts_with("A = mat(delim: \"[\"") && t.contains("f_x, 0, c_x; 0, f_y, c_y"), "{t}");
        let fork = to_typst(&expand(r"\fork{r^2/2}{if \(r < C\)}{C \cdot r}{otherwise}")).unwrap();
        assert!(fork.starts_with("cases(") && fork.contains("\"if \" r < C") && fork.contains("\"otherwise\""), "{fork}");
    }

    #[test]
    fn common_constructs_convert_and_unknown_commands_are_refused() {
        let t = to_typst(r"\texttt{dst} (x,y) = \frac{\sum_{i=0}^{N} \alpha_i x_i}{\sqrt{2\pi}}").unwrap();
        assert_eq!(t, "mono(\"dst\") ( x , y ) = frac(sum_(i = 0)^N alpha_i x_i, sqrt(2 pi))");
        let rows = to_typst(r"\begin{array}{l} a = 1 \\ b = 2 \\ \end{array}").unwrap();
        assert_eq!(rows, r"a = 1 \ b = 2");
        assert_eq!(
            to_typst("Klin + x + \\log y + F_{jk} + Re").unwrap(),
            "\"Klin\" + x + log y + F_(j k) + \"Re\"",
            "names become text, index pairs stay letters"
        );
        assert!(to_typst(r"\overleftrightarrow{a}").is_err());
        let sum = to_typst(r"\sum_{\substack{0\leq x\\{0\leq y}}} k").unwrap();
        assert_eq!(sum, r"sum_(0 <= x \ 0 <= y) k", "a row break before a group still splits the rows");
        let (md, ok) = formula(r"\weird{x}", false);
        assert!(!ok && md == r"`$\weird{x}$`", "{md}");
    }

    #[test]
    fn commas_and_unpaired_parentheses_inside_arguments_are_escaped() {
        let t = to_typst(r"\sqrt{a, b} + \frac{[0, 1)}{2}").unwrap();
        assert!(t.contains(r#"sqrt(a "," b)"#) && t.contains(r#"\[ 0 "," 1 \)"#), "{t}");
    }

    #[test]
    fn hdotsfor_fills_the_cells_it_spans() {
        let t = to_typst(r"\begin{bmatrix} a & b & c \\ \hdotsfor{3} \end{bmatrix}").unwrap();
        assert_eq!(t, "mat(delim: \"[\", a, b, c; dots.h, \"\", \"\")");
    }
}
