//! # drawn — math symbols the bundled fonts lack, drawn as strokes
//!
//! ## What it does
//! The fonts every build carries (craft-fonts) have letters, Greek, arrows and the basic operators,
//! but not set relations, logic, circled operators, long arrows or dots. This module draws the
//! common ones (the symbols of D-077's coverage list) from lines, curves and dots, or composes
//! them from glyphs the fonts do have (`≪` is two `<`, `∐` is `∏` upside down). The result looks
//! the same on every platform, which a system-font fallback would not.
//!
//! ## Libraries used and why
//! `kurbo` for paths and `kurbo::stroke` for turning centre lines into filled outlines.
//!
//! ## Rust concepts used here
//! - `&mut dyn FnMut(char) -> Option<..>`: the caller lends a function that outlines a glyph, so
//!   this module needs no font access of its own.

use kurbo::{Affine, BezPath, Circle, Shape};

/// The math axis, in em above the baseline (y-down, so it is `-AXIS`).
const AXIS: f64 = 0.25;
/// Stroke weight, in em.
const WEIGHT: f64 = 0.05;

/// A glyph outline at the requested size with its pen at 0 on the baseline, and its advance.
pub(crate) type Glyph<'a> = &'a mut dyn FnMut(char) -> Option<(BezPath, f64)>;

/// `c` drawn at `sz` points with its pen at 0 on the baseline, and its advance; `None` for a
/// character this module doesn't draw.
pub(crate) fn symbol(c: char, sz: f64, glyph: Glyph) -> Option<(BezPath, f64)> {
    if let Some(done) = composed(c, sz, glyph) {
        return Some(done);
    }
    let mut p = Pen::default();
    let groups: [fn(char, &mut Pen) -> Option<f64>; 3] = [sets, marks, arrows];
    let w = groups.iter().find_map(|g| g(c, &mut p))?;
    Some(p.done(sz, w))
}

/// Symbols made from glyphs the fonts have.
fn composed(c: char, sz: f64, glyph: Glyph) -> Option<(BezPath, f64)> {
    let mut p = Pen::default();
    match c {
        '≪' | '≫' => {
            let (g, adv) = glyph(if c == '≪' { '<' } else { '>' })?;
            let step = 0.55 * adv;
            p.raw(&g, 0.0, sz);
            p.raw(&g, step, sz);
            Some(p.done(sz, (adv + step) / sz))
        }
        '≔' => {
            let (colon, ca) = glyph(':')?;
            let (eq, ea) = glyph('=')?;
            p.raw(&colon, 0.0, sz);
            p.raw(&eq, 0.85 * ca, sz);
            Some(p.done(sz, (0.85 * ca + ea) / sz))
        }
        '∓' | '∐' => {
            let (g, adv) = glyph(if c == '∓' { '±' } else { '∏' })?;
            let b = g.bounding_box();
            p.raw(&flip(&g, (b.y0 + b.y1) / 2.0), 0.0, sz);
            Some(p.done(sz, adv / sz))
        }
        '∬' | '∭' | '∮' => {
            let (g, adv) = glyph('∫')?;
            let n = match c {
                '∬' => 2,
                '∭' => 3,
                _ => 1,
            };
            let step = 0.6 * adv;
            for i in 0..n {
                p.raw(&g, i as f64 * step, sz);
            }
            if c == '∮' {
                let b = g.bounding_box();
                p.circle(((b.x0 + b.x1) / 2.0 / sz, (b.y0 + b.y1) / 2.0 / sz), 0.14);
            }
            Some(p.done(sz, (adv + (n - 1) as f64 * step) / sz))
        }
        _ => None,
    }
}

