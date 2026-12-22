//! # layout — a [`Node`] tree set as glyph outlines and strokes
//!
//! ## What it does
//! Lays a formula out the way TeX does, in a simplified form: every part is a box with a width,
//! a height above the baseline (ascent) and a depth below it (descent), drawn as one vector path.
//! Rows space their atoms by class (thin, medium, thick spaces); scripts and fraction parts are
//! set smaller (70 %, then 50 %); big operators grow in display formulas and take their limits
//! above and below. Delimiters that must grow, radical signs, fraction bars and accents are drawn
//! as strokes, so no math font is needed: letters come from the chosen family (italic), symbols
//! from the bundled symbol fonts, and the common symbols those lack are drawn (`drawn`, D-077).
//!
//! ## Libraries used and why
//! - `deckcraft-fonts` picks faces and covers characters like slide text; `edu_core::fallback`
//!   turns text into outlines.
//! - `kurbo` paths; `kurbo::stroke` turns a centre line into a filled outline.
//!
//! ## Rust concepts used here
//! - `Affine::translate(..) * path` moves a whole path; boxes are combined by moving their paths.
//! - A `HashMap` cache of `Arc<FontFace>` so each face is looked up once per formula.

use std::collections::HashMap;
use std::sync::Arc;

use deckcraft_fonts::{FontDb, FontFace};
use kurbo::{Affine, BezPath, Cap, Join, Rect, Shape, Stroke, StrokeOpts};

use crate::ast::{Align, Class, Mark, Node, Style};

/// The baseline-relative box of a laid-out part, in points; the path is y-down, baseline at 0.
#[derive(Clone, Debug, Default)]
pub(crate) struct Bx {
    pub w: f64,
    pub asc: f64,
    pub desc: f64,
    pub path: BezPath,
}

impl Bx {
    fn space(w: f64) -> Bx {
        Bx { w, ..Bx::default() }
    }

    /// Draw `other` with its baseline origin at (`x`, `up` above this baseline).
    fn put(&mut self, other: &Bx, x: f64, up: f64) {
        let moved = Affine::translate((x, -up)) * other.path.clone();
        self.path.extend(moved.elements().iter().copied());
        if !other.path.elements().is_empty() || other.asc > 0.0 || other.desc > 0.0 {
            self.asc = self.asc.max(up + other.asc);
            self.desc = self.desc.max(other.desc - up);
        }
    }

    fn add_path(&mut self, path: &BezPath) {
        self.path.extend(path.elements().iter().copied());
        let b = path.bounding_box();
        self.asc = self.asc.max(-b.y0);
        self.desc = self.desc.max(b.y1);
    }
}

/// Text style level: display, text, script, script-script.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Level {
    Display,
    Text,
    Script,
    Tiny,
}

impl Level {
    fn scale(self) -> f64 {
        match self {
            Level::Display | Level::Text => 1.0,
            Level::Script => 0.7,
            Level::Tiny => 0.5,
        }
    }
    fn script(self) -> Level {
        match self {
            Level::Display | Level::Text => Level::Script,
            _ => Level::Tiny,
        }
    }
    fn fraction(self) -> Level {
        match self {
            Level::Display => Level::Text,
            Level::Text => Level::Script,
            _ => Level::Tiny,
        }
    }
}

#[derive(Clone, Copy)]
struct Env {
    size: f64,
    level: Level,
    style: Style,
}

impl Env {
    /// The type size at this level, in points.
    fn sz(&self) -> f64 {
        self.size * self.level.scale()
    }
    fn at(self, level: Level) -> Env {
        Env { level, ..self }
    }
    /// The math axis: where fraction bars and centred operators sit, above the baseline.
    fn axis(&self) -> f64 {
        0.25 * self.sz()
    }
    /// Thickness of bars and strokes.
    fn rule(&self) -> f64 {
        (0.05 * self.sz()).max(0.4)
    }
}

/// Families that may hold a symbol the formula's family lacks, tried in order.
const FALLBACK: &[&str] = &["Liberation Serif", "Noto Sans Symbols", "Noto Sans Symbols 2", "Noto Sans", "Liberation Sans"];

