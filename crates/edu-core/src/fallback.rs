//! # fallback — the static picture of an Edu element (D-022, D-029, D-030)
//!
//! ## What it does
//! Turns lines of coloured text into the two fallback images an Edu element carries: an SVG
//! (`PictureFill.svg`, drawn by DeckCraft with seam S2 and by PowerPoint as `svgBlip`) and a PNG
//! raster (`PictureFill.media`, for every other reader). Text is written as **paths**, because
//! the SVG renderer draws no `<text>` (D-029) and a viewer may lack the font anyway.
//!
//! ## Libraries used and why
//! - `deckcraft-fonts`: the same font choice (`document_face`, with metric-compatible
//!   substitutes), shaping and glyph outlines as slide text, so code looks like slide text.
//! - `kurbo`: glyph outlines are `BezPath`s, which print themselves as SVG path data.
//! - `deckcraft-render`: `rasterize_svg` draws the SVG for the PNG (the SVG is the source of truth).
//! - `image`: PNG encoding.
//!
//! ## Rust concepts used here
//! - `Affine` transforms compose with `*` (right to left): `translate * scale` scales the outline
//!   from font units to points first, then moves it to its pen position.
//! - `std::fmt::Write` lets `write!` append to a `String`; writing to a `String` cannot fail, so the
//!   result is ignored with `let _ =`.
//!
//! ## Upstream touch points
//! - `deckcraft_render::rasterize_svg` (pub re-export added by seam S2).

use std::fmt::Write as _;

use deckcraft_fonts::FontDb;
use kurbo::{Affine, BezPath};

use crate::Error;

/// Pixels per point of the PNG raster: 144 dpi, upstream's default export scale.
pub const PNG_PX_PER_PT: f64 = 2.0;
/// A tab advances to the next multiple of this many spaces.
const TAB: usize = 4;

/// An sRGB colour.
pub type Rgb = [u8; 3];

/// A run of text in one colour.
#[derive(Clone, Debug, PartialEq)]
pub struct Span {
    pub text: String,
    pub color: Rgb,
}

/// How a block of text lines is set.
#[derive(Clone, Debug, PartialEq)]
pub struct TextStyle {
    /// Font family, resolved like slide text (a missing family falls back the same way).
    pub family: String,
    pub size_pt: f64,
    /// Line pitch as a multiple of `size_pt`.
    pub line_height: f64,
    /// Space around the text on every side.
    pub padding_pt: f64,
    pub background: Option<Rgb>,
}

/// An element's fallback pictures and their size in points.
#[derive(Clone, Debug, PartialEq)]
pub struct Fallback {
    pub svg: Vec<u8>,
    pub png: Vec<u8>,
    pub width_pt: f64,
    pub height_pt: f64,
}

/// A block of text lines as an element draws it: a window on the lines, with optional line
/// numbers and highlighted lines.
#[derive(Clone, Copy, Debug)]
pub struct TextBlock<'a> {
    pub lines: &'a [Vec<Span>],
    pub style: &'a TextStyle,
    /// The picture's size in points: a window on the text, which is cut at its edges. `None` fits
    /// the whole text.
    pub size: Option<(f64, f64)>,
    /// Index (0-based) of the first line shown.
    pub first_line: usize,
    /// Colour of the line numbers (lines are numbered from 1), or `None` for no numbers.
    pub numbers: Option<Rgb>,
    /// 0-based inclusive line ranges drawn on a band of `band`.
    pub bands: &'a [(usize, usize)],
    pub band: Rgb,
}

/// `lines` (each a sequence of spans) set in `style`, whole, as SVG and PNG.
pub fn text_lines(lines: &[Vec<Span>], style: &TextStyle) -> Result<Fallback, Error> {
    text_block(&TextBlock { lines, style, size: None, first_line: 0, numbers: None, bands: &[], band: [0, 0, 0] })
}

/// `block` as SVG and PNG.
pub fn text_block(block: &TextBlock) -> Result<Fallback, Error> {
    let (svg, width_pt, height_pt) = text_svg(block);
    let png = png(svg.as_bytes(), width_pt.max(height_pt))?;
    Ok(Fallback { svg: svg.into_bytes(), png, width_pt, height_pt })
}

/// Glyph outlines of `text` with its pen starting at `x` on `baseline`, and where the pen ends.
fn run(face: &deckcraft_fonts::FontFace, k: f64, text: &str, mut x: f64, baseline: f64) -> (BezPath, f64) {
    let db = FontDb::global();
    let mut path = BezPath::new();
    for g in deckcraft_fonts::shape(face, text, &[], |c| c) {
        let at = Affine::translate((x + g.x_offset as f64 * k, baseline - g.y_offset as f64 * k)) * Affine::scale(k);
        path.extend(at * db.outline(face, g.gid).as_ref().clone());
        x += g.x_advance as f64 * k;
    }
    (path, x)
}