/// Set relations and operations.
fn sets(c: char, p: &mut Pen) -> Option<f64> {
    let a = -AXIS;
    let w = match c {
        '⊂' | '⊃' | '⊆' | '⊇' | '∈' | '∋' | '∉' => {
            let small = matches!(c, '∈' | '∋' | '∉');
            let (mid, h) = if matches!(c, '⊆' | '⊇') {
                (a - 0.08, 0.22)
            } else if small {
                (a, 0.22)
            } else {
                (a, 0.26)
            };
            let mut s = BezPath::new();
            s.move_to((0.55, mid - h));
            s.line_to((0.33, mid - h));
            s.curve_to((0.05, mid - h), (0.05, mid + h), (0.33, mid + h));
            s.line_to((0.55, mid + h));
            if small {
                s.move_to((0.07, mid));
                s.line_to((0.5, mid));
            }
            if matches!(c, '⊆' | '⊇') {
                s.move_to((0.08, a + 0.25));
                s.line_to((0.55, a + 0.25));
            }
            let s = if matches!(c, '⊃' | '⊇' | '∋') { mirror(&s, 0.62) } else { s };
            p.curve(&s);
            if c == '∉' {
                p.line(&[(0.45, a - 0.38), (0.17, a + 0.38)]);
            }
            0.62
        }
        '∪' | '∩' | '⋃' | '⋂' => {
            let (w, h) = if matches!(c, '⋃' | '⋂') { (0.8, 0.42) } else { (0.62, 0.26) };
            let r = (w - 0.16) / 2.0;
            let mut s = BezPath::new();
            s.move_to((0.08, a - h));
            s.line_to((0.08, a + h - r));
            s.curve_to((0.08, a + h - r + 1.33 * r), (w - 0.08, a + h - r + 1.33 * r), (w - 0.08, a + h - r));
            s.line_to((w - 0.08, a - h));
            p.curve(&if matches!(c, '∩' | '⋂') { flip(&s, a) } else { s });
            w
        }
        '∧' | '∨' => {
            let (t, b) = if c == '∧' { (a - 0.28, a + 0.26) } else { (a + 0.26, a - 0.28) };
            p.line(&[(0.08, b), (0.31, t), (0.54, b)]);
            0.62
        }
        '⊕' | '⊖' | '⊗' | '⊙' => {
            let (x, r) = (0.37, 0.28);
            p.circle((x, a), r);
            match c {
                '⊕' => {
                    p.line(&[(x - r, a), (x + r, a)]);
                    p.line(&[(x, a - r), (x, a + r)]);
                }
                '⊖' => p.line(&[(x - r, a), (x + r, a)]),
                '⊗' => {
                    let d = r * std::f64::consts::FRAC_1_SQRT_2;
                    p.line(&[(x - d, a - d), (x + d, a + d)]);
                    p.line(&[(x - d, a + d), (x + d, a - d)]);
                }
                _ => p.dot((x, a)),
            }
            0.74
        }
        '∅' => {
            p.circle((0.3, -0.34), 0.25);
            p.line(&[(0.08, 0.04), (0.52, -0.72)]);
            0.6
        }
        '∖' => {
            p.line(&[(0.08, -0.75), (0.42, 0.2)]);
            0.5
        }
        _ => return None,
    };
    Some(w)
}