pub(crate) struct Layout {
    family: String,
    faces: HashMap<(String, &'static str), Arc<FontFace>>,
    /// Characters no font had: drawn as boxes and reported.
    pub missing: Vec<char>,
}

impl Layout {
    pub(crate) fn new(family: &str) -> Self {
        Layout { family: family.to_string(), faces: HashMap::new(), missing: Vec::new() }
    }

    /// Lay `node` out at `size_pt`, as a display formula or inline.
    pub(crate) fn formula(&mut self, node: &Node, size_pt: f64, display: bool) -> Bx {
        let env = Env { size: size_pt, level: if display { Level::Display } else { Level::Text }, style: Style::Normal };
        self.node(node, env)
    }

    fn face(&mut self, family: &str, style: &'static str) -> Arc<FontFace> {
        self.faces.entry((family.to_string(), style)).or_insert_with(|| FontDb::global().document_face(family, style)).clone()
    }

    /// A face for `c`: the wanted family and style when it has the character, else a fallback.
    fn face_for(&mut self, c: char, family: &str, style: &'static str) -> Option<Arc<FontFace>> {
        let first = self.face(family, style);
        if first.covers(c) {
            return Some(first);
        }
        for f in FALLBACK {
            let face = self.face(f, if style.contains("Bold") { "Bold" } else { "Regular" });
            if face.covers(c) {
                return Some(face);
            }
        }
        None
    }

    /// `text` set in `style` of `family`, character by character when one face lacks some.
    fn glyphs(&mut self, text: &str, family: &str, style: &'static str, sz: f64) -> Bx {
        let mut bx = Bx::default();
        let mut x = 0.0;
        for c in text.chars() {
            let Some(face) = self.face_for(c, family, style) else {
                // Not in the bundled fonts: drawn here, else a system font, else reported.
                let mut glyph = |g: char| {
                    let face = self.face_for(g, family, style)?;
                    Some(edu_core::fallback::glyphs(&face, sz, &g.to_string(), 0.0, 0.0))
                };
                let drawn = crate::drawn::symbol(c, sz, &mut glyph)
                    .or_else(|| FontDb::global().fallback_for(c, 0).map(|f| edu_core::fallback::glyphs(&f, sz, &c.to_string(), 0.0, 0.0)));
                if let Some((path, adv)) = drawn {
                    bx.add_path(&(Affine::translate((x, 0.0)) * path));
                    x += adv;
                    continue;
                }
                self.missing.push(c);
                // A hollow box where the character should be.
                let r = Rect::new(x + 0.05 * sz, -0.7 * sz, x + 0.55 * sz, 0.0);
                bx.add_path(&stroke(&r.to_path(0.1), 0.04 * sz));
                x += 0.6 * sz;
                continue;
            };
            let (path, end) = edu_core::fallback::glyphs(&face, sz, &c.to_string(), x, 0.0);
            if c == ' ' {
                x = end;
                continue;
            }
            bx.add_path(&path);
            x = end;
        }
        bx.w = x;
        bx
    }

    fn node(&mut self, node: &Node, env: Env) -> Bx {
        match node {
            Node::Row(items) => self.row(items, env),
            Node::Sym { text, class } => self.sym(text, *class, env),
            Node::Text(t) => {
                let family = self.family.clone();
                let face_style = if env.style == Style::Bold { "Bold" } else { "Regular" };
                self.glyphs(t, &family, face_style, env.sz())
            }
            Node::Op { name, .. } => {
                let family = self.family.clone();
                self.glyphs(name, &family, "Regular", env.sz())
            }
            Node::Frac { num, den, line } => self.frac(num, den, *line, env),
            Node::Scripts { base, sub, sup } => self.scripts(base, sub.as_deref(), sup.as_deref(), env),
            Node::Stack { base, over, under } => {
                let b = self.node(base, env);
                self.stack(b, over.as_deref(), under.as_deref(), env)
            }
            Node::Root { index, body } => self.root(index.as_deref(), body, env),
            Node::Accent { body, mark, label } => self.accent(body, *mark, label.as_deref(), env),
            Node::Delim { open, close, body } => {
                let b = self.node(body, env);
                self.delimit(b, *open, *close, env, false)
            }
            Node::Matrix { rows, open, close, align } => self.matrix(rows, *open, *close, *align, env),
            Node::AlignPoint => Bx::default(),
            Node::Space(em) => Bx::space(em * env.sz()),
            Node::Styled { style, body } => self.node(body, Env { style: *style, ..env }),
            Node::Lines(lines) => self.lines(lines, env),
        }
    }

