//! # layout — blocks set in a column of a given width, drawn as SVG
//!
//! ## What it does
//! [`draw`] lays [`Block`]s out top to bottom in a column: words fill lines greedily and break at
//! spaces (a word wider than the column breaks between characters), headings are larger and bold,
//! lists hang their markers, quotes get a bar, code blocks a background and the code-block
//! highlighter's colours, tables share the width among their columns. Text is drawn as glyph
//! outlines with `edu_core::fallback::glyphs`, like code blocks (D-029). Formulas are typeset by
//! `edu_math::engine()` and grow their line; one the engine refuses is shown as marked source
//! and reported (D-074).
//!
//! ## Libraries used and why
//! `deckcraft-fonts` for faces (the same `document_face` choice as slide text), `kurbo` paths,
//! `edu-code`'s highlighter for fenced code, `edu-math` for formulas.
//!
//! ## Rust concepts used here
//! - `Arc<FontFace>` is a shared, reference-counted face: the cache hands out clones of the
//!   pointer, not of the font data.
//! - Rectangles are collected apart from glyphs and written first, so backgrounds and rules are
//!   always under the text whatever order the layout found them in.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::sync::Arc;

use deckcraft_fonts::{FontDb, FontFace};
use edu_core::fallback::{Rgb, glyphs, hex};
use edu_math::{Formula, Notation, Request};
use kurbo::{Affine, BezPath};

use crate::markup::Paint;
use crate::parse::{Align, Block, Doc, Inline, Item, Run};

/// Colours and faces of a Markdown element.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    pub family: String,
    pub heading_family: String,
    pub mono: String,
    pub size_pt: f64,
    pub text: Rgb,
    pub muted: Rgb,
    pub link: Rgb,
    pub accent: Rgb,
    pub code_bg: Rgb,
    /// Behind highlighted words.
    pub mark: Rgb,
    pub rule: Rgb,
    /// Highlighter theme of fenced code, and the deck's theme colours for its `deck` theme.
    pub code_theme: String,
    pub deck: Option<[Rgb; 12]>,
    /// The element's notation for `$…$` and `stem:[…]` formulas; `None`: Typst (then LaTeX) and AsciiMath.
    pub math: Option<Notation>,
    /// How paragraphs sit in the column; `justify` stretches every line of a paragraph but its last.
    pub align: Align,
    pub justify: bool,
}

/// Line pitch as a multiple of the type size.
const LINE: f64 = 1.3;
/// Heading sizes relative to the body, from level 1.
const HEADING: [f64; 6] = [1.8, 1.5, 1.25, 1.1, 1.0, 1.0];
/// Code is set a little smaller than the text around it.
const CODE: f64 = 0.85;
/// Formulas are set in a serif face, as in papers, whatever the text's family.
const MATH_FAMILY: &str = "Liberation Serif";

/// The laid-out picture: rectangles under glyph paths.
#[derive(Default)]
struct Canvas {
    rects: Vec<(Rgb, [f64; 4])>,
    paths: Vec<(Rgb, BezPath)>,
    /// Widest extent reached, for a picture without a set width.
    right: f64,
    /// Where each piece of a link is: its target (an index into `Doc::links`) and `[x, y, w, h]`.
    links: Vec<(u16, [f64; 4])>,
}

