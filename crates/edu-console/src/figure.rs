//! # figure — pictures a run makes, on the slide (F5g, UX19, D-068)
//!
//! ## What it does
//! A runner with `figures = true` gets a fresh folder per run ([`folder`]), holding the matplotlib
//! backend `edu_figures.py`; the plan passes it as `EDU_FIGURES` (and `MPLBACKEND`). When the run
//! ends, [`place`] takes the newest PNG of the folder and shows it on the slide: in the picture
//! already linked to the code block (tag `EDU_FIGURE_OF`, label `fig#n`), else in a new picture
//! beside the block. It is part of the step that stores the console's output (one undo step).
//!
//! ## Rust concepts
//! - `include_str!` puts the Python file into the binary at build time, so nothing is installed.

use std::path::{Path, PathBuf};

use deckcraft_engine::Session;
use deckcraft_engine::model::style::PictureFill;
use deckcraft_engine::model::{Shape, ShapeId, ShapeKind, Xfrm};
use edu_core::element;

/// The backend module written into each figures folder.
const MODULE: &str = include_str!("edu_figures.py");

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

/// The newest PNG in `dir` (by name: the backend numbers them), and its bytes.
fn newest(dir: &Path) -> Option<(String, Vec<u8>)> {
    let mut pngs: Vec<PathBuf> = std::fs::read_dir(dir)
        .ok()?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("png")))
        .collect();
    pngs.sort();
    let path = pngs.pop()?;
    let bytes = std::fs::read(&path).ok()?;
    Some((path.file_name()?.to_string_lossy().into_owned(), bytes))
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

/// Where a new figure goes: right of the block when there is room, else over the slide's right
/// half; the picture's proportions, at most the block's height (or half the slide's).
fn new_rect(block: Xfrm, slide_w: f64, slide_h: f64, (pw, ph): (f64, f64)) -> Xfrm {
    const GAP: f64 = 10.0;
    let room = slide_w - (block.x + block.w) - 2.0 * GAP;
    let (x, max_w) = if room >= slide_w * 0.25 { (block.x + block.w + GAP, room) } else { (slide_w / 2.0, slide_w / 2.0 - GAP) };
    let max_h = if block.h > 40.0 { block.h } else { slide_h / 2.0 };
    let scale = (max_w / pw).min(max_h / ph);
    Xfrm::new(x, block.y.clamp(0.0, (slide_h - ph * scale).max(0.0)), pw * scale, ph * scale)
}

/// Show the newest figure of `dir` for code block `block` on the current slide; the folder is
/// removed. `Ok(None)` when the run made no figure.
pub(crate) fn place(s: &mut Session, cmd: &str, block: u32, dir: &Path) -> Result<Option<u32>, deckcraft_engine::EngineError> {
    let found = newest(dir);
    let _ = std::fs::remove_dir_all(dir);
    let Some((name, png)) = found else { return Ok(None) };
    let bad = |m: &str| deckcraft_engine::EngineError::BadParams { cmd: cmd.to_string(), msg: m.to_string() };
    let size = png_size(&png).ok_or_else(|| bad("the run's figure is not a PNG picture"))?;
    let slide = s.doc()?.doc.slide_size;
    let id = s.edit(|doc, sel| {
        let media = doc.add_media(&name, "image/png", png).ok_or_else(|| bad("the presentation has no room for more pictures"))?;
        let shapes = deckcraft_engine::shapes_mut(doc, sel).ok_or_else(|| bad("no slide"))?;
        if let Some(fig) = shapes.iter_mut().find(|x| element::figure_of(x) == Some(block))
            && let ShapeKind::Picture { fill } = &mut fig.kind
        {
            fill.media = media;
            fill.svg = None;
            return Ok(fig.id.0);
        }
        let block_box = shapes.iter().find(|x| x.id.0 == block).and_then(|x| x.xfrm).unwrap_or_default();
        let rect = new_rect(block_box, slide.width, slide.height, size);
        let label = edu_core::label::next(doc, "edu.figure").unwrap_or_default();
        let id = ShapeId(doc.alloc_id().ok_or_else(|| bad("the presentation has no room for more objects"))?);
        let mut shape = Shape { id, name: label, xfrm: Some(rect), ..Default::default() };
        shape.kind = ShapeKind::Picture { fill: PictureFill { media, ..PictureFill::default() } };
        element::set_figure_of(&mut shape, block);
        deckcraft_engine::shapes_mut(doc, sel).ok_or_else(|| bad("no slide"))?.push(shape);
        Ok(id.0)
    })?;
    Ok(Some(id))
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
}