    /// The (left, right) classes of a node, for spacing: groups act as brackets.
    fn sides(node: &Node) -> (Class, Class) {
        match node {
            Node::Delim { .. } | Node::Matrix { .. } => (Class::Open, Class::Close),
            Node::Space(_) => (Class::Ord, Class::Ord),
            n => (n.class(), n.class()),
        }
    }

    fn row(&mut self, items: &[Node], env: Env) -> Bx {
        let mut bx = Bx::default();
        let mut x = 0.0;
        let mut prev: Option<Class> = None;
        let mut prev_text = false;
        for item in items {
            let (mut left, mut right) = Self::sides(item);
            // A binary operator with nothing to its left (a sign) is an ordinary symbol.
            if left == Class::Bin && prev.is_none_or(|p| matches!(p, Class::Bin | Class::Op | Class::Rel | Class::Open | Class::Punct)) {
                (left, right) = (Class::Ord, Class::Ord);
            }
            let is_text = matches!(item, Node::Text(_));
            if let Some(p) = prev {
                x += gap(p, left, env);
                // Words in a formula keep a space from what is around them.
                if (is_text || prev_text) && !matches!(item, Node::Space(_)) {
                    x += 0.25 * env.sz();
                }
            }
            let b = if left == Class::Ord && matches!(item, Node::Sym { class: Class::Bin, .. }) {
                match item {
                    Node::Sym { text, .. } => self.sym(text, Class::Ord, env),
                    _ => self.node(item, env),
                }
            } else {
                self.node(item, env)
            };
            bx.put(&b, x, 0.0);
            x += b.w;
            prev = Some(right);
            prev_text = is_text;
        }
        bx.w = x;
        bx
    }

    fn sym(&mut self, text: &str, class: Class, env: Env) -> Bx {
        let family = self.family.clone();
        let mut chars = text.chars();
        let one = chars.next().filter(|_| chars.next().is_none());
        // Styled letters: the Unicode math alphabets where a font has them.
        if let Some(c) = one
            && let Some(mapped) = alphabet(c, env.style)
            && self.face_for(mapped, &family, "Regular").is_some()
        {
            return self.glyphs(&mapped.to_string(), &family, "Regular", env.sz());
        }
        let letter = one.is_some_and(|c| c.is_alphabetic() && (c.is_ascii() || ('α'..='ω').contains(&c) || "ϵϑϰϕϱϖς".contains(c)));
        let (fam, style): (String, &'static str) = match env.style {
            Style::Normal if letter => (family, "Italic"),
            Style::Normal | Style::Upright => (family, "Regular"),
            Style::Italic | Style::Calligraphic => (family, "Italic"),
            // Without a font for the math alphabets, double-struck and Fraktur letters fall back to bold.
            Style::Bold | Style::Blackboard | Style::Fraktur => (family, "Bold"),
            Style::Sans => ("Liberation Sans".into(), "Regular"),
            Style::Mono => ("Liberation Mono".into(), "Regular"),
        };
        let sz = env.sz();
        if class == Class::Op && env.level == Level::Display {
            // Big operators grow in display and centre on the axis.
            let big = if text.starts_with('∫') || text.starts_with('∮') { 1.7 } else { 1.45 };
            let mut b = self.glyphs(text, &fam, "Regular", sz * big);
            let shift = env.axis() - (b.asc - b.desc) / 2.0;
            let mut out = Bx { w: b.w, ..Bx::default() };
            out.put(&std::mem::take(&mut b), 0.0, shift);
            return out;
        }
        if class == Class::Op {
            let mut b = self.glyphs(text, &fam, "Regular", sz * 1.1);
            let shift = env.axis() - (b.asc - b.desc) / 2.0;
            let mut out = Bx { w: b.w, ..Bx::default() };
            out.put(&std::mem::take(&mut b), 0.0, shift);
            return out;
        }
        self.glyphs(text, &fam, style, sz)
    }

