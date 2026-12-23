//! # figure — pictures a run makes, on the slide (F5g, UX19, UX32, D-068, D-084)
//!
//! ## What it does
//! A runner with `figures = true` gets a fresh folder per run ([`folder`]), holding the matplotlib
//! backend `edu_figures.py`; the plan passes it as `EDU_FIGURES` (and `MPLBACKEND`). When the run
//! ends, [`place`] shows every PNG of the folder, in order, on the slide: the first in the picture
//! already linked to the code block (tag `EDU_FIGURE_OF`, label `fig#n`), the next ones in its
//! numbered companions (tag `EDU_FIGURE_N`, label `fig#n.2`…), new pictures where there are none
//! (beside the block, then each after the previous one). It is part of the step that stores the
//! console's output (one undo step). [`insert`] adds an empty figure before any run, so the author
//! places and sizes it.
//!
//! ## Rust concepts
//! - `include_str!` puts the Python file into the binary at build time, so nothing is installed.
//! - `(1..).zip(found)` numbers the figures from 1 without a counter variable.

use std::path::{Path, PathBuf};

use deckcraft_engine::model::style::PictureFill;
use deckcraft_engine::model::{Presentation, Shape, ShapeId, ShapeKind, Size, Xfrm};
use deckcraft_engine::{EngineError, Session};
use edu_core::element;

/// The backend module written into each figures folder.
const MODULE: &str = include_str!("edu_figures.py");

/// Space between a block and its figures.
const GAP: f64 = 10.0;

/// The size of an empty figure's picture, in points.
const EMPTY: (f64, f64) = (400.0, 300.0);

/// A new, empty figures folder with the backend module in it.
pub(crate) fn folder() -> Result<PathBuf, String> {
    static COUNT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("deckcraft-edu-figures-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let module = dir.join(format!("{}.py", edu_tools::plan::FIGURES_MODULE));
    std::fs::write(&module, MODULE).map_err(|e| format!("{}: {e}", module.display()))?;
    Ok(dir)
}

/// Every PNG in `dir` with its bytes, in the order the run wrote them (the backend numbers them).
fn pngs(dir: &Path) -> Vec<(String, Vec<u8>)> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut paths: Vec<PathBuf> =
        entries.filter_map(Result::ok).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("png"))).collect();
    paths.sort();
    paths.into_iter().filter_map(|p| Some((p.file_name()?.to_string_lossy().into_owned(), std::fs::read(&p).ok()?))).collect()
}

/// Width and height of a PNG, from its header.
fn png_size(png: &[u8]) -> Option<(f64, f64)> {
    if png.get(..8)? != b"\x89PNG\r\n\x1a\n" {
        return None;
    }
    let w = u32::from_be_bytes(png.get(16..20)?.try_into().ok()?);
    let h = u32::from_be_bytes(png.get(20..24)?.try_into().ok()?);
    (w > 0 && h > 0).then_some((f64::from(w), f64::from(h)))
}

/// Where a block's first figure goes: right of the block when there is room, else over the slide's
/// right half; the picture's proportions, at most the block's height (or half the slide's).
fn new_rect(block: Xfrm, slide_w: f64, slide_h: f64, (pw, ph): (f64, f64)) -> Xfrm {
    let room = slide_w - (block.x + block.w) - 2.0 * GAP;
    let (x, max_w) = if room >= slide_w * 0.25 { (block.x + block.w + GAP, room) } else { (slide_w / 2.0, slide_w / 2.0 - GAP) };
    let max_h = if block.h > 40.0 { block.h } else { slide_h / 2.0 };
    let scale = (max_w / pw).min(max_h / ph);
    Xfrm::new(x, block.y.clamp(0.0, (slide_h - ph * scale).max(0.0)), pw * scale, ph * scale)
}

