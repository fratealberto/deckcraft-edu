//! # build — a parsed lesson made into a deck with the usual commands (F11c, D-083, D-085)
//!
//! [`build`] sets the deck up as the lesson's reveal.js theme looks (slide proportions, colours,
//! fonts, background picture), then makes one slide per lesson slide: a section per `==`, the
//! title where reveal.js puts it, speaker notes, and each box where [`crate::flow`] lays it out —
//! its border and fill as a rounded rectangle under its items, the items as Edu elements.
//! Files the lesson names (pictures, source files, programs) are looked for beside the lesson,
//! in its pictures folder and in the folders above it (reveal.js lessons ran from their course
//! root); the deck refers to them by paths relative to its own folder.
//!
//! ## Libraries used and why
//! - `edu-markdown` measures text exactly as the Markdown element will draw it.
//! - `edu-code` cuts a function out of a source file to measure it (`pycode`).
//! - `image` reads a picture's pixel size from its header.
//!
//! ## Rust concepts used here
//! - `Path::components()` compares paths part by part, so a relative path is built without a
//!   string search.
//! - `impl Measure for Meter`: the layout asks through a trait, so its tests use a fake.

use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

use deckcraft_engine::Session;
use deckcraft_engine::model::ShapeId;
use serde_json::{Value, json};

use crate::css::{Theme, hex};
use crate::flow::{self, Measure, Placed, What};
use crate::parse::{Doc, Item, Slide};

/// How far up from the lesson's folder a file is looked for.
const UP: usize = 3;
/// The slide's width in points; its height follows the lesson's canvas.
pub const SLIDE_W: f64 = 960.0;
/// The Markdown element's inner padding, in its type size (see `edu_markdown::layout`).
const MD_PAD: f64 = 0.3;
/// The smallest type an element gets, in points: a slide too full to fit at a readable size
/// keeps this size and its code and Markdown scroll in the show (a long chapter section).
const MIN_PT: f64 = 8.0;
/// The largest type an element gets, in points.
const MAX_PT: f64 = 96.0;
/// The smallest and largest side an element gets, in points (what the elements accept).
const MIN_SIDE: f64 = 12.0;
const MAX_SIDE: f64 = 9_900.0;
/// Largest SVG read for its size, in bytes.
const MAX_SVG: u64 = 4 << 20;

/// What the import did, for the answer.
#[derive(Debug, Default)]
pub struct Report {
    pub slides: usize,
    pub elements: BTreeMap<&'static str, usize>,
    /// Files named by the lesson but not found.
    pub missing: Vec<String>,
    /// Steps that failed, with the slide's title.
    pub failed: Vec<String>,
    /// Slides whose content was shrunk to fit, with the scale.
    pub shrunk: Vec<String>,
    /// Each deck slide's title and the file names (lower case) of its pictures, by deck index.
    pub made: Vec<(String, Vec<String>)>,
    /// The label (`img#n`) of each picture put on a slide, by its file name in lower case.
    pub labels: BTreeMap<String, String>,
}

/// A picture's file name in lower case: what a slide and a chapter showing it share.
pub fn file_key(path: &str) -> String {
    path.rsplit(['/', '\\']).next().unwrap_or(path).to_lowercase()
}

/// The code of a listing item: its text, or the file (or one function of it) it names.
pub fn code_text(place: &Place, item: &Item) -> Option<String> {
    match item {
        Item::Code { text, .. } => Some(text.clone()),
        Item::CodeFile { path, symbol, .. } => {
            let (full, _) = place.find(path, false)?;
            let file = std::fs::read_to_string(full).ok()?;
            match symbol {
                Some(f) => edu_code::source::extract(&file, &edu_code::source::Select::Symbol { symbol: f.clone() }).ok(),
                None => Some(file),
            }
        }
        _ => None,
    }
}

/// `to` relative to the folder `from` (both absolute), with `..` where needed.
pub fn relative(from: &Path, to: &Path) -> PathBuf {
    let a: Vec<Component> = from.components().collect();
    let b: Vec<Component> = to.components().collect();
    let same = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let mut out = PathBuf::new();
    for _ in same..a.len() {
        out.push("..");
    }
    for c in &b[same..] {
        out.push(c.as_os_str());
    }
    out
}