/// The SVG of `b` and its width and height in points.
fn text_svg(b: &TextBlock) -> (String, f64, f64) {
    let style = b.style;
    let face = FontDb::global().document_face(&style.family, "Regular");
    let k = style.size_pt / face.units_per_em();
    let (ascent, descent) = face.vertical_metrics();
    let pitch = style.size_pt * style.line_height;
    let pad = style.padding_pt;
    // Centre the font's ascent + descent in each line's pitch.
    let first_baseline = pad + (pitch - (ascent + descent) * k) / 2.0 + ascent * k;
    let first = b.first_line.min(b.lines.len());
    let room = match b.size {
        Some((_, h)) => ((h - pad) / pitch).ceil().max(0.0) as usize,
        None => usize::MAX,
    };
    let shown = &b.lines[first..][..room.min(b.lines.len() - first)];
    // The gutter fits the widest number shown; numbers are right-aligned in it.
    let gutter = b.numbers.map(|_| {
        let widest = (first + shown.len()).max(1).to_string().len();
        run(&face, k, &"0".repeat(widest), 0.0, 0.0).1 + style.size_pt
    });
    let text_x = pad + gutter.unwrap_or(0.0);
    let mut paths: Vec<(Rgb, BezPath)> = Vec::new();
    let mut widest: f64 = 0.0;
    for (j, line) in shown.iter().enumerate() {
        let baseline = first_baseline + j as f64 * pitch;
        if let (Some(color), Some(g)) = (b.numbers, gutter) {
            let number = (first + j + 1).to_string();
            let width = run(&face, k, &number, 0.0, 0.0).1;
            paths.push((color, run(&face, k, &number, pad + g - style.size_pt - width, baseline).0));
        }
        let mut x = text_x;
        let mut column = 0;
        for span in line {
            let (path, end) = run(&face, k, &expand_tabs(&span.text, &mut column), x, baseline);
            x = end;
            if !path.elements().is_empty() {
                paths.push((span.color, path));
            }
        }
        widest = widest.max(x);
    }
    let (width, height) = b.size.unwrap_or((widest.max(text_x) + pad, shown.len().max(1) as f64 * pitch + 2.0 * pad));
    let mut svg =
        format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width:.2}pt\" height=\"{height:.2}pt\" viewBox=\"0 0 {width:.2} {height:.2}\">");
    if let Some(bg) = style.background {
        let _ = write!(svg, "<rect width=\"{width:.2}\" height=\"{height:.2}\" fill=\"{}\"/>", hex(bg));
    }
    for j in 0..shown.len() {
        if b.bands.iter().any(|&(from, to)| (from..=to).contains(&(first + j))) {
            let y = pad + j as f64 * pitch;
            let _ = write!(svg, "<rect y=\"{y:.2}\" width=\"{width:.2}\" height=\"{pitch:.2}\" fill=\"{}\"/>", hex(b.band));
        }
    }
    if let (Some(color), Some(g)) = (b.numbers, gutter) {
        let x = pad + g - style.size_pt / 2.0;
        let _ = write!(svg, "<rect x=\"{x:.2}\" width=\"0.6\" height=\"{height:.2}\" fill=\"{}\"/>", hex(color));
    }
    for (color, path) in paths {
        let _ = write!(svg, "<path fill=\"{}\" d=\"{}\"/>", hex(color), path.to_svg());
    }
    svg.push_str("</svg>");
    (svg, width, height)
}

/// `text` with tabs replaced by spaces up to the next tab stop; `column` carries across spans.
fn expand_tabs(text: &str, column: &mut usize) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if c == '\t' {
            let n = TAB - *column % TAB;
            out.extend(std::iter::repeat_n(' ', n));
            *column += n;
        } else {
            out.push(c);
            *column += 1;
        }
    }
    out
}

