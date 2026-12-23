//! # flow — a slide's boxes laid out as a browser lays out the reveal.js page (F11c, D-085)
//!
//! Positions are worked out in the CSS pixels of the reveal.js canvas (`revealjs_width` ×
//! `revealjs_height`, 960 × 700 by default), the size the lesson was written for; reveal.js
//! scales that canvas to the screen, and the import scales it to the slide the same way.
//!
//! The rules followed, from reveal.js and the lesson's CSS: the title, then each box in reading
//! order; boxes styled `inline-block` sit side by side in rows centred on the slide (wrapping
//! when a row is full), others take the slide's width; inside a box, items stack with the theme's
//! block margin, listings take 90 % of the width with their type at 0.55 em, pictures keep their
//! lesson size and float right when asked. The content is centred vertically, and shrunk as a
//! whole when it is taller than the slide (reported, as reveal.js would let it overflow).
//!
//! What a box measures comes from a [`Measure`], so this module needs no fonts or files and is
//! tested alone.

use crate::css::{BoxStyle, Len, Rgb, Sheet, Theme};
use crate::parse::{Item, Side, Slide};

/// reveal.js sets listings at this share of the text size.
pub const CODE_EM: f64 = 0.55;
/// Listings take this share of their box's width.
const CODE_WIDTH: f64 = 0.9;
/// A listing is at most this share of the canvas height (the lesson's `pre code { max-height }`).
const CODE_MAX_VH: f64 = 0.8;
/// Our code element's line pitch and padding, in its type size (see `edu_code::kind`).
pub const CODE_PITCH: f64 = 1.25;
pub const CODE_PAD: f64 = 0.6;
/// Monospace advance, in its type size.
const MONO_ADVANCE: f64 = 0.6;
/// A listing is shrunk to fit its width down to this share of its size; below, its lines wrap.
const CODE_MIN_SHRINK: f64 = 0.6;
/// Space between boxes in a row, in pixels (the white space between inline blocks).
const ROW_GAP: f64 = 4.0;
/// Heading line height and the space under the title, in its type size / pixels.
const HEADING_LINE: f64 = 1.2;
const HEADING_GAP: f64 = 20.0;

/// What a box's content needs, from fonts and files.
pub trait Measure {
    /// Height in pixels of Markdown `md` set `font` pixels high in a column `width` wide.
    fn text(&self, md: &str, width: f64, font: f64, align: Option<&str>) -> f64;
    /// Height in pixels of the slide title set in the heading font.
    fn title(&self, text: &str, width: f64, font: f64) -> f64;
    /// A picture's own size in pixels.
    fn picture(&self, path: &str) -> Option<(f64, f64)>;
    /// The length of each line of a listing, in characters.
    fn code(&self, item: &Item) -> Vec<usize>;
}

/// Something to draw, in canvas pixels.
#[derive(Clone, Debug, PartialEq)]
pub enum What {
    Title {
        level: u8,
    },
    /// A box's border and fill, drawn under its items.
    Frame {
        fill: Option<Rgb>,
        opacity: f64,
        border: Option<(f64, Rgb)>,
        radius: f64,
    },
    /// `wrap`: a listing whose long lines continue on the next rows (shrinking it to its width
    /// would make it unreadable); `fit`: a listing shrunk to its box (otherwise it scrolls).
    Item {
        item: Item,
        color: Option<Rgb>,
        align: Option<String>,
        wrap: bool,
        fit: bool,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    pub what: What,
    pub rect: [f64; 4],
    /// The type size in pixels (titles, text, listings).
    pub font: f64,
}

/// A slide laid out.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layout {
    pub placed: Vec<Placed>,
    /// Below 1 when the content was shrunk to fit the slide.
    pub scale: f64,
}

/// One box's parts, relative to its top left corner, and its outer size.
struct Built {
    parts: Vec<Placed>,
    w: f64,
    h: f64,
    margin: [f64; 2],
}

/// Where an item goes: a column `room` wide from `x`, at `y`, with type `font` pixels high.
#[derive(Clone, Copy)]
struct Col {
    x: f64,
    y: f64,
    room: f64,
    font: f64,
    /// The height a lone listing fills (a box of fixed height).
    fill: Option<f64>,
    /// The box scrolls: a listing keeps its size instead of shrinking.
    scroll: bool,
}

struct Ctx<'a> {
    theme: &'a Theme,
    m: &'a dyn Measure,
}

fn shift(parts: &mut [Placed], dx: f64, dy: f64) {
    for p in parts {
        p.rect[0] += dx;
        p.rect[1] += dy;
    }
}