/// Where the import reads and writes.
pub struct Place {
    /// The lesson's folder (absolute).
    pub lesson_dir: PathBuf,
    /// The new deck's folder (absolute).
    pub deck_dir: PathBuf,
    /// The lesson's pictures folder (`imagesdir`), if it says.
    pub images: Option<PathBuf>,
    /// The Python environments documentation blocks may be looked up with, best first (none: a
    /// note instead).
    pub docs: Vec<String>,
    /// The lesson's folders were copied into the deck's folder: files are looked for there first.
    pub own: bool,
    /// The environment the lesson's code and programs run in (a logical name, D-095).
    pub env: Option<String>,
    /// Folders a file not found otherwise is looked for in, by its name (an older copy of the
    /// course's programs).
    pub search: Vec<PathBuf>,
}

impl Place {
    /// The file a lesson names, found beside it, in its pictures folder or above it: its full
    /// path, and the path relative to the deck with `/` separators.
    pub fn find(&self, name: &str, picture: bool) -> Option<(PathBuf, String)> {
        let mut tries = Vec::new();
        if self.own {
            tries.push(self.deck_dir.join(name));
            if picture {
                let sub =
                    self.images.as_ref().and_then(|i| i.strip_prefix(&self.lesson_dir).ok()).map_or_else(|| PathBuf::from("imgs"), Path::to_path_buf);
                tries.push(self.deck_dir.join(sub).join(name));
            }
        }
        tries.push(self.lesson_dir.join(name));
        if picture {
            tries.push(self.images.clone().unwrap_or_else(|| self.lesson_dir.join("imgs")).join(name));
        }
        let mut dir = self.lesson_dir.as_path();
        for _ in 0..UP {
            let Some(up) = dir.parent() else { break };
            tries.push(up.join(name));
            dir = up;
        }
        if let Some(file) = Path::new(name).file_name() {
            tries.extend(self.search.iter().map(|d| d.join(file)));
        }
        let found = tries.into_iter().find(|p| p.is_file())?;
        let rel = relative(&self.deck_dir, &found).to_string_lossy().replace('\\', "/");
        Some((found, rel))
    }
}

/// The lesson's look, ready for the deck.
pub struct Look {
    pub theme: Theme,
    pub sheet: crate::css::Sheet,
    /// Font families found for the text and the titles.
    pub main: String,
    pub heading: String,
    /// Width over height the slides are made at (`None`: the canvas's own). reveal.js keeps the
    /// canvas's shape and lets the page's background fill a wider screen: a wider slide does
    /// the same, the content centred and the background across.
    pub aspect: Option<f64>,
}

impl Look {
    /// The slide's width in points: the canvas's, or wider for [`Look::aspect`].
    fn slide_w(&self) -> f64 {
        self.aspect.map_or(SLIDE_W, |a| (self.slide_h() * a).max(SLIDE_W))
    }

    /// Points per canvas pixel.
    /// reveal.js leaves `margin` (a share of the canvas) around it when it scales the canvas
    /// to the screen: the slide does the same.
    fn k(&self) -> f64 {
        SLIDE_W / (self.theme.canvas.0.max(1.0) * (1.0 + self.theme.margin))
    }

    /// The slide's height in points.
    fn slide_h(&self) -> f64 {
        SLIDE_W * self.theme.canvas.1 / self.theme.canvas.0.max(1.0)
    }

    /// A rectangle on the canvas as points on the slide.
    fn pt(&self, [x, y, w, h]: [f64; 4]) -> [f64; 4] {
        let k = self.k();
        let (cw, ch) = self.theme.canvas;
        let (dx, dy) = ((self.slide_w() - cw * k) / 2.0, (self.slide_h() - ch * k) / 2.0);
        [dx + x * k, dy + y * k, w * k, h * k]
    }
}

