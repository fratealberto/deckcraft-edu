//! # ast — a formula as a tree, whatever notation it was written in
//!
//! ## What it does
//! The parsers ([`crate::typst`], and LaTeX through it) build a [`Node`] tree; the layout
//! ([`crate::layout`]) turns it into boxes. Only what the layout needs is kept: symbols with their
//! spacing class, fractions, scripts, roots, accents, growing delimiters, matrices and styles.
//!
//! ## Rust concepts used here
//! - `Box<Node>` puts a child on the heap: a recursive `enum` needs it to have a known size.

/// How a symbol is spaced from its neighbours (TeX's atom classes).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    /// Letters, digits, most symbols.
    Ord,
    /// Large operators and named functions (∑, sin).
    Op,
    /// Binary operators (+, ×).
    Bin,
    /// Relations (=, <, →).
    Rel,
    Open,
    Close,
    /// Commas and semicolons.
    Punct,
}

/// A font style applied to letters and digits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Style {
    /// Letters italic, the rest upright (the math default).
    #[default]
    Normal,
    Upright,
    Italic,
    Bold,
    /// Double-struck (ℝ).
    Blackboard,
    /// Script letters (ℒ).
    Calligraphic,
    Fraktur,
    Sans,
    Mono,
}

/// Marks drawn over or under a body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Hat,
    Tilde,
    /// A short bar (macron).
    Bar,
    Dot,
    DoubleDot,
    /// The vector arrow.
    Arrow,
    Overline,
    Underline,
    Overbrace,
    Underbrace,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Node {
    Row(Vec<Node>),
    /// A symbol, letter or number.
    Sym {
        text: String,
        class: Class,
    },
    /// Upright text (`"if"` in Typst, `\text{if}` in LaTeX).
    Text(String),
    /// A named operator (`sin`, `lim`); `limits` puts its scripts above and below in display.
    Op {
        name: String,
        limits: bool,
    },
    /// `line: false` draws no bar (binomials).
    Frac {
        num: Box<Node>,
        den: Box<Node>,
        line: bool,
    },
    Scripts {
        base: Box<Node>,
        sub: Option<Box<Node>>,
        sup: Option<Box<Node>>,
    },
    /// Rows set above and below a base (limits of `attach(x, t: …, b: …)`).
    Stack {
        base: Box<Node>,
        over: Option<Box<Node>>,
        under: Option<Box<Node>>,
    },
    Root {
        index: Option<Box<Node>>,
        body: Box<Node>,
    },
    Accent {
        body: Box<Node>,
        mark: Mark,
        label: Option<Box<Node>>,
    },
    /// Delimiters that grow with the body; `None` draws nothing on that side.
    Delim {
        open: Option<char>,
        close: Option<char>,
        body: Box<Node>,
    },
    /// Rows of cells, aligned by `align`.
    Matrix {
        rows: Vec<Vec<Node>>,
        open: Option<char>,
        close: Option<char>,
        align: Align,
    },
    /// An alignment point (`&` inside a function's arguments): splits a cases row into columns.
    AlignPoint,
    /// Horizontal space in ems.
    Space(f64),
    Styled {
        style: Style,
        body: Box<Node>,
    },
    /// Lines of a display formula; `&` splits each into alignment columns.
    Lines(Vec<Vec<Node>>),
}

/// How a matrix aligns its cells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    /// Centred in their columns (matrices, vectors).
    Center,
    /// Left, with a gap between columns (cases: value, condition).
    Left,
    /// On their relations, as aligned equations: columns alternate right and left, no gap
    /// (a system of equations in cases, `a + b &= 1`).
    Relations,
}

impl Node {
    pub(crate) fn sym(text: impl Into<String>, class: Class) -> Node {
        Node::Sym { text: text.into(), class }
    }

    /// The node's class for spacing: a row or group counts as ordinary.
    pub(crate) fn class(&self) -> Class {
        match self {
            Node::Sym { class, .. } => *class,
            Node::Op { .. } => Class::Op,
            Node::Scripts { base, .. } => base.class(),
            Node::Styled { body, .. } => body.class(),
            _ => Class::Ord,
        }
    }

    /// The class of the node's first atom, for the space before it.
    pub(crate) fn lead(&self) -> Class {
        match self {
            Node::Row(items) => items.iter().find(|n| !matches!(n, Node::AlignPoint)).map_or(Class::Ord, Node::lead),
            n => n.class(),
        }
    }
}