impl Ctx<'_> {
    fn canvas_h(&self) -> f64 {
        self.theme.canvas.1
    }

    /// The items of one box (each with the style of its own roles), `width` wide outside its
    /// border.
    fn boxed(&self, items: &[(Item, BoxStyle)], style: &BoxStyle, width: f64, font: f64) -> Built {
        let border = style.border.map_or(0.0, |b| b.0);
        let inset = border + style.padding;
        let inner_w = (width - 2.0 * inset).max(font);
        let gap = self.theme.block_margin;
        let mut parts = Vec::new();
        let mut y = inset;
        // A floated picture narrows what follows until its bottom.
        let mut float: Option<Float> = None;
        let fixed = style.height.map(|h| h.of(width, self.canvas_h(), font));
        let alone = items.len() == 1;
        let fill = fixed.filter(|_| alone).map(|f| (f - 2.0 * inset - 2.0 * gap).max(font));
        for (item, own) in items {
            let beside = float.filter(|f| y < f.bottom);
            let (x, room) = beside.map_or((inset, inner_w), |f| (f.from, f.to - f.from));
            // An item's own roles set its colour, alignment and size within the box's.
            let look = BoxStyle { color: own.color.or(style.color), align: own.align.clone().or_else(|| style.align.clone()), ..BoxStyle::default() };
            let font = own.font.map_or(font, |l| l.of(room, self.canvas_h(), font));
            let (dy, p) = self.item(item, &look, Col { x, y, room, font, fill, scroll: style.scroll || own.scroll });
            if beside.is_none()
                && let Some(f) = Float::of(item, &p, (inset, inset + inner_w), self.theme.picture_margin)
            {
                // What follows flows beside it, from the same top.
                float = Some(f);
            } else {
                y += dy;
            }
            parts.push(p);
        }
        if let Some(f) = float {
            y = y.max(f.bottom);
        }
        let mut h = y + inset;
        if let Some(f) = fixed {
            // A box of fixed height: a lone page fills it (a listing already does).
            if let Some(p) = parts.first_mut().filter(|p| alone && matches!(&p.what, What::Item { item: Item::Docs { .. }, .. })) {
                p.rect[3] = (f - 2.0 * inset - 2.0 * gap).max(font);
            }
            h = f;
        }
        if let Some(max) = style.max_height.map(|m| m.of(width, self.canvas_h(), font)) {
            h = h.min(max);
        }
        if style.drawn() {
            let what = What::Frame { fill: style.background, opacity: style.opacity, border: style.border, radius: style.radius };
            let frame = Placed { what, rect: [0.0, 0.0, width, h], font };
            parts.insert(0, frame);
        }
        Built { parts, w: width, h, margin: style.margin }
    }

    /// One item in `col`: the height it takes (margins included) and what to draw.
    fn item(&self, item: &Item, style: &BoxStyle, col: Col) -> (f64, Placed) {
        let Col { x, y, room, font, fill, scroll } = col;
        let gap = self.theme.block_margin;
        let align = style.align.clone().or_else(|| self.theme.paragraph_align.clone());
        let placed_as = |rect: [f64; 4], font: f64, wrap: bool, fit: bool| Placed {
            what: What::Item { item: item.clone(), color: style.color, align: align.clone(), wrap, fit },
            rect,
            font,
        };
        let placed = |rect: [f64; 4], font: f64| placed_as(rect, font, false, false);
        match item {
            Item::Text(md) | Item::Diagram { source: md, .. } | Item::Docs { symbol: md, .. } => {
                let h = self.m.text(md, room, font, align.as_deref());
                (h + 2.0 * gap, placed([x, y + gap, room, h], font))
            }
            Item::Code { .. } | Item::CodeFile { .. } => {
                let size = font * CODE_EM;
                let lines = self.m.code(item);
                let w = room * CODE_WIDTH;
                let pad = 2.0 * CODE_PAD * size;
                let cols = lines.iter().copied().max().unwrap_or(1).max(1);
                let natural_w = cols as f64 * MONO_ADVANCE * size + pad;
                let natural_h = lines.len().max(1) as f64 * CODE_PITCH * size + pad;
                let wide = (w / natural_w).min(1.0);
                let max_h = fill.unwrap_or(self.canvas_h() * CODE_MAX_VH);
                let tall = (max_h / (natural_h * wide)).min(1.0);
                let rect = |h: f64| [x + (room - w) / 2.0, y + gap, w, h];
                if !scroll && wide * tall >= CODE_MIN_SHRINK {
                    // Shrunk to fit its width and the height it may take.
                    let h = fill.unwrap_or(natural_h * wide * tall);
                    return (h + 2.0 * gap, placed_as(rect(h), size, false, true));
                }
                // Too big to shrink readably, or in a scrolling box: a window at the listing's
                // size, long lines wrapping.
                let per_row = ((w - pad) / (MONO_ADVANCE * size)).max(1.0);
                let rows: f64 = lines.iter().map(|n| (*n as f64 / per_row).ceil().max(1.0)).sum();
                let h = fill.unwrap_or((rows.max(1.0) * CODE_PITCH * size + pad).min(max_h));
                (h + 2.0 * gap, placed_as(rect(h), size, wide < 1.0, false))
            }
            Item::Picture { path, float, width, height, .. } => {
                let [mv, mh] = self.theme.picture_margin;
                let Some((pw, ph)) = self.m.picture(path).filter(|(w, h)| *w > 0.0 && *h > 0.0) else {
                    // Not found: a line of text says so.
                    let h = font * 1.3;
                    return (h + 2.0 * gap, placed([x, y + gap, room, h], font));
                };
                let of = |l: &Len| l.of(room, self.canvas_h(), font);
                let (mut w, mut h) = match (width.as_ref().map(of), height.as_ref().map(of)) {
                    (Some(w), Some(h)) => (w, h),
                    (Some(w), None) => (w, w * ph / pw),
                    (None, Some(h)) => (h * pw / ph, h),
                    (None, None) => (pw, ph),
                };
                // reveal.js keeps pictures inside 95 % of their box and of the slide.
                let k = ((room - 2.0 * mh) * 0.95 / w).min(self.canvas_h() * 0.95 / h).min(1.0);
                (w, h) = (w * k, h * k);
                let px = match float {
                    Some(Side::Right) => x + room - w - mh,
                    Some(Side::Left) => x + mh,
                    None if style.align.as_deref() == Some("left") => x + mh,
                    None => x + (room - w) / 2.0,
                };
                (h + 2.0 * mv, placed([px, y + mv, w, h], font))
            }
            Item::Arrow { width, height, .. } => {
                // The macro's SVG keeps its square viewBox: the arrow is the smaller side's square,
                // centred in the box it asks for.
                let k = ((room / width).min(self.canvas_h() * 0.95 / height)).min(1.0);
                let (w, h) = (width * k, height * k);
                let side = w.min(h);
                let left = match style.align.as_deref() {
                    Some("left") => x,
                    Some("right") => x + room - w,
                    _ => x + (room - w) / 2.0,
                };
                (h + 2.0 * gap, placed([left + (w - side) / 2.0, y + gap + (h - side) / 2.0, side, side], font))
            }
            Item::Launch { caption, .. } => {
                // The lessons' run links are centred buttons.
                let h = font * 1.9;
                let w = (caption.chars().count() as f64 * 0.55 * font + 2.4 * font).min(room);
                (h + gap, placed([x + (room - w) / 2.0, y + gap / 2.0, w, h], font * 0.8))
            }
        }
    }
}