/// A picture's own size in pixels: from a raster's header, or an SVG's `width`/`height` (else
/// its `viewBox`).
pub fn picture_size(path: &Path) -> Option<(f64, f64)> {
    let svg = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("svg"));
    if !svg {
        let (w, h) = image::ImageReader::open(path).ok()?.with_guessed_format().ok()?.into_dimensions().ok()?;
        return Some((f64::from(w), f64::from(h)));
    }
    if std::fs::metadata(path).ok()?.len() > MAX_SVG {
        return None;
    }
    let text = std::fs::read_to_string(path).ok()?;
    let start = text.find("<svg")?;
    let tag = &text[start..start + text[start..].find('>')?];
    let attr = |name: &str| {
        let at = tag.find(&format!(" {name}="))? + name.len() + 2;
        let quote = tag[at..].chars().next()?;
        let rest = &tag[at + 1..];
        Some(rest[..rest.find(quote)?].to_string())
    };
    let length = |v: String| crate::css::Len::parse(&v).filter(|l| l.pct == 0.0 && l.px > 0.0).map(|l| l.px);
    if let (Some(w), Some(h)) = (attr("width").and_then(length), attr("height").and_then(length)) {
        return Some((w, h));
    }
    let n: Vec<f64> = attr("viewBox")?.split([' ', ',']).filter_map(|x| x.parse().ok()).collect();
    (n.len() == 4 && n[2] > 0.0 && n[3] > 0.0).then(|| (n[2], n[3]))
}

/// The picture at `path` laid over `color` (its transparent parts show the colour, as a page's
/// background image over its background colour), as PNG.
fn over(path: &Path, color: [u8; 3]) -> Option<Vec<u8>> {
    let mut img = image::ImageReader::open(path).ok()?.with_guessed_format().ok()?.decode().ok()?.to_rgba8();
    for px in img.pixels_mut() {
        let a = f64::from(px[3]) / 255.0;
        for c in 0..3 {
            px[c] = (f64::from(px[c]) * a + f64::from(color[c]) * (1.0 - a)).round() as u8;
        }
        px[3] = 255;
    }
    let mut png = Vec::new();
    img.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).ok()?;
    Some(png)
}

/// Fonts and files, measured as the deck will draw them.
struct Meter<'a> {
    place: &'a Place,
    look: &'a Look,
}

impl Meter<'_> {
    fn md_height(&self, md: &str, width: f64, font: f64, family: &str, align: Option<&str>) -> f64 {
        let k = self.look.k();
        let size = font * k;
        let look = edu_markdown::layout::Look {
            family: family.to_string(),
            heading_family: family.to_string(),
            mono: edu_code::kind::DEFAULT_FONT.into(),
            size_pt: size,
            text: [0; 3],
            muted: [0; 3],
            link: [0; 3],
            accent: [0; 3],
            code_bg: [0; 3],
            mark: [0; 3],
            rule: [0; 3],
            code_theme: edu_code::highlight::DEFAULT_THEME.into(),
            deck: None,
            math: None,
            align: match align {
                Some("center") => edu_markdown::parse::Align::Center,
                Some("right") => edu_markdown::parse::Align::Right,
                _ => edu_markdown::parse::Align::Left,
            },
            justify: align == Some("justify"),
        };
        let doc = edu_markdown::parse::parse(md);
        let pad = 2.0 * MD_PAD * size;
        let drawn = edu_markdown::layout::draw(&doc, &look, Some(width * k + pad), None);
        ((drawn.height_pt - pad) / k).max(font)
    }
}

impl Measure for Meter<'_> {
    fn text(&self, md: &str, width: f64, font: f64, align: Option<&str>) -> f64 {
        self.md_height(md, width, font, &self.look.main, align)
    }

    fn title(&self, text: &str, width: f64, font: f64) -> f64 {
        self.md_height(text, width, font, &self.look.heading, Some("center"))
    }

    fn picture(&self, path: &str) -> Option<(f64, f64)> {
        picture_size(&self.place.find(path, true)?.0)
    }

    fn code(&self, item: &Item) -> Vec<usize> {
        let text = code_text(self.place, item).unwrap_or_default();
        text.lines().map(|l| l.chars().map(|c| if c == '\t' { 4 } else { 1 }).sum::<usize>()).collect()
    }
}

fn id_of(v: &Value) -> Option<u64> {
    v.get("id").and_then(Value::as_u64)
}

/// The import under way: the session, where files are, the look, and what happened so far.
struct Builder<'a> {
    s: &'a mut Session,
    place: &'a Place,
    look: &'a Look,
    report: Report,
}

