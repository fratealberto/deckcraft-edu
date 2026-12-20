//! SVG pictures (`image/svg+xml`): parsed by craft-svg's bounded entry point and drawn with resvg
//! into a bitmap of the size the slide needs, like [`crate::metafile`], so they go through the
//! same cache, crop, tile and recolour path as any other picture.
//!
//! EDU-SEAM(S2): added by DeckCraft Edu (edu/docs/SEAMS.md).
//!
//! Parsing is bounded as craft's own icon parser is: no gzip, no DTD, no `<image>` (a picture
//! reads no other file), nesting at most 32 levels, which fits a 1 MB stack. Text inside the SVG
//! is not drawn (craft-svg's `draw` has no fonts): text meant to show must be paths.

use craft_svg::tree::draw::{self, tiny_skia};
use craft_svg::tree::{self, Limits, usvg};

/// Largest side drawn, as for metafiles.
const MAX_SIDE: u32 = 8192;
/// Bytes resvg may allocate while drawing one picture, its target included.
const DRAW_BUDGET: u64 = 512 << 20;

/// Is `bytes` an SVG document (plain text; SVGZ is not accepted)?
pub fn is_svg(bytes: &[u8]) -> bool {
    craft_svg::sniff::is_svg(bytes)
}

/// What one picture may use.
fn limits() -> Limits {
    Limits {
        bytes: 16 << 20,
        depth: 32,
        tree_depth: 32,
        xml_nodes: 1_000_000,
        allow_dtd: false,
        refuse_entity_markup: true,
        embedded_bytes: 0,
        embedded_depth: 0,
        embedded_raster_pixels: 0,
        ..Limits::default()
    }
}

/// Draw the SVG `bytes` into straight RGBA with its longer side `side` px (transparent where it
/// draws nothing). `None` when it doesn't parse, has no size or would need too much memory.
pub fn rasterize(bytes: &[u8], side: u32) -> Option<image::RgbaImage> {
    // usvg and resvg panic on some malformed drawings; such a picture is unreadable, not a crash
    // (craft's UI shell guards its SVG icons the same way).
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| draw_at(bytes, side))).ok().flatten()
}

fn draw_at(bytes: &[u8], side: u32) -> Option<image::RgbaImage> {
    let options = usvg::Options {
        image_href_resolver: usvg::ImageHrefResolver { resolve_data: Box::new(|_, _, _| None), resolve_string: Box::new(|_, _| None) },
        ..usvg::Options::default()
    };
    let tree = tree::parse(bytes, &limits(), &options).ok()?;
    let size = tree.size();
    let (pw, ph) = (size.width() as f64, size.height() as f64);
    if !(pw > 0.0 && ph > 0.0 && pw.is_finite() && ph.is_finite()) {
        return None;
    }
    let k = side.clamp(16, MAX_SIDE) as f64 / pw.max(ph);
    let w = (pw * k).round().clamp(1.0, MAX_SIDE as f64) as u32;
    let h = (ph * k).round().clamp(1.0, MAX_SIDE as f64) as u32;
    let ts = tiny_skia::Transform::from_scale((w as f64 / pw) as f32, (h as f64 / ph) as f32);
    let pixmap = draw::render(&tree, ts, w, h, 0, DRAW_BUDGET).ok()?;
    // tiny-skia keeps premultiplied colour; pictures are straight RGBA.
    let px = pixmap
        .pixels()
        .iter()
        .flat_map(|p| {
            let c = p.demultiply();
            [c.red(), c.green(), c.blue(), c.alpha()]
        })
        .collect();
    image::RgbaImage::from_raw(w, h, px)
}