fn hex([r, g, b]: Rgb) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// The PNG of `svg`, whose longer side is `longest_pt` points, at [`PNG_PX_PER_PT`].
pub fn png(svg: &[u8], longest_pt: f64) -> Result<Vec<u8>, Error> {
    let side = (longest_pt * PNG_PX_PER_PT).ceil().max(1.0) as u32;
    let img = deckcraft_render::rasterize_svg(svg, side).ok_or_else(|| Error::Fallback("the SVG could not be drawn".into()))?;
    let mut out = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(img).write_to(&mut out, image::ImageFormat::Png).map_err(|e| Error::Fallback(e.to_string()))?;
    Ok(out.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: Rgb = [220, 0, 0];
    const BLUE: Rgb = [0, 0, 220];

    fn style() -> TextStyle {
        TextStyle { family: "Courier New".into(), size_pt: 14.0, line_height: 1.2, padding_pt: 6.0, background: Some([255, 255, 255]) }
    }

    fn span(text: &str, color: Rgb) -> Span {
        Span { text: text.into(), color }
    }

    #[test]
    fn text_becomes_coloured_paths_and_the_box_grows_with_the_text() {
        let short = vec![vec![span("def", BLUE), span(" f():", RED)]];
        let (svg, w, h) = text_svg(&block(&short, &style()));
        assert!(!svg.contains("<text"), "text is drawn as paths");
        assert_eq!(svg.matches("<path").count(), 2, "one path per non-empty span");
        assert!(svg.contains("#0000dc") && svg.contains("#dc0000"));
        let longer = vec![vec![span("def", BLUE), span(" function_name():", RED)], vec![span("    return 1", RED)]];
        let (_, w2, h2) = text_svg(&block(&longer, &style()));
        assert!(w2 > w && h2 > h, "{w}x{h} vs {w2}x{h2}");
    }

    #[test]
    fn a_monospace_tab_lines_up_with_spaces() {
        let tab = text_svg(&block(&[vec![span("\tx", RED)]], &style())).1;
        let spaces = text_svg(&block(&[vec![span("    x", RED)]], &style())).1;
        assert!((tab - spaces).abs() < 1e-6, "{tab} vs {spaces}");
    }

    #[test]
    fn the_png_shows_the_text_colour_on_the_background_at_the_svg_aspect() {
        let fallback = text_lines(&[vec![span("MMMMMMMM", RED)], vec![span("WWWWWWWW", RED)]], &style()).unwrap();
        let img = image::load_from_memory(&fallback.png).unwrap().to_rgba8();
        let aspect = img.width() as f64 / img.height() as f64;
        assert!((aspect - fallback.width_pt / fallback.height_pt).abs() < 0.05, "aspect {aspect}");
        assert!(img.width() as f64 >= fallback.width_pt * PNG_PX_PER_PT - 1.0, "sharper than 1 px per point");
        assert!(img.pixels().any(|p| p[0] > 180 && p[1] < 60 && p[2] < 60), "red text drawn");
        assert_eq!(img.get_pixel(0, 0).0, [255, 255, 255, 255], "background in the corner");
    }

    fn block<'a>(lines: &'a [Vec<Span>], style: &'a TextStyle) -> TextBlock<'a> {
        TextBlock { lines, style, size: None, first_line: 0, numbers: None, bands: &[], band: [255, 240, 160] }
    }

    #[test]
    fn a_window_has_its_own_size_and_cuts_the_text_without_scaling_it() {
        let lines: Vec<Vec<Span>> = (0..20).map(|i| vec![span(&format!("line {i} with some words"), RED)]).collect();
        let st = style();
        let (_, w, h) = text_svg(&block(&lines, &st));
        let (svg, ww, wh) = text_svg(&TextBlock { size: Some((w / 2.0, h / 4.0)), ..block(&lines, &st) });
        assert_eq!((ww, wh), (w / 2.0, h / 4.0));
        assert!(svg.matches("<path").count() < 20 / 2, "only the lines in the window are drawn");
        let one = |svg: &str| svg.split("d=\"").nth(1).map(|d| d.chars().take(40).collect::<String>());
        assert_eq!(one(&svg), one(&text_svg(&block(&lines, &st)).0), "the first line is drawn at the same place and size");
    }

    #[test]
    fn line_numbers_add_a_gutter_and_bands_mark_lines() {
        let lines = vec![vec![span("a", RED)], vec![span("b", RED)], vec![span("c", RED)]];
        let st = style();
        let (plain, w, _) = text_svg(&block(&lines, &st));
        let (numbered, wn, _) = text_svg(&TextBlock { numbers: Some(BLUE), ..block(&lines, &st) });
        assert!(wn > w, "the gutter widens the block");
        assert_eq!(numbered.matches("#0000dc").count() - plain.matches("#0000dc").count(), 3 + 1, "three numbers and a rule");
        let (banded, _, _) = text_svg(&TextBlock { bands: &[(1, 2)], ..block(&lines, &st) });
        assert_eq!(banded.matches("#fff0a0").count(), 2);
        let (scrolled, _, _) = text_svg(&TextBlock { first_line: 2, bands: &[(0, 1)], ..block(&lines, &st) });
        assert_eq!((scrolled.matches("<path").count(), scrolled.matches("#fff0a0").count()), (1, 0), "lines above the window are gone");
    }

    #[test]
    fn no_lines_still_give_a_drawable_picture() {
        let fallback = text_lines(&[], &style()).unwrap();
        assert!(fallback.width_pt > 0.0 && fallback.height_pt > 0.0);
        assert!(image::load_from_memory(&fallback.png).is_ok());
    }
}