    fn frac(&mut self, num: &Node, den: &Node, line: bool, env: Env) -> Bx {
        let inner = env.at(env.level.fraction());
        let (n, d) = (self.node(num, inner), self.node(den, inner));
        let sz = env.sz();
        let t = if line { env.rule() } else { 0.0 };
        let gap = if env.level == Level::Display { 0.2 * sz } else { 0.12 * sz };
        let pad = 0.12 * sz;
        let w = n.w.max(d.w) + 2.0 * pad;
        let mut bx = Bx { w, ..Bx::default() };
        let axis = env.axis();
        bx.put(&n, (w - n.w) / 2.0, axis + t / 2.0 + gap + n.desc);
        bx.put(&d, (w - d.w) / 2.0, axis - t / 2.0 - gap - d.asc);
        if line {
            let bar = Rect::new(pad * 0.5, -axis - t / 2.0, w - pad * 0.5, -axis + t / 2.0);
            bx.add_path(&bar.to_path(0.1));
        }
        bx
    }

    /// Whether `node` puts its scripts above and below at this level.
    fn takes_limits(node: &Node, env: Env) -> bool {
        match node {
            Node::Op { limits, .. } => *limits && env.level == Level::Display,
            Node::Sym { text, class: Class::Op } => env.level == Level::Display && !text.starts_with(['∫', '∬', '∭', '∮']),
            _ => false,
        }
    }

    fn scripts(&mut self, base: &Node, sub: Option<&Node>, sup: Option<&Node>, env: Env) -> Bx {
        let b = self.node(base, env);
        if Self::takes_limits(base, env) {
            return self.stack(b, sup, sub, env);
        }
        let small = env.at(env.level.script());
        let (sb, sp) = (sub.map(|n| self.node(n, small)), sup.map(|n| self.node(n, small)));
        let sz = env.sz();
        let mut up = (0.42 * sz).max(b.asc - 0.35 * sz);
        let mut down = (0.2 * sz).max(b.desc + 0.05 * sz);
        if let (Some(p), Some(s)) = (&sp, &sb) {
            // Keep a gap between the two scripts.
            let clash = 0.18 * sz - ((up - p.desc) - (s.asc - down));
            if clash > 0.0 {
                up += clash / 2.0;
                down += clash / 2.0;
            }
        }
        if let Some(p) = &sp {
            up = up.max(p.desc + 0.2 * sz);
        }
        if let Some(s) = &sb {
            down = down.max(s.asc - 0.45 * sz);
        }
        let mut bx = Bx { w: b.w, ..Bx::default() };
        bx.put(&b, 0.0, 0.0);
        // An italic letter leans right: its superscript moves out a little.
        let lean = if matches!(base, Node::Sym { class: Class::Ord, .. }) { 0.06 * sz } else { 0.0 };
        let mut w = b.w;
        if let Some(p) = &sp {
            bx.put(p, b.w + lean, up);
            w = w.max(b.w + lean + p.w);
        }
        if let Some(s) = &sb {
            bx.put(s, b.w, -down);
            w = w.max(b.w + s.w);
        }
        bx.w = w + 0.05 * sz;
        bx
    }

    /// `b` with `over` above and `under` below, centred (limits).
    fn stack(&mut self, b: Bx, over: Option<&Node>, under: Option<&Node>, env: Env) -> Bx {
        let small = env.at(env.level.script());
        let (o, u) = (over.map(|n| self.node(n, small)), under.map(|n| self.node(n, small)));
        let gap = 0.15 * env.sz();
        let w = b.w.max(o.as_ref().map_or(0.0, |x| x.w)).max(u.as_ref().map_or(0.0, |x| x.w));
        let mut bx = Bx { w, ..Bx::default() };
        bx.put(&b, (w - b.w) / 2.0, 0.0);
        if let Some(o) = &o {
            bx.put(o, (w - o.w) / 2.0, b.asc + gap + o.desc);
        }
        if let Some(u) = &u {
            bx.put(u, (w - u.w) / 2.0, -(b.desc + gap + u.asc));
        }
        bx
    }