/// Faces by family and style, looked up once per drawing.
struct Faces(HashMap<(String, &'static str), Arc<FontFace>>);

impl Faces {
    fn get(&mut self, family: &str, style: &'static str) -> Arc<FontFace> {
        self.0.entry((family.to_string(), style)).or_insert_with(|| FontDb::global().document_face(family, style)).clone()
    }
}

/// How a paragraph is set.
#[derive(Clone, Copy)]
struct Set {
    size: f64,
    align: Align,
    heading: bool,
    justify: bool,
}

/// A piece of a line: a word or the space after it, in one style.
struct Piece {
    text: String,
    style: Inline,
    width: f64,
    space: bool,
    /// A typeset formula (its `text` is empty).
    formula: Option<Formula>,
}

struct Ctx<'a> {
    look: &'a Look,
    /// Families named by spans (`Inline::font`).
    fonts: &'a [String],
    /// Nothing below this y is drawn (it is still measured).
    clip: f64,
    faces: Faces,
    canvas: Canvas,
    /// Formulas shown as source, with the reason (each source once).
    unset: Vec<(String, String)>,
}

/// Laid-out text: SVG elements and the size they need.
pub struct Drawing {
    body: String,
    pub width_pt: f64,
    pub height_pt: f64,
    /// Formulas shown as their source, with the reason: the engine refused them, or some of
    /// their characters have no glyph.
    pub unset: Vec<(String, String)>,
    /// The links, as their target and where a piece of their text is (`[x, y, w, h]`, points from
    /// the top left of the whole text); a link broken over lines has a box per piece.
    pub links: Vec<(String, [f64; 4])>,
}

impl Drawing {
    /// The SVG picture, `height` points tall when given: a window on the text, `scroll` points
    /// below its top.
    pub fn svg(&self, height: Option<f64>, scroll: f64) -> (String, f64, f64) {
        let (w, h) = (self.width_pt, height.unwrap_or(self.height_pt));
        let svg = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w:.2}pt\" height=\"{h:.2}pt\" viewBox=\"0 {scroll:.2} {w:.2} {h:.2}\">{}</svg>",
            self.body
        );
        (svg, w, h)
    }
}

/// `doc`'s blocks set in a column `width` points wide (`None`: as wide as the longest line);
/// nothing below `clip` is drawn, so a window on a long text stays a small picture.
pub fn draw(doc: &Doc, look: &Look, width: Option<f64>, clip: Option<f64>) -> Drawing {
    let blocks = &doc.blocks;
    let pad = look.size_pt * 0.3;
    let column = width.map(|w| (w - 2.0 * pad).max(look.size_pt));
    let mut cx = Ctx {
        look,
        fonts: &doc.fonts,
        clip: clip.unwrap_or(f64::INFINITY),
        faces: Faces(HashMap::new()),
        canvas: Canvas::default(),
        unset: Vec::new(),
    };
    let bottom = cx.blocks(blocks, pad, pad, column.unwrap_or(f64::INFINITY), 0);
    let mut svg = String::new();
    for (color, [x, y, rw, rh]) in &cx.canvas.rects {
        let _ = write!(svg, "<rect x=\"{x:.2}\" y=\"{y:.2}\" width=\"{rw:.2}\" height=\"{rh:.2}\" fill=\"{}\"/>", hex(*color));
    }
    for (color, path) in &cx.canvas.paths {
        let _ = write!(svg, "<path fill=\"{}\" d=\"{}\"/>", hex(*color), path.to_svg());
    }
    let links = cx.canvas.links.iter().filter_map(|(i, at)| Some((doc.links.get(usize::from(*i))?.clone(), *at))).collect();
    Drawing { body: svg, width_pt: width.unwrap_or(cx.canvas.right + pad), height_pt: bottom + pad, unset: cx.unset, links }
}

/// `source` typeset at `size` in `notation`; without one, as Typst math, or as LaTeX when Typst
/// refuses it and it has a backslash. Never as AsciiMath unasked: almost any text is valid
/// AsciiMath (`frobnicate` is ten letters), so a mistyped Typst name would pass unreported.
/// `Err` holds why it failed.
pub fn typeset(source: &str, notation: Option<Notation>, display: bool, size: f64) -> Result<Formula, String> {
    let engine = edu_math::engine();
    let request = |notation| Request { source, notation, display, size_pt: size, family: MATH_FAMILY };
    if let Some(n) = notation {
        return engine.layout(&request(n)).map_err(|e| e.to_string());
    }
    match engine.layout(&request(Notation::Typst)) {
        Ok(f) => Ok(f),
        Err(typst) if source.contains('\\') => {
            engine.layout(&request(Notation::Latex)).map_err(|latex| format!("{latex} (as LaTeX; as Typst: {typst})"))
        }
        Err(e) => Err(e.to_string()),
    }
}