/// Logic, dots, waves and other ordinary signs.
fn marks(c: char, p: &mut Pen) -> Option<f64> {
    let a = -AXIS;
    let w = match c {
        '∀' => {
            p.line(&[(0.05, -0.68), (0.33, 0.0), (0.61, -0.68)]);
            p.line(&[(0.17, -0.38), (0.49, -0.38)]);
            0.66
        }
        '∃' => {
            p.line(&[(0.08, -0.68), (0.47, -0.68), (0.47, 0.0), (0.08, 0.0)]);
            p.line(&[(0.14, -0.34), (0.47, -0.34)]);
            0.56
        }
        '∇' => {
            let mut s = BezPath::new();
            s.move_to((0.06, -0.68));
            s.line_to((0.66, -0.68));
            s.line_to((0.36, 0.0));
            s.close_path();
            p.curve(&s);
            0.72
        }
        '⊥' | '⊤' => {
            let (stem, base) = if c == '⊥' { (-0.68, 0.0) } else { (0.0, -0.68) };
            p.line(&[(0.33, stem), (0.33, base)]);
            p.line(&[(0.06, base), (0.6, base)]);
            0.66
        }
        '∣' => {
            p.line(&[(0.15, -0.75), (0.15, 0.25)]);
            0.3
        }
        '∥' => {
            p.line(&[(0.13, -0.75), (0.13, 0.25)]);
            p.line(&[(0.29, -0.75), (0.29, 0.25)]);
            0.42
        }
        '⋯' | '⋮' | '⋱' | '∴' | '∵' => {
            let dots: [(f64, f64); 3] = match c {
                '⋯' => [(0.15, a), (0.45, a), (0.75, a)],
                '⋮' => [(0.15, -0.68), (0.15, -0.38), (0.15, -0.08)],
                '⋱' => [(0.15, -0.68), (0.45, -0.38), (0.75, -0.08)],
                '∴' => [(0.3, -0.5), (0.1, -0.06), (0.5, -0.06)],
                _ => [(0.3, -0.06), (0.1, -0.5), (0.5, -0.5)],
            };
            for d in dots {
                p.dot(d);
            }
            if c == '⋮' {
                0.3
            } else if matches!(c, '∴' | '∵') {
                0.6
            } else {
                0.9
            }
        }
        '∼' | '≃' | '≅' => {
            let up = match c {
                '∼' => 0.0,
                '≃' => 0.1,
                _ => 0.18,
            };
            p.curve(&wave(0.06, 0.59, a - up));
            match c {
                '≃' => p.line(&[(0.06, a + 0.12), (0.59, a + 0.12)]),
                '≅' => {
                    p.line(&[(0.06, a + 0.02), (0.59, a + 0.02)]);
                    p.line(&[(0.06, a + 0.2), (0.59, a + 0.2)]);
                }
                _ => {}
            }
            0.65
        }
        '∗' => {
            let r = 0.18;
            for deg in [90.0_f64, 30.0, 150.0] {
                let (s, co) = deg.to_radians().sin_cos();
                p.line(&[(0.25 - r * co, a - r * s), (0.25 + r * co, a + r * s)]);
            }
            0.5
        }
        '∝' => {
            let mut s = BezPath::new();
            s.move_to((0.6, a - 0.15));
            s.curve_to((0.45, a - 0.15), (0.3, a + 0.15), (0.17, a + 0.15));
            s.curve_to((0.04, a + 0.15), (0.04, a - 0.15), (0.17, a - 0.15));
            s.curve_to((0.3, a - 0.15), (0.45, a + 0.15), (0.6, a + 0.15));
            p.curve(&s);
            0.66
        }
        '∠' => {
            p.line(&[(0.6, -0.62), (0.06, 0.0), (0.6, 0.0)]);
            0.66
        }
        '⊢' | '⊨' => {
            p.line(&[(0.08, a - 0.3), (0.08, a + 0.3)]);
            if c == '⊢' {
                p.line(&[(0.08, a), (0.55, a)]);
            } else {
                p.line(&[(0.08, a - 0.1), (0.55, a - 0.1)]);
                p.line(&[(0.08, a + 0.1), (0.55, a + 0.1)]);
            }
            0.62
        }
        '⟨' | '⟩' => {
            let s = [(0.3, -0.75), (0.08, a), (0.3, 0.25)];
            if c == '⟨' {
                p.line(&s);
            } else {
                p.line(&s.map(|(x, y)| (0.38 - x, y)));
            }
            0.38
        }
        _ => return None,
    };
    Some(w)
}

/// Arrows the fonts lack.
fn arrows(c: char, p: &mut Pen) -> Option<f64> {
    let a = -AXIS;
    let w = match c {
        '⇒' | '⇐' | '⟹' | '⟸' | '⟺' | '⟶' | '⟵' | '↦' | '↪' | '⇝' => {
            let long = matches!(c, '⟹' | '⟸' | '⟺' | '⟶' | '⟵');
            let double = matches!(c, '⇒' | '⇐' | '⟹' | '⟸' | '⟺');
            let w = if long { 1.5 } else { 0.95 };
            let (x0, x1) = (0.08, w - 0.08);
            let right = !matches!(c, '⇐' | '⟸' | '⟵');
            let left = matches!(c, '⇐' | '⟸' | '⟵' | '⟺');
            let (s0, s1) = (if left && double { x0 + 0.1 } else { x0 }, if right && double { x1 - 0.1 } else { x1 });
            if double {
                p.line(&[(s0, a - 0.09), (s1, a - 0.09)]);
                p.line(&[(s0, a + 0.09), (s1, a + 0.09)]);
            } else if c == '⇝' {
                p.curve(&waves(x0, x1 - 0.04, a));
            } else {
                p.line(&[(s0, a), (s1, a)]);
            }
            let (len, spread) = if double { (0.24, 0.22) } else { (0.2, 0.15) };
            if right {
                p.line(&[(x1 - len, a - spread), (x1, a), (x1 - len, a + spread)]);
            }
            if left {
                p.line(&[(x0 + len, a - spread), (x0, a), (x0 + len, a + spread)]);
            }
            match c {
                '↦' => p.line(&[(x0, a - 0.15), (x0, a + 0.15)]),
                '↪' => {
                    let mut s = BezPath::new();
                    s.move_to((x0 + 0.1, a));
                    s.curve_to((x0 - 0.06, a), (x0 - 0.06, a - 0.22), (x0 + 0.08, a - 0.22));
                    p.curve(&s);
                }
                _ => {}
            }
            w
        }
        '⇌' => {
            let (x0, x1) = (0.08, 0.87);
            p.line(&[(x0, a - 0.1), (x1, a - 0.1), (x1 - 0.2, a - 0.25)]);
            p.line(&[(x1, a + 0.1), (x0, a + 0.1), (x0 + 0.2, a + 0.25)]);
            0.95
        }
        _ => return None,
    };
    Some(w)
}