/// A floated picture: the column it leaves free beside it, until its bottom.
#[derive(Clone, Copy, Debug)]
struct Float {
    from: f64,
    to: f64,
    bottom: f64,
}

impl Float {
    /// The float `item` makes, placed at `p` in the column `(left, right)`: a picture asked to
    /// float, and found (a missing one is a line of text as wide as the column).
    fn of(item: &Item, p: &Placed, (left, right): (f64, f64), [mv, mh]: [f64; 2]) -> Option<Float> {
        let Item::Picture { float: Some(side), .. } = item else { return None };
        if p.rect[2] >= (right - left) * 0.96 {
            return None;
        }
        let bottom = p.rect[1] + p.rect[3] + mv;
        Some(match side {
            Side::Right => Float { from: left, to: p.rect[0] - mh, bottom },
            Side::Left => Float { from: p.rect[0] + p.rect[2] + mh, to: right, bottom },
        })
    }
}

/// Lay out `slide` (a title slide when `level` is 1, with `extra` text under its content: the
/// author) on the theme's canvas, with the boxes' classes from `sheet`.
pub fn layout(slide: &Slide, extra: Option<&str>, theme: &Theme, sheet: &Sheet, m: &dyn Measure) -> Layout {
    let cx = Ctx { theme, m };
    let (cw, ch) = theme.canvas;
    let font = theme.font_px;
    let mut placed = Vec::new();
    let mut y = 0.0;
    if !slide.title.is_empty() && !slide.hide_title {
        let level = slide.level.clamp(1, 3);
        let size = theme.headings[if level == 1 { 0 } else { 1 }] * font;
        let text = if theme.heading_upper { slide.title.to_uppercase() } else { slide.title.clone() };
        let h = m.title(&text, cw, size).max(size * HEADING_LINE);
        placed.push(Placed { what: What::Title { level }, rect: [0.0, 0.0, cw, h], font: size });
        y = h + HEADING_GAP;
    }
    // A row of inline boxes waiting to be centred.
    let mut row: Vec<Built> = Vec::new();
    let flush = |row: &mut Vec<Built>, y: &mut f64, placed: &mut Vec<Placed>| {
        if row.is_empty() {
            return;
        }
        let total: f64 = row.iter().map(|b| b.w + 2.0 * b.margin[1]).sum::<f64>() + ROW_GAP * (row.len() - 1) as f64;
        let mut x = ((cw - total) / 2.0).max(0.0);
        let tallest = row.iter().map(|b| b.h + 2.0 * b.margin[0]).fold(0.0, f64::max);
        for mut b in row.drain(..) {
            shift(&mut b.parts, x + b.margin[1], *y + b.margin[0]);
            placed.extend(b.parts);
            x += b.w + 2.0 * b.margin[1] + ROW_GAP;
        }
        *y += tallest;
    };
    let mut boxes: Vec<(Vec<(Item, BoxStyle)>, BoxStyle)> = slide
        .boxes
        .iter()
        .map(|b| {
            let own = |k: usize| b.inner.get(k).map(|r| BoxStyle::of(r, sheet)).unwrap_or_default();
            (b.items.iter().enumerate().map(|(k, i)| (i.clone(), own(k))).collect(), BoxStyle::of(&b.roles, sheet))
        })
        .collect();
    if let Some(author) = extra.filter(|a| !a.is_empty()) {
        boxes.push((vec![(Item::Text(author.to_string()), BoxStyle::default())], BoxStyle { align: Some("center".into()), ..BoxStyle::default() }));
    }
    // A picture floated at the slide's level.
    let mut float: Option<Float> = None;
    for (items, mut style) in boxes {
        if slide.level == 1 && style.align.is_none() {
            // The title slide's text is centred like its title.
            style.align = Some("center".into());
        }
        let scale = style.scale.unwrap_or(1.0);
        let bfont = style.font.map_or(font, |l| l.of(cw, ch, font)) * scale;
        let beside = float.filter(|f| y < f.bottom && !style.inline);
        let (left, free) = beside.map_or((0.0, cw), |f| (f.from, f.to - f.from));
        let width = style.width.map_or(cw, |w| w.of(cw, ch, font) * scale).min(free);
        let built = cx.boxed(&items, &style, width, bfont);
        let picture = built.parts.iter().find(|p| matches!(p.what, What::Item { .. })).cloned();
        if let (None, false, [(item, _)], Some(p)) = (beside, style.inline, &items[..], picture)
            && let Some(f) = Float::of(item, &p, (0.0, width), theme.picture_margin)
        {
            flush(&mut row, &mut y, &mut placed);
            let mut b = built;
            shift(&mut b.parts, 0.0, y);
            float = Some(Float { bottom: f.bottom + y, ..f });
            placed.extend(b.parts);
            continue;
        }
        if style.inline {
            let used: f64 = row.iter().map(|b| b.w + 2.0 * b.margin[1] + ROW_GAP).sum();
            if used + built.w + 2.0 * built.margin[1] > cw + 0.5 {
                flush(&mut row, &mut y, &mut placed);
            }
            row.push(built);
        } else {
            flush(&mut row, &mut y, &mut placed);
            let mut b = built;
            shift(&mut b.parts, left, y + b.margin[0]);
            y += b.h + 2.0 * b.margin[0];
            placed.extend(b.parts);
        }
    }
    flush(&mut row, &mut y, &mut placed);
    if let Some(f) = float {
        y = y.max(f.bottom);
    }
    // Centred vertically, or shrunk about the top centre when taller than the canvas.
    let scale = if y > ch { ch / y } else { 1.0 };
    let top = ((ch - y * scale) / 2.0).max(0.0);
    for p in &mut placed {
        let [x, py, w, h] = p.rect;
        p.rect = [cw / 2.0 + (x - cw / 2.0) * scale, top + py * scale, w * scale, h * scale];
        p.font *= scale;
        if let What::Frame { border: Some((bw, _)), radius, .. } = &mut p.what {
            *bw *= scale;
            *radius *= scale;
        }
    }
    Layout { placed, scale }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse::parse;

    /// Text 1.3 lines per 40 px of type, one line per 30 characters at 1600 px.
    struct Fake;
    impl Measure for Fake {
        fn text(&self, md: &str, width: f64, font: f64, _: Option<&str>) -> f64 {
            let per_line = (width / (font * 0.5)).max(1.0);
            (md.len() as f64 / per_line).ceil().max(1.0) * font * 1.3
        }
        fn title(&self, _: &str, _: f64, font: f64) -> f64 {
            font * 1.2
        }
        fn picture(&self, _: &str) -> Option<(f64, f64)> {
            Some((800.0, 600.0))
        }
        fn code(&self, item: &Item) -> Vec<usize> {
            match item {
                Item::Code { text, .. } => text.lines().map(str::len).collect(),
                _ => vec![40; 10],
            }
        }
    }

    fn sheet() -> Sheet {
        let mut s = Sheet::default();
        s.add(
            ".sN2 {width: calc(50% - 60px); display: inline-block;} .sN3 {width: calc(33% - 60px); display: inline-block;}\
             .bBlack {border: 3px solid black; border-radius: 10px; padding: 5px;}",
            std::path::Path::new("."),
        );
        s
    }

    fn theme() -> Theme {
        Theme { canvas: (1600.0, 1200.0), font_px: 40.0, picture_margin: [15.0, 20.0], ..Theme::default() }
    }

    fn rects(l: &Layout, pick: impl Fn(&What) -> bool) -> Vec<[f64; 4]> {
        l.placed.iter().filter(|p| pick(&p.what)).map(|p| p.rect).collect()
    }

    #[test]
    fn inline_boxes_sit_in_centred_rows_under_the_text_and_the_whole_is_centred_vertically() {
        let d = parse("== Overview\nSome text.\n\n[.sN2.bBlack]\nA\n\n[.sN2.bBlack]\nB\n\n[.sN2.bBlack]\nC\n\n[.sN2.bBlack]\nD\n");
        let l = layout(&d.slides[0], None, &theme(), &sheet(), &Fake);
        let frames = rects(&l, |w| matches!(w, What::Frame { .. }));
        assert_eq!(frames.len(), 4);
        let (a, b, c) = (frames[0], frames[1], frames[2]);
        assert!((a[1] - b[1]).abs() < 0.01 && b[0] > a[0] + a[2] - 0.01, "A and B share a row");
        assert!(c[1] > a[1] + a[3] - 0.01 && (c[0] - a[0]).abs() < 0.01, "C starts the next row under A");
        assert!((a[0] - (1600.0 - (b[0] + b[2]))).abs() < 1.0, "the row is centred");
        let text = rects(&l, |w| matches!(w, What::Item { item: Item::Text(t), .. } if t.contains("Some")))[0];
        assert!(text[1] + text[3] <= a[1], "the boxes come after the text");
        let title = rects(&l, |w| matches!(w, What::Title { .. }))[0];
        let bottom = frames[3][1] + frames[3][3];
        assert!((title[1] - (1200.0 - bottom)).abs() < 1.0, "content centred: {} above, {} below", title[1], 1200.0 - bottom);
        assert!((l.scale - 1.0).abs() < 1e-9);
    }

    #[test]
    fn a_floated_picture_narrows_the_text_beside_it_and_too_much_content_is_shrunk_to_the_slide() {
        let d = parse("== F\nimage::a.png[float=right,width=700]\nText beside the picture.\n");
        let l = layout(&d.slides[0], None, &theme(), &sheet(), &Fake);
        let pic = rects(&l, |w| matches!(w, What::Item { item: Item::Picture { .. }, .. }))[0];
        let text = rects(&l, |w| matches!(w, What::Item { item: Item::Text(_), .. }))[0];
        assert!((pic[2] - 700.0).abs() < 1.0 && text[0] + text[2] <= pic[0], "{pic:?} {text:?}");
        let long = format!("== L\n[source,python]\n----\n{}----\n\n{}\n", "x = 1\n".repeat(200), "More text. ".repeat(60));
        let d = parse(&long);
        let l = layout(&d.slides[0], None, &theme(), &sheet(), &Fake);
        assert!(l.scale < 1.0);
        for p in &l.placed {
            assert!(p.rect[1] >= -0.01 && p.rect[1] + p.rect[3] <= 1200.01, "{p:?} leaves the slide");
        }
        let code = rects(&l, |w| matches!(w, What::Item { item: Item::Code { .. }, .. }))[0];
        assert!(code[3] <= 1200.0 * CODE_MAX_VH + 0.01, "a long listing is cut to its window: {code:?}");
    }
}