impl Builder<'_> {
    /// Run a command; a failure is reported (with `what`, the slide) and the import goes on.
    fn run(&mut self, id: &str, p: Value, what: &str) -> Option<Value> {
        match self.s.execute(id, &p) {
            Ok(v) => Some(v),
            Err(e) => {
                self.report.failed.push(format!("{what}: {e}"));
                None
            }
        }
    }

    /// The ids of the current slide's shapes, in order.
    fn shapes(&self) -> Vec<u64> {
        self.s.doc().ok().and_then(|d| d.current_slide().map(|x| x.shapes.iter().map(|sh| u64::from(sh.id.0)).collect())).unwrap_or_default()
    }

    /// Select shape `id` alone, for the `format.*` commands.
    fn select(&mut self, id: u64) {
        let _ = self.s.select(|_, sel| {
            sel.text = None;
            sel.shapes = u32::try_from(id).map(|i| vec![ShapeId(i)]).unwrap_or_default();
        });
    }

    /// The deck's size, colours, fonts and background, as the lesson's theme.
    fn setup(&mut self) {
        let t = &self.look.theme;
        let h = self.look.slide_h();
        let colors = json!({"colors": {
            "dk1": hex(t.text), "lt1": hex(t.background), "dk2": hex(t.heading), "lt2": hex(t.background), "hlink": hex(t.link),
        }});
        let fonts = json!({"major": self.look.heading, "minor": self.look.main});
        let background = json!({"color": hex(t.background), "all": true});
        let picture = t.background_picture.as_ref().and_then(|p| over(p, t.background));
        self.run("design.slideSize", json!({"w": self.look.slide_w(), "h": h, "scale": "none"}), "slide size");
        self.run("design.colors", colors, "theme colours");
        self.run("design.fonts", fonts, "theme fonts");
        self.run("design.background", background, "background");
        if let Some(bytes) = picture {
            let p = json!({"picture": deckcraft_engine::cmd::base64_encode(&bytes), "all": true});
            self.run("design.background", p, "background picture");
        }
    }

    /// One slide's content, its title in placeholder `title_id`.
    fn slide(&mut self, st: &Slide, title_id: Option<u64>, author: Option<&str>) {
        let what = st.title.as_str();
        let mut notes = st.notes.trim().to_string();
        if let Some(bg) = &st.background {
            // A picture behind the slide: this slide's background (a web one only once downloaded).
            let bytes = self.place.find(bg, true).filter(|_| !bg.contains("://")).and_then(|(full, _)| std::fs::read(full).ok());
            match bytes {
                Some(b) => {
                    let p = json!({"picture": deckcraft_engine::cmd::base64_encode(&b)});
                    self.run("design.background", p, what);
                }
                None if bg.contains("://") => notes.push_str(&format!("\n\nBackground picture on the web: {bg}")),
                None => self.report.missing.push(bg.clone()),
            }
        }
        if !notes.trim().is_empty() {
            self.run("slide.notes", json!({"text": notes.trim()}), what);
        }
        if let (true, Some(id)) = (st.hide_title, title_id) {
            // `%notitle`: the title still names the slide, unseen.
            self.run("shape.visible", json!({"visible": false, "ids": [id]}), what);
        }
        let meter = Meter { place: self.place, look: self.look };
        let layout = flow::layout(st, author, &self.look.theme, &self.look.sheet, &meter);
        if layout.scale < 0.999 {
            let name = if what.is_empty() { "title slide" } else { what };
            self.report.shrunk.push(format!("{name} ({:.0} %)", layout.scale * 100.0));
        }
        for p in &layout.placed {
            match &p.what {
                What::Title { .. } => {
                    if let Some(id) = title_id {
                        self.title(id, st, p);
                    }
                }
                What::Frame { fill, opacity, border, radius } => self.frame(p.rect, fill.map(|c| (c, *opacity)), *border, *radius, what),
                What::Item { item, color, align, wrap, fit } => {
                    if let Some(kind) = self.element(item, p, *color, align.as_deref(), (*wrap, *fit), what) {
                        *self.report.elements.entry(kind).or_default() += 1;
                    }
                }
            }
        }
    }

    /// The title placeholder where the layout put the title, in the theme's heading style.
    fn title(&mut self, id: u64, st: &Slide, p: &Placed) {
        let k = self.look.k();
        let [x, y, w, h] = self.look.pt(p.rect);
        let what = st.title.as_str();
        let plain: String = st.title.replace("**", "").replace('`', "");
        self.run("text.set", json!({"id": id, "text": plain}), what);
        self.run("shape.setBounds", json!({"id": id, "x": x, "y": y, "w": w, "h": h}), what);
        self.select(id);
        let t = &self.look.theme;
        let steps = [
            ("format.autofit", json!({"mode": "none"})),
            ("format.font", json!({"family": self.look.heading})),
            ("format.size", json!({"size": (p.font * k * 2.0).round() / 2.0})),
            ("format.color", json!({"color": hex(t.heading)})),
            ("format.caps", json!({"caps": if t.heading_upper { "all" } else { "none" }})),
            ("format.align", json!({"align": "center"})),
            ("format.anchor", json!({"anchor": "middle"})),
        ];
        for (cmd, params) in steps {
            self.run(cmd, params, what);
        }
    }

    /// A box's border and fill (`rect` in canvas pixels): a rounded rectangle.
    fn frame(&mut self, rect: [f64; 4], fill: Option<([u8; 3], f64)>, border: Option<(f64, [u8; 3])>, radius: f64, what: &str) {
        let k = self.look.k();
        let r = self.look.pt(rect);
        let preset = if radius > 0.0 { "roundRect" } else { "rect" };
        let Some(id) = self.run("shape.insert", json!({"preset": preset, "rect": r}), what).as_ref().and_then(id_of) else { return };
        let fill = match fill {
            Some((c, a)) if a < 0.999 => json!({"id": id, "color": hex(c), "transparency": 1.0 - a}),
            Some((c, _)) => json!({"id": id, "color": hex(c)}),
            None => json!({"id": id, "none": true}),
        };
        self.run("shape.fill", fill, what);
        let line = match border {
            Some((w, c)) => json!({"ids": [id], "color": hex(c), "width": (w * k).max(0.25)}),
            None => json!({"ids": [id], "none": true}),
        };
        self.run("shape.line", line, what);
        if radius > 0.0 {
            // The corner as a share of the shorter side, in the preset's 1/100 000 units.
            let value = (radius * k / r[2].min(r[3]).max(1.0) * 100_000.0).round().min(50_000.0);
            self.select(id);
            self.run("shape.adjust", json!({"index": 0, "value": value, "ids": [id]}), what);
        }
    }

    /// Markdown text in the element for `p`'s text rectangle (`r`, points), in the box's colour
    /// and alignment.
    fn markdown(&mut self, text: String, r: [f64; 4], size: f64, color: Option<[u8; 3]>, align: Option<&str>, what: &str) -> Option<Value> {
        // Markdown draws its text inside a padding: the element is that much larger than its text.
        let pad = MD_PAD * size;
        let rect = [r[0] - pad, r[1] - pad, r[2] + 2.0 * pad, r[3] + 2.0 * pad];
        let mut params = json!({"text": text, "rect": rect, "size": size, "font": self.look.main});
        if let Some(a) = align.filter(|a| *a != "left") {
            params["align"] = json!(a);
        }
        if let Some(c) = color {
            params["color"] = json!(hex(c));
        }
        self.run("edu.insertMarkdown", params, what)
    }

    /// One item as an Edu element (or picture); the kind counted in the report.
    fn element(
        &mut self,
        item: &Item,
        p: &Placed,
        color: Option<[u8; 3]>,
        align: Option<&str>,
        (wrap, fit): (bool, bool),
        what: &str,
    ) -> Option<&'static str> {
        let k = self.look.k();
        let size = if p.font.is_finite() { (p.font * k).clamp(MIN_PT, MAX_PT) } else { MIN_PT };
        let [x, y, w, h] = self.look.pt(p.rect);
        let side = |v: f64| if v.is_finite() { v.clamp(MIN_SIDE, MAX_SIDE) } else { MIN_SIDE };
        let at = |v: f64| if v.is_finite() { v } else { 0.0 };
        let r = [at(x), at(y), side(w), side(h)];
        let theme = if self.look.theme.code_dark { "dark" } else { "light" };
        let place = self.place;
        match item {
            Item::Text(t) => self.markdown(t.clone(), r, size, color, align, what).map(|_| "markdown"),
            Item::Code { language, text } => {
                let mut p = json!({"text": text, "language": language, "rect": r, "size": size, "theme": theme, "fit": fit, "wrap": wrap});
                if let Some(env) = &place.env {
                    p["env"] = json!(env);
                }
                self.run("edu.insertCode", p, what).map(|_| "code")
            }
            Item::CodeFile { path, language, symbol } => match place.find(path, false) {
                Some((_, rel)) => {
                    let mut p = json!({"path": rel, "rect": r, "size": size, "theme": theme, "fit": fit, "wrap": wrap});
                    if let Some(l) = language {
                        p["language"] = json!(l);
                    }
                    if let Some(f) = symbol {
                        p["select"] = json!({"symbol": f});
                    }
                    if let Some(env) = &place.env {
                        p["env"] = json!(env);
                    }
                    self.run("edu.insertCode", p, what).map(|_| "code")
                }
                None => {
                    self.report.missing.push(path.clone());
                    self.markdown(format!("*Source file not found:* `{path}`"), r, size, color, None, what).map(|_| "markdown")
                }
            },
            Item::Picture { path, .. } if path.starts_with("http://") || path.starts_with("https://") => {
                // Not downloaded (turned off, or it failed): the address stays, as a link.
                let name = path.rsplit('/').find(|p| !p.is_empty()).unwrap_or(path);
                self.markdown(format!("*Picture on the web:* [{name}]({path})"), r, size, color, None, what).map(|_| "markdown")
            }
            // A picture is copied into the deck: read from its full path.
            Item::Picture { path, .. } => match place.find(path, true) {
                Some((full, _)) => {
                    let id = self.run("insert.picture", json!({"path": full.to_string_lossy(), "rect": r}), what).as_ref().and_then(id_of)?;
                    // Labelled, so notes can place and cite it (`![…](@img#2)`, F14c).
                    let key = file_key(path);
                    let label = format!("img#{}", self.report.labels.len() + 1);
                    if !self.report.labels.contains_key(&key) && self.run("shape.rename", json!({"id": id, "name": label}), what).is_some() {
                        self.report.labels.insert(key.clone(), label);
                    }
                    if let Some((_, pictures)) = self.report.made.last_mut() {
                        pictures.push(key);
                    }
                    Some("picture")
                }
                None => {
                    self.report.missing.push(path.clone());
                    self.markdown(format!("*Picture not found:* `{path}`"), r, size, color, None, what).map(|_| "markdown")
                }
            },
            Item::Launch { path, caption, args } => match place.find(path, false) {
                Some((_, rel)) => {
                    let mut p = json!({"file": rel, "label": caption, "args": args, "rect": r});
                    if let Some(env) = &place.env {
                        p["env"] = json!(env);
                    }
                    self.run("edu.insertLaunch", p, what).map(|_| "launch")
                }
                None => {
                    self.report.missing.push(path.clone());
                    self.markdown(format!("*Program not found:* `{path}` ({caption})"), r, size, color, None, what).map(|_| "markdown")
                }
            },
            Item::Arrow { rotate, color, .. } => {
                // The macro's polygon: a shaft 30 % of the side high, a head 35 % of it long.
                let id = self
                    .run("shape.insert", json!({"preset": "rightArrow", "rect": r, "adj": [30_000.0, 35_000.0]}), what)
                    .as_ref()
                    .and_then(id_of)?;
                let fill = color.as_deref().and_then(crate::css::color).unwrap_or([0, 0, 0]);
                self.run("shape.fill", json!({"id": id, "color": hex(fill)}), what);
                self.run("shape.line", json!({"ids": [id], "none": true}), what);
                if rotate.rem_euclid(360.0) != 0.0 {
                    self.run("shape.rotate", json!({"ids": [id], "deg": rotate.rem_euclid(360.0)}), what);
                }
                Some("arrow")
            }
            Item::Diagram { language, source } => {
                // Drawing needs a renderer, which runs only on request (C5): the source is kept as code.
                self.markdown(format!("```{language}\n{source}\n```"), r, size, color, None, what).map(|_| "diagram_source")
            }
            Item::Docs { source, symbol } => {
                // `pyhelp::[cv2 cvtColor]` names the module and the symbol apart.
                let symbol = symbol.split_whitespace().collect::<Vec<_>>().join(".");
                let pad = MD_PAD * size;
                let rect = [r[0] - pad, r[1] - pad, r[2] + 2.0 * pad, r[3] + 2.0 * pad];
                let module = symbol.split('.').next().unwrap_or_default().to_string();
                let mut why = "no Python environment was given or found in tools.toml".to_string();
                for env in docs_order(&place.docs, &module) {
                    let p = json!({"source": "python", "env": env, "symbol": symbol, "rect": rect, "size": size, "font": self.look.main});
                    match self.s.execute("edu.importDocs", &p) {
                        Ok(_) => {
                            docs_memo(&module, &env, true);
                            return Some("docs");
                        }
                        Err(e) => {
                            why = format!("the lookup in `{env}` failed: {e}");
                            // The module was found there before: the symbol is what is wrong.
                            if docs_memo(&module, &env, false) {
                                break;
                            }
                        }
                    }
                }
                if !place.docs.is_empty() {
                    self.report.failed.push(format!("{what}: documentation of {symbol}: {why}"));
                }
                let text = format!(
                    "**Documentation of `{symbol}`** ({source}) was not imported: {why}. Insert it with Edu ▸ Documentation, or import the lesson again."
                );
                self.markdown(text, r, size, color, None, what).map(|_| "docs_note")
            }
        }
    }
}