/// The notation a formula run is read in: its own, the element's (`default`), or for `stem:`
/// AsciiMath (as in AsciiDoc); `None` lets [`typeset`] try Typst, then LaTeX.
pub fn notation_of(style: Inline, default: Option<Notation>) -> Option<Notation> {
    style.notation.or(default).or(style.stem.then_some(Notation::AsciiMath))
}

/// The face style name `deckcraft-fonts` uses for `bold` and `italic`.
fn style_name(bold: bool, italic: bool) -> &'static str {
    match (bold, italic) {
        (false, false) => "Regular",
        (true, false) => "Bold",
        (false, true) => "Italic",
        (true, true) => "Bold Italic",
    }
}

impl Ctx<'_> {
    /// Lay out `blocks` from `y` in the column at `x`, `width` wide; returns the y below them.
    fn blocks(&mut self, blocks: &[Block], x: f64, mut y: f64, width: f64, depth: usize) -> f64 {
        let size = self.look.size_pt;
        for (i, block) in blocks.iter().enumerate() {
            if i > 0 {
                // A list nested in an item sits close to the item's text.
                y += if depth > 0 && matches!(block, Block::List { .. }) { size * 0.15 } else { size * 0.5 };
            }
            y = match block {
                Block::Para(runs) => {
                    let set = Set { size, align: self.look.align, heading: false, justify: self.look.justify };
                    self.text(runs, x, y, width, set)
                }
                Block::Heading(level, runs) => {
                    let k = HEADING[(*level as usize).clamp(1, 6) - 1];
                    if i > 0 {
                        y += size * 0.3;
                    }
                    self.text(runs, x, y, width, Set { size: size * k, align: self.look.align, heading: true, justify: false })
                }
                Block::Code { language, text } => self.code(language, text, x, y, width),
                Block::Quote(inner) => {
                    let top = y;
                    let bar = (size * 0.15).max(1.0);
                    let bottom = self.quoted(inner, x + bar + size * 0.6, y, width - bar - size * 0.6, depth + 1);
                    self.canvas.rects.push((self.look.accent, [x, top, bar, bottom - top]));
                    bottom
                }
                Block::List { start, items } => self.list(*start, items, x, y, width, depth),
                Block::Rule => {
                    let t = (size * 0.06).max(0.75);
                    let w = if width.is_finite() { width } else { (self.canvas.right - x).max(size * 10.0) };
                    self.canvas.rects.push((self.look.rule, [x, y + size * 0.4, w, t]));
                    y + size * 0.8
                }
                Block::Table { align, rows } => self.table(align, rows, x, y, width),
            };
        }
        y
    }

    /// Quoted blocks: the same layout in the muted colour.
    fn quoted(&mut self, blocks: &[Block], x: f64, y: f64, width: f64, depth: usize) -> f64 {
        let first = self.canvas.paths.len();
        let bottom = self.blocks(blocks, x, y, width, depth);
        let (text, muted) = (self.look.text, self.look.muted);
        for (color, _) in &mut self.canvas.paths[first..] {
            if *color == text {
                *color = muted;
            }
        }
        bottom
    }

    fn list(&mut self, start: Option<u64>, items: &[Item], x: f64, mut y: f64, width: f64, depth: usize) -> f64 {
        let size = self.look.size_pt;
        let indent = size * 1.6;
        for (n, item) in items.iter().enumerate() {
            if n > 0 {
                y += size * 0.25;
            }
            let baseline = y + self.ascent(size, false);
            match (item.task, start) {
                (Some(done), _) => {
                    let side = size * 0.7;
                    let (bx, by) = (x + indent - side - size * 0.4, baseline - side);
                    self.boxed([bx, by, side, side], done);
                }
                (None, Some(first)) => {
                    let label = format!("{}.", first.saturating_add(n as u64));
                    let face = self.faces.get(&self.look.family, "Regular");
                    let w = glyphs(&face, size, &label, 0.0, 0.0).1;
                    let path = glyphs(&face, size, &label, x + indent - size * 0.4 - w, baseline).0;
                    self.canvas.paths.push((self.look.text, path));
                }
                (None, None) => {
                    let marker = ["•", "◦", "▪"][depth.min(2)];
                    let face = self.faces.get(&self.look.family, "Regular");
                    let w = glyphs(&face, size, marker, 0.0, 0.0).1;
                    let path = glyphs(&face, size, marker, x + indent - size * 0.5 - w, baseline).0;
                    self.canvas.paths.push((self.look.text, path));
                }
            }
            let bottom = self.blocks(&item.blocks, x + indent, y, (width - indent).max(size), depth + 1);
            y = bottom.max(y + size * LINE);
        }
        y
    }

    /// A check box: an outline, filled with the accent colour when done.
    fn boxed(&mut self, [x, y, w, h]: [f64; 4], done: bool) {
        let t = (w * 0.1).max(0.75);
        let c = self.look.text;
        if done {
            self.canvas.rects.push((self.look.accent, [x, y, w, h]));
        }
        self.canvas.rects.extend([(c, [x, y, w, t]), (c, [x, y + h - t, w, t]), (c, [x, y, t, h]), (c, [x + w - t, y, t, h])]);
    }

    /// The ascent of the body (or heading) face at `size`.
    fn ascent(&mut self, size: f64, heading: bool) -> f64 {
        let family = if heading { self.look.heading_family.clone() } else { self.look.family.clone() };
        let face = self.faces.get(&family, "Regular");
        let (ascent, descent) = face.vertical_metrics();
        let k = size / face.units_per_em();
        // Centre ascent + descent in the line pitch, as code blocks do.
        (size * LINE - (ascent + descent) * k) / 2.0 + ascent * k
    }

    fn face_for(&mut self, style: Inline, heading: bool) -> Arc<FontFace> {
        if style.code || style.math {
            return self.faces.get(&self.look.mono.clone(), style_name(style.bold, false));
        }
        let span = style.font.and_then(|i| self.fonts.get(usize::from(i)));
        let family = match span {
            Some(f) => f.clone(),
            None if heading => self.look.heading_family.clone(),
            None => self.look.family.clone(),
        };
        self.faces.get(&family, style_name(style.bold || heading, style.italic))
    }

    /// The colour of a span: a theme slot of the deck (or the element's own colours without a
    /// deck theme) or a fixed colour.
    fn paint(&self, paint: Paint) -> [u8; 3] {
        match paint {
            Paint::Rgb(c) => c,
            Paint::Slot(i) => match (self.look.deck, i) {
                (Some(d), i) => d.get(usize::from(i)).copied().unwrap_or(self.look.text),
                (None, 4..=9) => self.look.accent,
                (None, 10 | 11) => self.look.link,
                (None, _) => self.look.text,
            },
        }
    }

    fn piece_size(style: Inline, size: f64) -> f64 {
        if style.code || style.math { size * CODE } else { size }
    }

    /// `runs` as lines filling `width` from `y`; returns the y below the last line.
    fn text(&mut self, runs: &[Run], x: f64, y: f64, width: f64, set: Set) -> f64 {
        let Set { size, align, heading, justify } = set;
        let lines = self.lines(runs, width, size, heading);
        let count = lines.len();
        let pitch = size * LINE;
        let ascent = self.ascent(size, heading);
        let mut y = y;
        for (n, line) in lines.iter().enumerate() {
            let used: f64 = line.iter().map(|p| p.width).sum();
            // Justified: the room left goes to the spaces, on every line but the paragraph's last.
            let spaces = line.iter().filter(|p| p.space).count();
            let stretch = if justify && width.is_finite() && n + 1 < count && spaces > 0 { (width - used).max(0.0) / spaces as f64 } else { 0.0 };
            // A display formula is centred on its own line.
            let align = if line.iter().any(|p| p.style.display && p.formula.is_some()) && width.is_finite() { Align::Center } else { align };
            let mut pen = match align {
                Align::Left => x,
                Align::Center => x + (width - used).max(0.0) / 2.0,
                Align::Right => x + (width - used).max(0.0),
            };
            // Formulas taller or deeper than the text make room above and below the line.
            let gap = size * 0.15;
            let (above, below) = line
                .iter()
                .filter_map(|p| p.formula.as_ref())
                .fold((0.0f64, 0.0f64), |(a, b), f| (a.max(f.ascent + gap - ascent), b.max(f.descent + gap - (pitch - ascent))));
            let baseline = y + above + ascent;
            self.canvas.right = self.canvas.right.max(pen + used);
            if y > self.clip {
                y += pitch + above + below;
                continue;
            }
            for piece in line {
                let s = Self::piece_size(piece.style, size);
                if piece.style.mark {
                    self.canvas.rects.push((self.look.mark, [pen, y + pitch * 0.05, piece.width, pitch * 0.9]));
                } else if piece.style.code || (piece.style.math && piece.formula.is_none()) {
                    self.canvas.rects.push((self.look.code_bg, [pen, y + pitch * 0.1, piece.width, pitch * 0.8]));
                }
                let ink = if let Some(paint) = piece.style.color {
                    self.paint(paint)
                } else if piece.style.link {
                    self.look.link
                } else if piece.style.math && piece.formula.is_none() {
                    self.look.accent
                } else {
                    self.look.text
                };
                if let Some(f) = &piece.formula {
                    self.canvas.paths.push((ink, Affine::translate((pen, baseline)) * f.path.clone()));
                } else if !piece.space {
                    let face = self.face_for(piece.style, heading);
                    let (path, _) = glyphs(&face, s, &piece.text, pen, baseline);
                    self.canvas.paths.push((ink, path));
                }
                if let Some(href) = piece.style.href {
                    let w = piece.width + if piece.space { stretch } else { 0.0 };
                    // The pieces of one link on one line make one box.
                    match self.canvas.links.last_mut() {
                        Some((h, b)) if *h == href && b[1] == y && (b[0] + b[2] - pen).abs() < 0.01 => b[2] += w,
                        _ => self.canvas.links.push((href, [pen, y, w, pitch + above + below])),
                    }
                }
                let t = (size * 0.06).max(0.6);
                if piece.style.link || piece.style.underline {
                    self.canvas.rects.push((ink, [pen, baseline + size * 0.12, piece.width, t]));
                }
                if piece.style.strike {
                    self.canvas.rects.push((ink, [pen, baseline - size * 0.3, piece.width, t]));
                }
                pen += piece.width;
                if piece.space {
                    pen += stretch;
                }
            }
            self.canvas.right = self.canvas.right.max(pen);
            y += pitch + above + below;
        }
        y
    }

    /// `runs` broken into lines no wider than `width`.
    fn lines(&mut self, runs: &[Run], width: f64, size: f64, heading: bool) -> Vec<Vec<Piece>> {
        let mut lines: Vec<Vec<Piece>> = vec![Vec::new()];
        let mut used = 0.0;
        for run in runs {
            if run.text == "\n" {
                lines.push(Vec::new());
                used = 0.0;
                continue;
            }
            let shown;
            let text = if run.style.math {
                match self.formula(&run.text, self.notation(run.style), run.style.display, size) {
                    Some(f) => {
                        let line_empty = lines.last().is_none_or(Vec::is_empty);
                        if (run.style.display || used + f.width > width) && !line_empty {
                            end_line(&mut lines);
                            used = 0.0;
                        }
                        let piece = Piece { text: String::new(), style: run.style, width: f.width, space: false, formula: Some(f) };
                        push(&mut lines, piece, &mut used);
                        if run.style.display {
                            lines.push(Vec::new());
                            used = 0.0;
                        }
                        continue;
                    }
                    None => {
                        shown = if run.style.display { format!("$${}$$", run.text) } else { format!("${}$", run.text) };
                        &shown
                    }
                }
            } else {
                &run.text
            };
            let face = self.face_for(run.style, heading);
            let s = Self::piece_size(run.style, size);
            for word in split_keep_spaces(text) {
                let space = word.chars().all(char::is_whitespace);
                let w = glyphs(&face, s, word, 0.0, 0.0).1;
                let line_empty = lines.last().is_none_or(Vec::is_empty);
                if space {
                    if !line_empty {
                        push(
                            &mut lines,
                            Piece { text: " ".into(), style: run.style, width: w.min(s * 0.4).max(s * 0.2), space: true, formula: None },
                            &mut used,
                        );
                    }
                    continue;
                }
                if used + w > width && !line_empty {
                    end_line(&mut lines);
                    used = 0.0;
                }
                if w > width {
                    // A word wider than the column breaks between characters.
                    let mut piece = String::new();
                    let mut pw = 0.0;
                    for c in word.chars() {
                        let cw = glyphs(&face, s, c.encode_utf8(&mut [0; 4]), 0.0, 0.0).1;
                        if pw + cw > width - used && !(piece.is_empty() && used == 0.0) {
                            push(
                                &mut lines,
                                Piece { text: std::mem::take(&mut piece), style: run.style, width: pw, space: false, formula: None },
                                &mut used,
                            );
                            lines.push(Vec::new());
                            (used, pw) = (0.0, 0.0);
                        }
                        piece.push(c);
                        pw += cw;
                    }
                    if !piece.is_empty() {
                        push(&mut lines, Piece { text: piece, style: run.style, width: pw, space: false, formula: None }, &mut used);
                    }
                    continue;
                }
                push(&mut lines, Piece { text: word.to_string(), style: run.style, width: w, space: false, formula: None }, &mut used);
            }
        }
        if lines.len() > 1 && lines.last().is_some_and(Vec::is_empty) {
            lines.pop();
        }
        lines
    }

    /// `source` typeset, or `None` (and noted) when it must be shown as source.
    fn formula(&mut self, source: &str, notation: Option<Notation>, display: bool, size: f64) -> Option<Formula> {
        let why = match typeset(source, notation, display, size) {
            Ok(f) if f.missing.is_empty() => return Some(f),
            Ok(f) => format!("no glyph for {}", f.missing.iter().collect::<String>()),
            Err(e) => e,
        };
        if !self.unset.iter().any(|(s, _)| s == source) {
            self.unset.push((source.to_string(), why));
        }
        None
    }

    /// [`notation_of`] with this element's default.
    fn notation(&self, style: Inline) -> Option<Notation> {
        notation_of(style, self.look.math)
    }

    fn code(&mut self, language: &str, text: &str, x: f64, y: f64, width: f64) -> f64 {
        let size = self.look.size_pt * CODE;
        let pad = size * 0.5;
        let colored = edu_code::highlight::highlight_in(text, language, &self.look.code_theme, self.look.deck.as_ref());
        let (lines, background) = match colored {
            Ok(h) => (h.lines, h.background),
            Err(_) => (text.lines().map(|l| vec![edu_core::fallback::Span { text: l.to_string(), color: self.look.text }]).collect(), None),
        };
        let face = self.faces.get(&self.look.mono.clone(), "Regular");
        let pitch = size * 1.25;
        let ascent = {
            let (a, d) = face.vertical_metrics();
            let k = size / face.units_per_em();
            (pitch - (a + d) * k) / 2.0 + a * k
        };
        let inner = (width - 2.0 * pad).max(size);
        let mut row = 0usize;
        let mut paths = Vec::new();
        let mut widest: f64 = 0.0;
        for spans in &lines {
            let mut pen = x + pad;
            for span in spans {
                let expanded = span.text.replace('\t', "    ");
                for c in expanded.chars() {
                    let s = c.encode_utf8(&mut [0; 4]).to_string();
                    let cw = glyphs(&face, size, &s, 0.0, 0.0).1;
                    if pen + cw > x + pad + inner && pen > x + pad {
                        row += 1;
                        pen = x + pad;
                    }
                    let top = y + pad + row as f64 * pitch;
                    if top > self.clip {
                        pen += cw;
                        widest = widest.max(pen - x);
                        continue;
                    }
                    let (path, end) = glyphs(&face, size, &s, pen, top + ascent);
                    if !c.is_whitespace() {
                        paths.push((span.color, path));
                    }
                    pen = end;
                    widest = widest.max(pen - x);
                }
            }
            row += 1;
        }
        let height = row.max(1) as f64 * pitch + 2.0 * pad;
        let box_w = if width.is_finite() { width } else { widest + pad };
        self.canvas.rects.push((background.unwrap_or(self.look.code_bg), [x, y, box_w, height]));
        self.canvas.paths.extend(paths);
        self.canvas.right = self.canvas.right.max(x + box_w);
        y + height
    }

    fn table(&mut self, align: &[Align], rows: &[Vec<Vec<Run>>], x: f64, y: f64, width: f64) -> f64 {
        let size = self.look.size_pt;
        let pad = size * 0.35;
        let cols = rows.iter().map(Vec::len).max().unwrap_or(0).max(1);
        // Natural width (one line) and narrowest width (the longest word) of each column.
        let mut natural = vec![0.0f64; cols];
        let mut narrow = vec![0.0f64; cols];
        for (r, row) in rows.iter().enumerate() {
            for (c, cell) in row.iter().enumerate() {
                let lines = self.lines(cell, f64::INFINITY, size, r == 0);
                let one: f64 = lines.iter().map(|l| l.iter().map(|p| p.width).sum::<f64>()).fold(0.0, f64::max);
                let word = lines.iter().flatten().map(|p| p.width).fold(0.0, f64::max);
                natural[c] = natural[c].max(one + 2.0 * pad);
                narrow[c] = narrow[c].max(word + 2.0 * pad);
            }
        }
        let total: f64 = natural.iter().sum();
        let widths: Vec<f64> = if total <= width || !width.is_finite() {
            natural.clone()
        } else {
            let min: f64 = narrow.iter().sum();
            let spare = (width - min).max(0.0);
            let stretch: f64 = natural.iter().zip(&narrow).map(|(n, m)| n - m).sum::<f64>().max(1e-9);
            natural.iter().zip(&narrow).map(|(n, m)| m + spare * (n - m) / stretch).collect()
        };
        let table_w: f64 = widths.iter().sum();
        let t = (size * 0.05).max(0.6);
        let mut top = y;
        for (r, row) in rows.iter().enumerate() {
            let mut bottom = top;
            let mut cx = x;
            for (c, w) in widths.iter().enumerate() {
                if let Some(cell) = row.get(c) {
                    let a = align.get(c).copied().unwrap_or_default();
                    let b = self.text(cell, cx + pad, top + pad * 0.5, w - 2.0 * pad, Set { size, align: a, heading: r == 0, justify: false });
                    bottom = bottom.max(b + pad * 0.5);
                }
                cx += w;
            }
            bottom = bottom.max(top + size * LINE);
            if r == 0 {
                self.canvas.rects.push((self.look.code_bg, [x, top, table_w, bottom - top]));
            }
            self.canvas.rects.push((self.look.rule, [x, bottom - t / 2.0, table_w, if r == 0 { t * 2.0 } else { t }]));
            top = bottom;
        }
        self.canvas.rects.push((self.look.rule, [x, y, table_w, t]));
        self.canvas.right = self.canvas.right.max(x + table_w);
        top
    }
}

/// Start a new line, dropping the space that ended the current one.
fn end_line(lines: &mut Vec<Vec<Piece>>) {
    if let Some(last) = lines.last_mut()
        && last.last().is_some_and(|p| p.space)
    {
        last.pop();
    }
    lines.push(Vec::new());
}

fn push(lines: &mut [Vec<Piece>], piece: Piece, used: &mut f64) {
    *used += piece.width;
    if let Some(last) = lines.last_mut() {
        last.push(piece);
    }
}

/// `text` cut into words and the runs of spaces between them, in order.
fn split_keep_spaces(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut in_space = None;
    for (i, c) in text.char_indices() {
        let space = c.is_whitespace();
        if in_space.is_some_and(|s| s != space) {
            out.push(&text[start..i]);
            start = i;
        }
        in_space = Some(space);
    }
    if start < text.len() {
        out.push(&text[start..]);
    }
    out
}