    fn root(&mut self, index: Option<&Node>, body: &Node, env: Env) -> Bx {
        let b = self.node(body, env);
        let sz = env.sz();
        let t = env.rule();
        let gap = if env.level == Level::Display { 0.2 * sz } else { 0.12 * sz };
        let top = b.asc.max(0.7 * sz) + gap + t / 2.0;
        let bottom = b.desc.max(0.1 * sz) + 0.05 * sz;
        let h = top + bottom;
        let sign = 0.55 * sz;
        let ix = index.map(|n| self.node(n, env.at(Level::Tiny)));
        let shift = ix.as_ref().map_or(0.0, |i| (i.w - 0.3 * sign).max(0.0));
        let (yt, yb) = (-top, bottom);
        let mut sign_path = BezPath::new();
        sign_path.move_to((shift, yb - 0.45 * h));
        sign_path.line_to((shift + 0.15 * sign, yb - 0.52 * h));
        sign_path.line_to((shift + 0.45 * sign, yb));
        sign_path.line_to((shift + sign, yt));
        sign_path.line_to((shift + sign + b.w + 0.12 * sz, yt));
        let mut bx = Bx::default();
        bx.add_path(&stroke(&sign_path, t));
        bx.put(&b, shift + sign + 0.06 * sz, 0.0);
        if let Some(i) = &ix {
            bx.put(i, 0.0, -yb + 0.55 * h + i.desc);
        }
        bx.w = shift + sign + b.w + 0.18 * sz;
        bx
    }

    fn accent(&mut self, body: &Node, mark: Mark, label: Option<&Node>, env: Env) -> Bx {
        let b = self.node(body, env);
        let sz = env.sz();
        let t = 0.045 * sz;
        let single = matches!(body, Node::Sym { .. }) && b.w < 0.8 * sz;
        // An italic letter's top leans right: its accent follows.
        let skew = if single { 0.08 * sz } else { 0.0 };
        let cx = b.w / 2.0 + skew;
        let base = -(b.asc.max(0.45 * sz) + 0.08 * sz);
        let w = if single { 0.42 * sz } else { b.w * 0.95 };
        let (x0, x1) = (cx - w / 2.0, cx + w / 2.0);
        let mut bx = Bx { w: b.w, ..Bx::default() };
        bx.put(&b, 0.0, 0.0);
        let mut p = BezPath::new();
        match mark {
            Mark::Hat => {
                p.move_to((x0, base));
                p.line_to((cx, base - 0.18 * sz));
                p.line_to((x1, base));
                bx.add_path(&stroke(&p, t));
            }
            Mark::Tilde => {
                p.move_to((x0, base - 0.04 * sz));
                p.curve_to((x0 + w / 3.0, base - 0.24 * sz), (x0 + 2.0 * w / 3.0, base + 0.06 * sz), (x1, base - 0.16 * sz));
                bx.add_path(&stroke(&p, t));
            }
            Mark::Bar => {
                p.move_to((x0, base - 0.06 * sz));
                p.line_to((x1, base - 0.06 * sz));
                bx.add_path(&stroke(&p, t));
            }
            Mark::Dot | Mark::DoubleDot => {
                let r = 0.065 * sz;
                let at: &[f64] = if mark == Mark::Dot { &[0.0] } else { &[-0.13 * sz, 0.13 * sz] };
                for dx in at {
                    bx.add_path(&kurbo::Circle::new((cx + dx, base - 0.08 * sz), r).to_path(0.01));
                }
            }
            Mark::Arrow => {
                let (x0, x1) = (0.0, b.w.max(0.5 * sz));
                let y = base - 0.1 * sz;
                p.move_to((x0, y));
                p.line_to((x1, y));
                p.move_to((x1 - 0.14 * sz, y - 0.09 * sz));
                p.line_to((x1, y));
                p.line_to((x1 - 0.14 * sz, y + 0.09 * sz));
                bx.add_path(&stroke(&p, t));
                bx.w = bx.w.max(x1);
            }
            Mark::Overline => {
                let y = -(b.asc + 0.12 * sz);
                bx.add_path(&Rect::new(0.0, y - env.rule() / 2.0, b.w, y + env.rule() / 2.0).to_path(0.1));
            }
            Mark::Underline => {
                let y = b.desc + 0.12 * sz;
                bx.add_path(&Rect::new(0.0, y - env.rule() / 2.0, b.w, y + env.rule() / 2.0).to_path(0.1));
            }
            Mark::Overbrace | Mark::Underbrace => {
                let over = mark == Mark::Overbrace;
                let edge = if over { -(b.asc + 0.1 * sz) } else { b.desc + 0.1 * sz };
                let dir = if over { -1.0 } else { 1.0 };
                let tip = edge + dir * 0.25 * sz;
                let mid = (edge + tip) / 2.0;
                let r = (0.12 * sz).min(b.w / 4.0);
                p.move_to((0.0, edge));
                p.quad_to((0.0, mid), (r, mid));
                p.line_to((b.w / 2.0 - r, mid));
                p.quad_to((b.w / 2.0, mid), (b.w / 2.0, tip));
                p.quad_to((b.w / 2.0, mid), (b.w / 2.0 + r, mid));
                p.line_to((b.w - r, mid));
                p.quad_to((b.w, mid), (b.w, edge));
                bx.add_path(&stroke(&p, t));
                if let Some(l) = label {
                    let lb = self.node(l, env.at(env.level.script()));
                    let up = if over { -tip + 0.08 * sz + lb.desc } else { -(tip + 0.08 * sz + lb.asc) };
                    let x = (b.w - lb.w) / 2.0;
                    bx.put(&lb, x, up);
                    bx.w = bx.w.max(x + lb.w);
                }
            }
        }
        bx
    }