/// What documentation lookups learnt in this run of the app: for each module, the environment
/// that has it and those whose lookup failed.
type Memo = std::collections::HashMap<String, (Option<String>, Vec<String>)>;

fn memo() -> &'static std::sync::Mutex<Memo> {
    static MEMO: std::sync::OnceLock<std::sync::Mutex<Memo>> = std::sync::OnceLock::new();
    MEMO.get_or_init(Default::default)
}

/// The environments to try for `module`: the one that had it before, alone; else `envs` without
/// those that failed for it.
fn docs_order(envs: &[String], module: &str) -> Vec<String> {
    let Ok(m) = memo().lock() else { return envs.to_vec() };
    match m.get(module) {
        Some((Some(good), _)) if envs.contains(good) => vec![good.clone()],
        Some((_, bad)) => envs.iter().filter(|e| !bad.contains(e)).cloned().collect(),
        None => envs.to_vec(),
    }
}

/// Record a lookup of `module` in `env`; true when `env` had served `module` before.
fn docs_memo(module: &str, env: &str, ok: bool) -> bool {
    let Ok(mut m) = memo().lock() else { return false };
    let entry = m.entry(module.to_string()).or_default();
    let known = entry.0.as_deref() == Some(env);
    if ok {
        entry.0 = Some(env.to_string());
    } else if !known && !entry.1.iter().any(|e| e == env) {
        entry.1.push(env.to_string());
    }
    known
}

