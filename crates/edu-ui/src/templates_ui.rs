//! # templates_ui — the user's templates on the New page and on Home (B26, D-107)
//!
//! **Your Templates**: a tile per presentation file in the templates folders (`edu.templates`),
//! its first slide as the picture; a click makes a new presentation of it
//! (`edu.newFromTemplate`). On the New page an empty list says where to put templates; Home
//! shows the section only when there are some.
//!
//! ## Libraries used and why
//! `craft` tile grid, as the New page's own; `deckcraft-render` draws the first slide once per
//! file (kept while the file is unchanged).
//!
//! ## Upstream touch points
//! Seam S5 `Extension::new_page` and `home`; `SlideApp::run`.

use std::borrow::Cow;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{LazyLock, Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime};

use craft::behavior::keyed;
use craft::ui::contract::{ActivateOn, CollectionEvent, Props as _, SelectMode, Show as _, ShowCollection as _, ShowContainer as _, Sizing};
use craft::ui::display::{Shade, Text};
use craft::ui::list::ThumbAspect;
use craft::ui::sections::{HeaderStrength, Section};
use craft::ui::tile_grid::{CaptionPlace, CaptionType, GridZoom, Tile, TileGrid};
use deckcraft_ui_egui::{SlideApp, tl};
use egui::Ui;
use serde_json::{Value, json};

/// How long a folder listing is trusted.
const FRESH: Duration = Duration::from_secs(3);
/// Width of a first-slide picture, in pixels.
const THUMB_PX: f64 = 320.0;

#[derive(Default)]
struct Cache {
    listed: Option<(Instant, Value)>,
    /// Per file: its time and its first slide (`None` when it could not be read).
    thumbs: HashMap<PathBuf, (Option<SystemTime>, Option<egui::TextureHandle>)>,
}

static CACHE: LazyLock<Mutex<Cache>> = LazyLock::new(|| Mutex::new(Cache::default()));

fn listing(app: &mut SlideApp) -> Value {
    let mut c = CACHE.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((at, v)) = &c.listed
        && at.elapsed() < FRESH
    {
        return v.clone();
    }
    let v = app.session.execute("edu.templates", &json!({})).unwrap_or_default();
    c.listed = Some((Instant::now(), v.clone()));
    v
}

/// The first slide of `path`, drawn once per change of the file.
fn thumb(ctx: &egui::Context, path: &PathBuf) -> Option<egui::TextureHandle> {
    let time = std::fs::metadata(path).and_then(|m| m.modified()).ok();
    let mut c = CACHE.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((t, tex)) = c.thumbs.get(path)
        && *t == time
    {
        return tex.clone();
    }
    let tex = std::fs::read(path).ok().and_then(|bytes| {
        let name = path.file_name()?.to_string_lossy().into_owned();
        let doc = deckcraft_engine::cmd::file::open_presentation(&name, &bytes).ok()?;
        doc.slides.first()?;
        let scale = THUMB_PX / doc.slide_size.width.max(1.0);
        let img = deckcraft_render::render_slide(&doc, 0, &deckcraft_render::RenderOpts { scale, ..Default::default() });
        let size = [usize::try_from(img.width).ok()?, usize::try_from(img.height).ok()?];
        let color = egui::ColorImage::from_rgba_unmultiplied(size, &img.pixels);
        Some(ctx.load_texture(format!("edu.template.{}", path.display()), color, egui::TextureOptions::LINEAR))
    });
    c.thumbs.insert(path.clone(), (time, tex.clone()));
    tex
}

/// The templates as a tile grid; a click makes a new presentation of one.
fn tiles(app: &mut SlideApp, ui: &mut Ui, list: &[(String, PathBuf)]) {
    let source = keyed(list, |t: &(String, PathBuf)| t.1.clone()).with_text(|t| Cow::Borrowed(t.0.as_str()));
    let ctx = ui.ctx().clone();
    let out = TileGrid::<PathBuf>::new(tl!("Your Templates"))
        .select(SelectMode::Single)
        .activate(ActivateOn::Click)
        .caption(CaptionPlace::BelowWrapped)
        .caption_type(CaptionType::Body)
        .zoom(GridZoom::Fixed(1.25))
        .aspect(16.0 / 9.0)
        .sizing(Sizing::FillWidth)
        .natural_height(true)
        .show_items(ui, &source, &mut |key, _| {
            let Some((name, path)) = list.iter().find(|t| &t.1 == key) else { return Tile::new("") };
            let tex = thumb(&ctx, path);
            Tile::new(name.clone()).tooltip(path.display().to_string()).thumb(ThumbAspect::new(16, 9), move |cx, rect| match &tex {
                // On document paper, as the New page's blank one (a slide may leave it transparent).
                Some(t) => cx.data_shapes([
                    egui::Shape::rect_filled(rect, 0.0, egui::Color32::WHITE),
                    egui::Shape::image(t.id(), rect, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), egui::Color32::WHITE),
                    egui::Shape::rect_stroke(rect, 0.0, egui::Stroke::new(1.0, egui::Color32::from_gray(200)), egui::StrokeKind::Inside),
                ]),
                None => cx.data_shapes([egui::Shape::rect_filled(rect, 0.0, egui::Color32::WHITE)]),
            })
        });
    for event in out.response.events {
        if let CollectionEvent::Activate(path) = event
            && let Err(e) = app.run("edu.newFromTemplate", json!({"path": path.to_string_lossy()}))
        {
            app.set_status(e);
        }
    }
}

fn found(v: &Value) -> Vec<(String, PathBuf)> {
    v["templates"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|t| (t["name"].as_str().unwrap_or_default().to_string(), PathBuf::from(t["path"].as_str().unwrap_or_default())))
        .collect()
}

/// The New page's section: the templates, or where to put them.
pub(crate) fn new_page(app: &mut SlideApp, ui: &mut Ui) {
    let v = listing(app);
    let list = found(&v);
    Text::new(tl!("Your Templates")).role(craft::ui::style::TypeRole::Heading).show(ui);
    if list.is_empty() {
        let folder = v["folders"][0].as_str().unwrap_or_default().to_string();
        Text::new(format!("{} {folder}", tl!("Put presentation files (.deckcraft, .pptx, .potx) here to use them as templates:")))
            .shade(Shade::Muted)
            .show(ui);
        return;
    }
    tiles(app, ui, &list);
}

/// Home's section, when there are templates.
pub(crate) fn home(app: &mut SlideApp, ui: &mut Ui) {
    let list = found(&listing(app));
    if list.is_empty() {
        return;
    }
    let _ = Section::fixed(tl!("Your Templates")).strength(HeaderStrength::Heading).quiet_header().show(ui, |ui, _| tiles(app, ui, &list));
}