    /// `b` between `open` and `close`, grown to its height; `force` always draws strokes.
    fn delimit(&mut self, b: Bx, open: Option<char>, close: Option<char>, env: Env, force: bool) -> Bx {
        let sz = env.sz();
        let axis = env.axis();
        let half = (b.asc - axis).max(b.desc + axis).max(0.5 * sz) + 0.08 * sz;
        let grow = force || 2.0 * half > 1.25 * sz;
        let mut bx = Bx::default();
        let mut x = 0.0;
        let side = |me: &mut Self, bx: &mut Bx, c: char, x: &mut f64, left: bool| {
            if grow && let Some((path, w)) = delimiter(c, axis, half, sz, left) {
                bx.add_path(&(Affine::translate((*x, 0.0)) * path));
                *x += w;
            } else {
                let g = me.glyphs(&c.to_string(), &me.family.clone(), "Regular", sz);
                bx.put(&g, *x, 0.0);
                *x += g.w;
            }
        };
        if let Some(c) = open {
            side(self, &mut bx, c, &mut x, true);
        }
        bx.put(&b, x + 0.03 * sz, 0.0);
        x += b.w + 0.06 * sz;
        if let Some(c) = close {
            side(self, &mut bx, c, &mut x, false);
        }
        bx.w = x;
        bx
    }

    fn matrix(&mut self, rows: &[Vec<Node>], open: Option<char>, close: Option<char>, align: Align, env: Env) -> Bx {
        let inner = if env.level == Level::Display { env.at(Level::Text) } else { env };
        if align == Align::Relations {
            // Aligned equations, centred on the axis.
            let b = self.lines(rows, inner);
            let mut grid = Bx { w: b.w, ..Bx::default() };
            grid.put(&b, 0.0, env.axis() - (b.asc - b.desc) / 2.0);
            return self.delimit(grid, open, close, env, true);
        }
        let left = align == Align::Left;
        let cells: Vec<Vec<Bx>> = rows.iter().map(|r| r.iter().map(|c| self.node(c, inner)).collect()).collect();
        let sz = env.sz();
        let cols = cells.iter().map(Vec::len).max().unwrap_or(0);
        let widths: Vec<f64> = (0..cols).map(|k| cells.iter().filter_map(|r| r.get(k)).map(|c| c.w).fold(0.0, f64::max)).collect();
        let heights: Vec<(f64, f64)> =
            cells.iter().map(|r| (r.iter().map(|c| c.asc).fold(0.7 * sz, f64::max), r.iter().map(|c| c.desc).fold(0.25 * sz, f64::max))).collect();
        let (col_gap, row_gap) = (if left { 1.0 } else { 0.8 } * sz, 0.3 * sz);
        let total: f64 = heights.iter().map(|(a, d)| a + d).sum::<f64>() + row_gap * heights.len().saturating_sub(1) as f64;
        let mut grid = Bx::default();
        let mut top = env.axis() + total / 2.0;
        for (r, row) in cells.iter().enumerate() {
            let (a, d) = heights[r];
            let baseline = top - a;
            let mut x = 0.0;
            for (k, cell) in row.iter().enumerate() {
                let off = if left { 0.0 } else { (widths[k] - cell.w) / 2.0 };
                grid.put(cell, x + off, baseline);
                x += widths[k] + col_gap;
            }
            top = baseline - d - row_gap;
        }
        grid.w = widths.iter().sum::<f64>() + col_gap * cols.saturating_sub(1) as f64;
        // The grid's height, even where cells are low.
        grid.asc = grid.asc.max(env.axis() + total / 2.0);
        grid.desc = grid.desc.max(total / 2.0 - env.axis());
        self.delimit(grid, open, close, env, true)
    }