/// Build the deck of `doc` in the active document (a new, empty one). Every step is a
/// command; a step that fails is reported and the import goes on.
pub fn build(s: &mut Session, doc: &Doc, place: &Place, look: &Look) -> Report {
    let mut b = Builder { s, place, look, report: Report::default() };
    b.setup();
    // The title slide: the new document's first slide, its title placeholder kept, the
    // subtitle placeholder removed (the lesson's preamble says what it shows).
    let first = doc.slides.first().filter(|f| f.level == 1);
    let title = Slide {
        level: 1,
        title: doc.title.clone(),
        boxes: first.map(|f| f.boxes.clone()).unwrap_or_default(),
        notes: first.map(|f| f.notes.clone()).unwrap_or_default(),
        background: first.and_then(|f| f.background.clone()),
        line: 1,
        ..Slide::default()
    };
    let placeholders = b.shapes();
    for extra in placeholders.iter().skip(1) {
        b.select(*extra);
        b.run("edit.delete", json!({}), "title slide");
    }
    b.report.made.push((title.title.clone(), Vec::new()));
    b.slide(&title, placeholders.first().copied(), Some(&doc.author));
    b.report.slides = 1;
    for st in doc.slides.iter().filter(|x| x.level > 1) {
        if st.level == 2 {
            let at = b.report.slides;
            b.run("section.add", json!({"name": st.title, "at": at}), &st.title);
        }
        if b.run("slide.new", json!({"layout": "titleOnly", "title": st.title}), &st.title).is_none() {
            continue;
        }
        b.report.slides += 1;
        b.report.made.push((st.title.clone(), Vec::new()));
        let title_id = b.shapes().first().copied();
        b.slide(st, title_id, None);
    }
    let _ = b.s.execute("slide.go", &json!({"index": 0}));
    b.report
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_relative_path_climbs_only_as_far_as_the_folders_differ() {
        let p = relative(Path::new("/c/lib/Ch2"), Path::new("/c/lessons/Ch2/imgs/a.png"));
        assert_eq!(p, Path::new("../../lessons/Ch2/imgs/a.png"));
        assert_eq!(relative(Path::new("/c/Ch2"), Path::new("/c/Ch2/a.png")), Path::new("a.png"));
    }
}
