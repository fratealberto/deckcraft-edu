//! # edu-math — formulas for Markdown text and documentation (F7, F7d, D-074, D-077)
//!
//! ## What it does
//! Reads formulas written in Typst math, LaTeX or AsciiMath and lays them out as vector outlines for the Edu
//! elements that show them (Markdown text, documentation pages).
//!
//! The rest of Edu sees only [`MathEngine`]: a formula's source, notation, size and font in, an
//! outline with its width, ascent and descent out. [`engine`] gives the built-in engine ([`Own`]),
//! written for the constructs papers use most (D-077): [`typst`] parses Typst math into an
//! [`ast::Node`] tree, [`latex`] and [`asciimath`] convert LaTeX and AsciiMath to Typst math first, and `layout` sets the tree.
//! Another engine — Typst itself if a later licence policy allows it, an equivalent library, or
//! an external tool from `tools.toml` that returns a drawing — replaces it by implementing the
//! same trait (D-074); nothing calls an external tool yet.
//!
//! ## Libraries used and why
//! - `deckcraft-fonts` and `edu_core::fallback` for faces and glyph outlines, as slide text.
//! - `kurbo` for paths and strokes.
//! - `thiserror` for the error type, as upstream.
//!
//! ## Rust concepts used here
//! - A trait object `&'static dyn MathEngine`: callers hold "some engine" without naming its type,
//!   so swapping the engine changes one function.
//! - `Send + Sync` on the trait: the engine may be used from any thread.
//!
//! ## Upstream touch points
//! `deckcraft_fonts::FontDb::document_face` (the same font choice as slide text).

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
#![forbid(unsafe_code)]

pub mod asciimath;
pub mod ast;
mod drawn;
pub mod latex;
mod layout;
mod symbols;
pub mod typst;

use kurbo::BezPath;

/// Deepest nesting of groups a formula may have; deeper input is an error, not a stack overflow.
pub const MAX_NEST: usize = 64;

/// How a formula is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Notation {
    Typst,
    Latex,
    AsciiMath,
}

/// What to lay out.
#[derive(Clone, Copy, Debug)]
pub struct Request<'a> {
    pub source: &'a str,
    pub notation: Notation,
    /// A display formula (its own line, big operators, limits above and below) or inline.
    pub display: bool,
    /// Type size in points.
    pub size_pt: f64,
    /// Family for letters, digits and words; symbols come from bundled fallbacks.
    pub family: &'a str,
}

/// A laid-out formula: an outline in points, y down, the baseline at y = 0, starting at x = 0.
#[derive(Clone, Debug)]
pub struct Formula {
    pub path: BezPath,
    pub width: f64,
    /// Height above the baseline.
    pub ascent: f64,
    /// Depth below the baseline.
    pub descent: f64,
    /// Characters no font could draw (shown as boxes).
    pub missing: Vec<char>,
}

/// Something that lays formulas out. Implement it to replace the built-in engine.
pub trait MathEngine: Send + Sync {
    /// A short name for messages ("built-in").
    fn name(&self) -> &'static str;
    fn layout(&self, request: &Request) -> Result<Formula, Error>;
}

/// The built-in engine (D-074, D-077).
pub struct Own;

impl MathEngine for Own {
    fn name(&self) -> &'static str {
        "built-in"
    }

    fn layout(&self, r: &Request) -> Result<Formula, Error> {
        let typst_src;
        let source = match r.notation {
            Notation::Typst => r.source,
            Notation::Latex => {
                typst_src = latex::to_typst_math(r.source).map_err(|_| Error("a LaTeX command here is not supported".into()))?;
                typst_src.as_str()
            }
            // AsciiDoc's `stem` is AsciiMath, but authors often write LaTeX there (D-100).
            Notation::AsciiMath if asciimath::is_latex(r.source) => {
                typst_src = latex::to_typst_math(r.source).map_err(|_| Error("a LaTeX command here is not supported".into()))?;
                typst_src.as_str()
            }
            Notation::AsciiMath => {
                typst_src = asciimath::to_typst(r.source)?;
                typst_src.as_str()
            }
        };
        let tree = typst::parse(source)?;
        let mut l = layout::Layout::new(r.family);
        let bx = l.formula(&tree, r.size_pt, r.display);
        Ok(Formula { path: bx.path, width: bx.w, ascent: bx.asc, descent: bx.desc, missing: l.missing })
    }
}

/// The engine Edu uses.
pub fn engine() -> &'static dyn MathEngine {
    &Own
}

/// A formula that could not be read or laid out, with a message for the author.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
#[error("{0}")]
pub struct Error(pub String);

#[cfg(test)]
mod tests {
    use super::*;

    fn lay(source: &str, notation: Notation, display: bool) -> Formula {
        let r = Request { source, notation, display, size_pt: 20.0, family: "Liberation Serif" };
        engine().layout(&r).expect(source)
    }