/// Where a block's next figure goes, after the previous one `prev`: at its height (the picture's
/// proportions), to its right when that fits, else below it, else a little down and right of it;
/// always on the slide.
fn next_rect(prev: Xfrm, slide_w: f64, slide_h: f64, (pw, ph): (f64, f64)) -> Xfrm {
    let w = (pw * prev.h.min(slide_h) / ph).min(slide_w);
    let h = ph * w / pw;
    let (x, y) = if prev.x + prev.w + GAP + w <= slide_w {
        (prev.x + prev.w + GAP, prev.y)
    } else if prev.y + prev.h + GAP + h <= slide_h {
        (prev.x, prev.y + prev.h + GAP)
    } else {
        (prev.x + 24.0, prev.y + 24.0)
    };
    Xfrm::new(x.clamp(0.0, (slide_w - w).max(0.0)), y.clamp(0.0, (slide_h - h).max(0.0)), w, h)
}

/// Figure `n` of code block `block` among `shapes`.
fn figure(shapes: &[Shape], block: u32, n: u32) -> Option<&Shape> {
    shapes.iter().find(|x| element::figure_of(x) == Some(block) && element::figure_n(x) == n)
}

/// The rectangle and label of a new figure `n` of code block `block` among `shapes`: beside the
/// block for the first, after figure `n - 1` for the others, labelled after the first (`fig#2.3`)
/// or `fresh`.
fn new_figure(slide: Size, fresh: String, shapes: &[Shape], block: u32, n: u32, size: (f64, f64)) -> (Xfrm, String) {
    let prev = if n > 1 { figure(shapes, block, n - 1).and_then(|x| x.xfrm) } else { None };
    let rect = match prev {
        Some(p) => next_rect(p, slide.width, slide.height, size),
        None => new_rect(shapes.iter().find(|x| x.id.0 == block).and_then(|x| x.xfrm).unwrap_or_default(), slide.width, slide.height, size),
    };
    let label = match figure(shapes, block, 1).map(|x| x.name.as_str()).filter(|name| !name.is_empty()) {
        Some(first) if n > 1 => format!("{first}.{n}"),
        _ => fresh,
    };
    (rect, label)
}

/// Add picture `fill` as figure `n` of code block `block` on the current slide.
fn add(
    doc: &mut Presentation,
    sel: &deckcraft_engine::Selection,
    block: u32,
    n: u32,
    size: (f64, f64),
    fill: PictureFill,
) -> Result<(u32, String), String> {
    let (slide, fresh) = (doc.slide_size, edu_core::label::next(doc, "edu.figure").unwrap_or_default());
    let shapes = deckcraft_engine::shapes_mut(doc, sel).ok_or("no slide")?;
    let (rect, label) = new_figure(slide, fresh, shapes, block, n, size);
    let id = ShapeId(doc.alloc_id().ok_or("the presentation has no room for more objects")?);
    let mut shape = Shape { id, name: label.clone(), xfrm: Some(rect), ..Default::default() };
    shape.kind = ShapeKind::Picture { fill };
    element::set_figure_of(&mut shape, block);
    element::set_figure_n(&mut shape, n);
    deckcraft_engine::shapes_mut(doc, sel).ok_or("no slide")?.push(shape);
    Ok((id.0, label))
}

/// Show the figures of `dir`, in order, in the pictures of code block `block` on the current
/// slide; the folder is removed. Returns the pictures' ids (none when the run made no figure).
pub(crate) fn place(s: &mut Session, cmd: &str, block: u32, dir: &Path) -> Result<Vec<u32>, EngineError> {
    let found = pngs(dir);
    let _ = std::fs::remove_dir_all(dir);
    if found.is_empty() {
        return Ok(Vec::new());
    }
    let bad = |m: &str| EngineError::BadParams { cmd: cmd.to_string(), msg: m.to_string() };
    s.edit(|doc, sel| {
        let mut ids = Vec::new();
        for (n, (name, png)) in (1..).zip(found) {
            let size = png_size(&png).ok_or_else(|| bad("the run's figure is not a PNG picture"))?;
            let media = doc.add_media(&name, "image/png", png).ok_or_else(|| bad("the presentation has no room for more pictures"))?;
            let shapes = deckcraft_engine::shapes_mut(doc, sel).ok_or_else(|| bad("no slide"))?;
            if let Some(fig) = shapes.iter_mut().find(|x| element::figure_of(x) == Some(block) && element::figure_n(x) == n)
                && let ShapeKind::Picture { fill } = &mut fig.kind
            {
                fill.media = media;
                fill.svg = None;
                ids.push(fig.id.0);
                continue;
            }
            let (id, _) = add(doc, sel, block, n, size, PictureFill { media, ..PictureFill::default() }).map_err(|m| bad(&m))?;
            ids.push(id);
        }
        Ok(ids)
    })
}

