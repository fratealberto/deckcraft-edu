//! SVG pictures (`image/svg+xml`): parsed by craft-svg's bounded entry point and drawn with resvg
//! into a bitmap of the size the slide needs, like [`crate::metafile`], so they go through the
//! same cache, crop, tile and recolour path as any other picture.
//!
//! EDU-SEAM(S2): added by DeckCraft Edu (edu/docs/SEAMS.md).
//!
//! Parsing is bounded as craft's own icon parser is: no gzip, no DTD, nesting at most 32 levels,
//! which fits a 1 MB stack. `<image>` draws only pictures inside the SVG (`data:` addresses,
//! within craft-svg's byte and pixel budgets): a picture reads no other file. Text is drawn with
//! the faces the slides use (`FontDb::document_face`, so a missing family falls back as on a
//! slide); a character the face lacks takes the database's fallback face.
//!
//! Rust note: usvg asks for fonts through two boxed closures (`FontResolver`); they share the
//! faces already loaded through an `Arc<Mutex<…>>`, since both must be `Send + Sync`.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use craft_svg::tree::draw::{self, tiny_skia};
use craft_svg::tree::{self, Limits, usvg};
use deckcraft_fonts::{FaceRef, FontDb, FontFace};
use usvg::fontdb;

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
        embedded_bytes: 16 << 20,
        embedded_depth: 2,
        embedded_raster_pixels: 40_000_000,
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
    let images = tree::ImageResolver::new(limits());
    let mut resolver = images.resolver();
    // Linked files stay unread: only `data:` pictures are drawn.
    resolver.resolve_string = Box::new(|_, _| None);
    let options = usvg::Options { image_href_resolver: resolver, font_resolver: fonts(), ..usvg::Options::default() };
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

/// Faces put in one drawing's font database, by DeckCraft face id.
type Loaded = Arc<Mutex<HashMap<u32, fontdb::ID>>>;

/// usvg's font choice through DeckCraft's font database.
fn fonts() -> usvg::FontResolver<'static> {
    let loaded: Loaded = Arc::default();
    let again = Arc::clone(&loaded);
    usvg::FontResolver {
        select_font: Box::new(move |font, db| {
            let family = font
                .families()
                .iter()
                .map(|f| match f {
                    usvg::FontFamily::Named(name) => name.as_str(),
                    usvg::FontFamily::Serif => "Times New Roman",
                    usvg::FontFamily::Monospace => "Courier New",
                    _ => "Arial",
                })
                .next()
                .unwrap_or("Arial");
            let bold = font.weight() >= 600;
            let italic = !matches!(font.style(), usvg::FontStyle::Normal);
            let style = match (bold, italic) {
                (true, true) => "Bold Italic",
                (true, false) => "Bold",
                (false, true) => "Italic",
                (false, false) => "Regular",
            };
            load(&loaded, &FontDb::global().document_face(family, style), db)
        }),
        select_fallback: Box::new(move |c, used, db| {
            let face = FontDb::global().fallback_for(c, 0)?;
            let id = load(&again, &face, db)?;
            (!used.contains(&id)).then_some(id)
        }),
    }
}

/// The id of `face` in `db`, loading it the first time.
fn load(loaded: &Loaded, face: &Arc<FontFace>, db: &mut Arc<fontdb::Database>) -> Option<fontdb::ID> {
    let mut loaded = loaded.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(id) = loaded.get(&face.id()) {
        return Some(*id);
    }
    // Faces are never unloaded, so their bytes live as long as the program: no copy is needed.
    let data: &'static [u8] = FaceRef::of(face).get().data();
    let ids = Arc::make_mut(db).load_font_source(fontdb::Source::Binary(Arc::new(data)));
    let id = ids.get(face.index() as usize).or_else(|| ids.first()).copied()?;
    loaded.insert(face.id(), id);
    Some(id)
}