/// Drawing in em units; strokes are oriented like glyph outlines so overlaps fill instead of
/// cancelling.
#[derive(Default)]
struct Pen {
    path: BezPath,
}

impl Pen {
    fn add(&mut self, outline: BezPath) {
        // Glyph outlines have a positive area; a stroke with a negative one would punch holes
        // where it overlaps them.
        let outline = if outline.area() < 0.0 { outline.reverse_subpaths() } else { outline };
        self.path.extend(outline.elements().iter().copied());
    }

    fn curve(&mut self, centre: &BezPath) {
        self.add(crate::layout::stroke(centre, WEIGHT));
    }

    fn line(&mut self, points: &[(f64, f64)]) {
        let mut s = BezPath::new();
        for (i, pt) in points.iter().enumerate() {
            if i == 0 {
                s.move_to(*pt);
            } else {
                s.line_to(*pt);
            }
        }
        self.curve(&s);
    }

    fn circle(&mut self, centre: (f64, f64), r: f64) {
        self.curve(&Circle::new(centre, r).to_path(0.001));
    }

    fn dot(&mut self, centre: (f64, f64)) {
        self.add(Circle::new(centre, 0.055).to_path(0.001));
    }

    /// A glyph outline (in points) placed `x` points along.
    fn raw(&mut self, glyph: &BezPath, x: f64, sz: f64) {
        self.add(Affine::scale(1.0 / sz) * Affine::translate((x, 0.0)) * glyph.clone());
    }

    /// The drawing at `sz` points, and its advance.
    fn done(self, sz: f64, w_em: f64) -> (BezPath, f64) {
        (Affine::scale(sz) * self.path, w_em * sz)
    }
}

/// One tilde wave from `x0` to `x1` around height `y`.
fn wave(x0: f64, x1: f64, y: f64) -> BezPath {
    let d = x1 - x0;
    let mut s = BezPath::new();
    s.move_to((x0, y + 0.05));
    s.curve_to((x0 + 0.25 * d, y - 0.14), (x0 + 0.75 * d, y + 0.14), (x1, y - 0.05));
    s
}

/// A squiggle from `x0` to `x1` at height `y` (the shaft of `⇝`).
fn waves(x0: f64, x1: f64, y: f64) -> BezPath {
    let n = 3;
    let d = (x1 - x0) / n as f64;
    let mut s = BezPath::new();
    s.move_to((x0, y));
    for i in 0..n {
        let x = x0 + i as f64 * d;
        s.curve_to((x + 0.3 * d, y - 0.1), (x + 0.7 * d, y + 0.1), (x + d, y));
    }
    s
}

/// `path` mirrored left to right within a width `w`.
fn mirror(path: &BezPath, w: f64) -> BezPath {
    Affine::new([-1.0, 0.0, 0.0, 1.0, w, 0.0]) * path.clone()
}

/// `path` turned upside down about the height `y`.
fn flip(path: &BezPath, y: f64) -> BezPath {
    Affine::new([1.0, 0.0, 0.0, -1.0, 0.0, 2.0 * y]) * path.clone()
}