/// The picture an empty figure of block `label` shows until a run fills it.
fn placeholder(label: &str) -> Vec<u8> {
    let label = label.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="400" height="300" viewBox="0 0 400 300"><rect x="2" y="2" width="396" height="296" rx="8" fill="#f2f2f2" stroke="#8a8a8a" stroke-width="3" stroke-dasharray="12 8"/><text x="200" y="140" font-family="sans-serif" font-size="24" text-anchor="middle" fill="#555555">Figure of {label}</text><text x="200" y="176" font-family="sans-serif" font-size="18" text-anchor="middle" fill="#555555">drawn by the next run</text></svg>"##
    )
    .into_bytes()
}

/// Add an empty figure for code block `block` of the current slide, after the figures it has.
/// Returns its id and label.
pub(crate) fn insert(s: &mut Session, cmd: &str, block: u32) -> Result<(u32, String), EngineError> {
    let bad = |m: &str| EngineError::BadParams { cmd: cmd.to_string(), msg: m.to_string() };
    s.edit(|doc, sel| {
        let shapes = deckcraft_engine::shapes_mut(doc, sel).ok_or_else(|| bad("no slide"))?;
        let code = shapes.iter().find(|x| x.id.0 == block).ok_or_else(|| bad("no such shape on this slide"))?;
        if element::read(code).ok().flatten().is_none_or(|e| e.kind != edu_code::kind::KIND) {
            return Err(bad("the shape is not a code block"));
        }
        let svg = placeholder(&code.name);
        let n = shapes.iter().filter(|x| element::figure_of(x) == Some(block)).map(element::figure_n).max().unwrap_or(0) + 1;
        let png = edu_core::fallback::png(&svg, EMPTY.0).map_err(|e| bad(&e.to_string()))?;
        let full = || bad("the presentation has no room for more pictures");
        let png = doc.add_media("figure.png", "image/png", png).ok_or_else(full)?;
        let svg = doc.add_media("figure.svg", "image/svg+xml", svg).ok_or_else(full)?;
        add(doc, sel, block, n, EMPTY, PictureFill { media: png, svg: Some(svg), ..PictureFill::default() }).map_err(|m| bad(&m))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_figure_keeps_its_proportions_and_stays_on_the_slide() {
        let block = Xfrm::new(40.0, 100.0, 400.0, 200.0);
        let r = new_rect(block, 960.0, 540.0, (800.0, 600.0));
        assert!(r.x >= block.x + block.w && r.x + r.w <= 960.0 && r.y + r.h <= 540.0);
        assert!((r.w / r.h - 800.0 / 600.0).abs() < 1e-9);
        // A block across the slide: the figure goes over the right half.
        let wide = new_rect(Xfrm::new(20.0, 20.0, 900.0, 300.0), 960.0, 540.0, (100.0, 100.0));
        assert!(wide.x >= 480.0 && wide.x + wide.w <= 960.0);
    }

    #[test]
    fn a_later_figure_goes_beside_the_previous_one_then_below_and_never_off_the_slide() {
        let prev = Xfrm::new(500.0, 100.0, 200.0, 150.0);
        let beside = next_rect(prev, 960.0, 540.0, (800.0, 600.0));
        assert!(beside.x >= prev.x + prev.w && beside.y == prev.y && (beside.h - prev.h).abs() < 1e-9);
        let last = Xfrm::new(700.0, 100.0, 200.0, 150.0);
        let below = next_rect(last, 960.0, 540.0, (800.0, 600.0));
        assert!(below.y >= last.y + last.h && below.x + below.w <= 960.0);
        let corner = next_rect(Xfrm::new(700.0, 350.0, 200.0, 150.0), 960.0, 540.0, (800.0, 600.0));
        assert!(corner.x + corner.w <= 960.0 && corner.y + corner.h <= 540.0);
    }
}