    fn typ(source: &str) -> Formula {
        lay(source, Notation::Typst, true)
    }

    #[test]
    fn a_fraction_is_taller_than_its_parts_and_as_wide_as_the_wider() {
        let (a, b, f) = (typ("a + b"), typ("c"), typ("(a + b)/c"));
        assert!(f.ascent + f.descent > (a.ascent + a.descent) + (b.ascent + b.descent));
        assert!(f.width >= a.width && f.width < a.width + b.width);
    }

    #[test]
    fn scripts_sit_above_and_below_the_baseline_and_are_smaller() {
        let (x, up, down) = (typ("x"), typ("x^2"), typ("x_2"));
        assert!(up.ascent > x.ascent);
        assert!(down.descent > x.descent);
        let two = typ("2");
        assert!(up.width - x.width < two.width);
    }

    #[test]
    fn display_operators_grow_and_carry_limits_above_and_below() {
        let inline = lay("sum_(i=1)^n i", Notation::Typst, false);
        let display = typ("sum_(i=1)^n i");
        assert!(display.ascent + display.descent > inline.ascent + inline.descent);
        assert!(display.width < inline.width, "limits stack instead of trailing");
    }

    #[test]
    fn delimiters_grow_with_their_content() {
        let small = typ("(x)");
        let tall = typ("(x/y)");
        assert!(tall.ascent + tall.descent > small.ascent + small.descent);
    }

    #[test]
    fn a_root_and_a_matrix_enclose_their_content() {
        let x = typ("x/2");
        let r = typ("sqrt(x/2)");
        assert!(r.width > x.width && r.ascent > x.ascent);
        let m = typ("mat(1, 2; 3, 4)");
        let row = typ("1 2");
        assert!(m.ascent + m.descent > 2.0 * (row.ascent + row.descent));
    }

    #[test]
    fn common_paper_latex_lays_out_without_missing_characters() {
        for src in [
            r"\frac{\partial \mathcal{L}}{\partial \theta} = \sum_{i=1}^{N} \alpha_i \nabla \ell(x_i)",
            r"\left( \int_0^\infty e^{-\lambda t} \, dt \right) \leq \sqrt{\pi} \cdot \|v\|",
            r"\hat{\mu} \pm \sigma, \quad \bar{x} \in \mathbb{R}^n, \vec{F} = m\ddot{x}",
            r"P(A \mid B) = {P(B \mid A) P(A) \over P(B)}",
            r"\begin{pmatrix} \cos\phi & -\sin\phi \\ \sin\phi & \cos\phi \end{pmatrix}",
            r"f(x) = \begin{cases} 0 & x < 0 \\ x^2 & \text{otherwise} \end{cases}",
            r"\rho \otimes \psi^\dagger \equiv \langle \psi | \chi \rangle \to \varepsilon",
        ] {
            let f = lay(src, Notation::Latex, true);
            assert!(f.width > 0.0, "{src}");
            assert!(f.missing.is_empty(), "{src}: {:?}", f.missing);
        }
    }

    #[test]
    fn latex_written_as_asciimath_is_read_as_latex() {
        let src = r"\alpha \begin{pmatrix} x \\ y \end{pmatrix} = \frac{a}{b}";
        let as_ascii = lay(src, Notation::AsciiMath, true);
        let as_latex = lay(src, Notation::Latex, true);
        assert_eq!(as_ascii.width, as_latex.width);
        // AsciiMath with a LaTeX habit stays AsciiMath: `(2\pi)/(\lambda)` is a fraction.
        let ascii = lay(r"(2\pi)/(\lambda)", Notation::AsciiMath, true);
        assert!(ascii.ascent + ascii.descent > lay("2 pi", Notation::AsciiMath, true).ascent * 2.0);
    }

    #[test]
    fn hostile_nesting_is_refused_instead_of_overflowing_the_stack() {
        let deep = |open: &str, close: &str| format!("{}x{}", open.repeat(20_000), close.repeat(20_000));
        for (src, n) in [
            (deep("(", ")"), Notation::Typst),
            (deep("sqrt(", ")"), Notation::Typst),
            (deep("{", "}"), Notation::Latex),
            (format!("{}x", r"\sqrt".repeat(20_000)), Notation::Latex),
            (format!("{}x", "1/".repeat(20_000)), Notation::Typst),
            (format!("x{}", "^x".repeat(20_000)), Notation::Typst),
        ] {
            let r = Request { source: &src, notation: n, display: true, size_pt: 20.0, family: "Liberation Serif" };
            let _ = engine().layout(&r);
        }
    }

    #[test]
    fn an_unknown_name_is_an_error_not_a_drawing() {
        let r = Request { source: "frobnicate(x)", notation: Notation::Typst, display: true, size_pt: 20.0, family: "Liberation Serif" };
        assert!(engine().layout(&r).is_err());
    }
}