    /// Display lines; `&` columns alternate right- and left-aligned, as in aligned equations.
    fn lines(&mut self, lines: &[Vec<Node>], env: Env) -> Bx {
        let laid: Vec<Vec<Bx>> = lines.iter().map(|l| l.iter().map(|c| self.node(c, env)).collect()).collect();
        let cols = laid.iter().map(Vec::len).max().unwrap_or(0);
        // A right-hand column starting with a relation (`&= 1`) keeps the space before it.
        let leads: Vec<f64> = (0..cols)
            .map(|k| {
                let rel = k % 2 == 1 && lines.iter().any(|l| l.get(k).is_some_and(|c| c.lead() == Class::Rel));
                if rel { gap(Class::Ord, Class::Rel, env) } else { 0.0 }
            })
            .collect();
        let widths: Vec<f64> = (0..cols).map(|k| laid.iter().filter_map(|r| r.get(k)).map(|c| c.w).fold(0.0, f64::max)).collect();
        let sz = env.sz();
        let mut bx = Bx::default();
        let mut up = 0.0;
        for (n, line) in laid.iter().enumerate() {
            let asc = line.iter().map(|c| c.asc).fold(0.7 * sz, f64::max);
            let desc = line.iter().map(|c| c.desc).fold(0.25 * sz, f64::max);
            if n > 0 {
                up -= asc + 0.35 * sz;
            }
            let mut x = 0.0;
            for (k, cell) in line.iter().enumerate() {
                let off = if k % 2 == 0 && cols > 1 { widths[k] - cell.w } else { 0.0 };
                bx.put(cell, x + off + leads[k], up);
                x += widths[k] + leads[k] + if k % 2 == 1 { 0.8 * sz } else { 0.0 };
            }
            up -= desc;
        }
        bx.w = widths.iter().sum::<f64>() + leads.iter().sum::<f64>() + 0.8 * sz * (cols.saturating_sub(1) / 2) as f64;
        bx
    }
}

/// The space between two atoms, by class (TeX's table, simplified); scripts get only thin spaces.
fn gap(left: Class, right: Class, env: Env) -> f64 {
    use Class::*;
    let (thin, med, thick) = (1.0 / 6.0, 2.0 / 9.0, 5.0 / 18.0);
    let small = matches!(env.level, Level::Script | Level::Tiny);
    let em = match (left, right) {
        (Ord | Close | Op, Op) | (Op, Ord) => thin,
        (Ord | Close, Bin) | (Bin, Ord | Op | Open) if !small => med,
        (Ord | Op | Close, Rel) | (Rel, Ord | Op | Open) if !small => thick,
        (Punct, _) if !small => thin,
        _ => 0.0,
    };
    em * env.sz()
}

/// `c` in the Unicode math alphabet of `style`, for the styles fonts draw differently.
fn alphabet(c: char, style: Style) -> Option<char> {
    let (upper, lower, exceptions): (u32, u32, &[(char, char)]) = match style {
        Style::Blackboard => (0x1D538, 0x1D552, &[('C', 'ℂ'), ('H', 'ℍ'), ('N', 'ℕ'), ('P', 'ℙ'), ('Q', 'ℚ'), ('R', 'ℝ'), ('Z', 'ℤ')]),
        Style::Calligraphic => (
            0x1D49C,
            0x1D4B6,
            &[('B', 'ℬ'), ('E', 'ℰ'), ('F', 'ℱ'), ('H', 'ℋ'), ('I', 'ℐ'), ('L', 'ℒ'), ('M', 'ℳ'), ('R', 'ℛ'), ('e', 'ℯ'), ('g', 'ℊ'), ('o', 'ℴ')],
        ),
        Style::Fraktur => (0x1D504, 0x1D51E, &[('C', 'ℭ'), ('H', 'ℌ'), ('I', 'ℑ'), ('R', 'ℜ'), ('Z', 'ℨ')]),
        _ => return None,
    };
    if let Some((_, m)) = exceptions.iter().find(|(k, _)| *k == c) {
        return Some(*m);
    }
    match c {
        'A'..='Z' => char::from_u32(upper + (c as u32 - 'A' as u32)),
        'a'..='z' => char::from_u32(lower + (c as u32 - 'a' as u32)),
        _ => None,
    }
}

/// A centre line drawn `width` wide, as a filled outline.
pub(crate) fn stroke(path: &BezPath, width: f64) -> BezPath {
    let style = Stroke::new(width).with_caps(Cap::Round).with_join(Join::Round);
    kurbo::stroke(path.elements().iter().copied(), &style, &StrokeOpts::default(), 0.01)
}

/// A delimiter grown to span `half` above and below the axis, and its width; `None` for a
/// character drawn as a glyph instead.
fn delimiter(c: char, axis: f64, half: f64, sz: f64, left: bool) -> Option<(BezPath, f64)> {
    let (top, bottom) = (-(axis + half), -(axis - half));
    let mid = -axis;
    let h = bottom - top;
    let t = (0.055 * sz).max(0.5);
    // Shapes are drawn as opening delimiters; closing ones are mirrored.
    let shape = match c {
        '(' | ')' => '(',
        '[' | ']' => '[',
        '{' | '}' => '{',
        '⟨' | '⟩' => '⟨',
        '⌊' | '⌋' => '⌊',
        '⌈' | '⌉' => '⌈',
        '|' => '|',
        '‖' => '‖',
        _ => return None,
    };
    let opening = matches!(c, '(' | '[' | '{' | '⟨' | '⌊' | '⌈') || (matches!(c, '|' | '‖') && left);
    let w = match shape {
        '(' => (0.3 * sz + 0.04 * h).min(0.6 * sz),
        '{' => 0.5 * sz,
        '⟨' => 0.38 * sz,
        '‖' => 0.42 * sz,
        _ => 0.32 * sz,
    };
    let mut p = BezPath::new();
    match shape {
        '(' => {
            p.move_to((0.85 * w, top));
            p.curve_to((0.15 * w, top + 0.2 * h), (0.15 * w, bottom - 0.2 * h), (0.85 * w, bottom));
        }
        '[' => {
            p.move_to((0.85 * w, top));
            p.line_to((0.25 * w, top));
            p.line_to((0.25 * w, bottom));
            p.line_to((0.85 * w, bottom));
        }
        '{' => {
            let r = (0.25 * sz).min(h / 4.0);
            p.move_to((0.9 * w, top));
            p.quad_to((0.5 * w, top), (0.5 * w, top + r));
            p.line_to((0.5 * w, mid - r));
            p.quad_to((0.5 * w, mid), (0.1 * w, mid));
            p.quad_to((0.5 * w, mid), (0.5 * w, mid + r));
            p.line_to((0.5 * w, bottom - r));
            p.quad_to((0.5 * w, bottom), (0.9 * w, bottom));
        }
        '⟨' => {
            p.move_to((0.85 * w, top));
            p.line_to((0.15 * w, mid));
            p.line_to((0.85 * w, bottom));
        }
        '⌊' => {
            p.move_to((0.25 * w, top));
            p.line_to((0.25 * w, bottom));
            p.line_to((0.85 * w, bottom));
        }
        '⌈' => {
            p.move_to((0.85 * w, top));
            p.line_to((0.25 * w, top));
            p.line_to((0.25 * w, bottom));
        }
        '|' => {
            p.move_to((0.5 * w, top));
            p.line_to((0.5 * w, bottom));
        }
        _ => {
            p.move_to((0.32 * w, top));
            p.line_to((0.32 * w, bottom));
            p.move_to((0.68 * w, top));
            p.line_to((0.68 * w, bottom));
        }
    }
    let mut out = stroke(&p, t);
    if !opening {
        out = Affine::new([-1.0, 0.0, 0.0, 1.0, w, 0.0]) * out;
    }
    Some((out, w))
}
