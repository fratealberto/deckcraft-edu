//! # css — the lesson's style sheets, read for what a slide layout needs (F11c, D-085)
//!
//! Lessons style their boxes with classes (`[.sN2.bBlack]`) defined in `<style>` blocks, and
//! the reveal.js theme sets fonts and colours with custom properties. [`Sheet`] keeps the
//! declarations of every rule; [`BoxStyle::of`] turns a box's roles into the properties the
//! layout uses (width, height, border, background, colour, font size, alignment); [`Theme`] reads
//! the theme's variables and the reveal.js rules lessons override.
//!
//! ## Libraries used and why
//! - `svgtypes`: CSS colour values (`darkcyan`, `rgb(5,5,5)`, `#fdf6e3`), already in the build
//!   through the SVG renderer.
//!
//! ## Rust concepts used here
//! - `str::parse::<svgtypes::Color>()`: `FromStr` lets a type be parsed with `parse`.

use std::collections::BTreeMap;
use std::path::PathBuf;

pub type Rgb = [u8; 3];
type Decls = BTreeMap<String, String>;

/// A length as CSS writes it: a share of the container, pixels, a share of the canvas height
/// (`vh`) and font sizes (`em`), added (`calc(50% - 60px)`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Len {
    pub pct: f64,
    pub px: f64,
    pub vh: f64,
    pub em: f64,
}

impl Len {
    pub fn px(px: f64) -> Len {
        Len { px, ..Len::default() }
    }

    /// The length in pixels in a container `container` wide, on a canvas `canvas_h` high, with
    /// type `font` pixels high.
    pub fn of(&self, container: f64, canvas_h: f64, font: f64) -> f64 {
        container * self.pct / 100.0 + self.px + canvas_h * self.vh / 100.0 + font * self.em
    }

    /// The length as a `font-size` inside type `parent` pixels high: there a percentage is of
    /// the parent's type, not of the container's width.
    pub fn font(&self, canvas_h: f64, parent: f64) -> f64 {
        Len { pct: 0.0, em: self.em + self.pct / 100.0, ..*self }.of(0.0, canvas_h, parent)
    }

    /// `600`, `600px`, `20%`, `96vh`, `1.5em`, `22pt`, `calc(50% - 60px)`.
    pub fn parse(value: &str) -> Option<Len> {
        let v = value.trim().trim_end_matches("!important").trim();
        if let Some(inner) = v.strip_prefix("calc(").and_then(|r| r.strip_suffix(')')) {
            let mut total = Len::default();
            let mut sign = 1.0;
            for token in inner.split_whitespace() {
                match token {
                    "+" => sign = 1.0,
                    "-" => sign = -1.0,
                    t => {
                        let l = Len::parse(t)?;
                        total =
                            Len { pct: total.pct + sign * l.pct, px: total.px + sign * l.px, vh: total.vh + sign * l.vh, em: total.em + sign * l.em };
                    }
                }
            }
            return Some(total);
        }
        let number = |s: &str| s.trim().parse::<f64>().ok().filter(|n| n.is_finite());
        let len = if let Some(n) = v.strip_suffix("px") {
            Len::px(number(n)?)
        } else if let Some(n) = v.strip_suffix('%') {
            Len { pct: number(n)?, ..Len::default() }
        } else if let Some(n) = v.strip_suffix("vh") {
            Len { vh: number(n)?, ..Len::default() }
        } else if let Some(n) = v.strip_suffix("rem").or_else(|| v.strip_suffix("em")) {
            Len { em: number(n)?, ..Len::default() }
        } else if let Some(n) = v.strip_suffix("pt") {
            Len::px(number(n)? * 4.0 / 3.0)
        } else {
            Len::px(number(v)?)
        };
        Some(len)
    }

    /// A length in a style sheet, where a number needs its unit (`height: 1200` means nothing).
    pub fn css(value: &str) -> Option<Len> {
        let v = value.trim();
        if v.parse::<f64>().is_ok_and(|n| n != 0.0) {
            return None;
        }
        Len::parse(v)
    }
}

/// A CSS colour; `None` for `transparent`, an alpha of 0 or anything unreadable.
pub fn color(value: &str) -> Option<Rgb> {
    color_alpha(value).map(|(c, _)| c)
}

/// A CSS colour and its opacity (0–1).
pub fn color_alpha(value: &str) -> Option<(Rgb, f64)> {
    let c: svgtypes::Color = value.trim().trim_end_matches("!important").trim().parse().ok()?;
    (c.alpha > 0).then_some(([c.red, c.green, c.blue], f64::from(c.alpha) / 255.0))
}

/// `#RRGGBB`.
pub fn hex([r, g, b]: Rgb) -> String {
    format!("#{r:02X}{g:02X}{b:02X}")
}

/// Style rules as read.
#[derive(Clone, Debug, Default)]
pub struct Sheet {
    /// Declarations by class name, for rules whose selector is one class (`.sN2`, `a.button1`);
    /// later rules override earlier ones.
    pub classes: BTreeMap<String, Decls>,
    /// Custom properties (`--r-main-color`).
    pub vars: Decls,
    /// Every rule, by its selector as written (spaces collapsed), merged in order.
    pub rules: BTreeMap<String, Decls>,
    /// The folder each `url(…)` of a rule is relative to, by selector.
    pub base: BTreeMap<String, PathBuf>,
}

/// `text` without its `/* … */` comments.
fn uncomment(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find("/*") {
        out.push_str(&rest[..open]);
        rest = rest[open + 2..].find("*/").map_or("", |close| &rest[open + 2 + close + 2..]);
    }
    out.push_str(rest);
    out
}

impl Sheet {
    /// Add the rules of `css`, its `url(…)`s relative to `base`. At-rules (`@media`, `@import`,
    /// `@font-face`) are passed over.
    pub fn add(&mut self, css: &str, base: &std::path::Path) {
        let css = uncomment(css);
        let mut rest = css.as_str();
        while let Some(open) = rest.find('{') {
            let selector = rest[..open].trim();
            // `@import …;` statements before a rule belong to no rule.
            let selector = selector.rsplit(';').next().unwrap_or(selector).trim();
            let body_start = open + 1;
            if selector.starts_with('@') {
                // Skip the at-rule's whole block, nested braces included.
                let mut depth = 1;
                let mut end = body_start;
                for (k, c) in rest[body_start..].char_indices() {
                    match c {
                        '{' => depth += 1,
                        '}' => depth -= 1,
                        _ => {}
                    }
                    if depth == 0 {
                        end = body_start + k + 1;
                        break;
                    }
                }
                rest = &rest[end.max(body_start)..];
                continue;
            }
            let close = rest[body_start..].find('}').map_or(rest.len(), |k| body_start + k);
            let decls = parse_decls(&rest[body_start..close]);
            for sel in selector.split(',').map(|s| s.split_whitespace().collect::<Vec<_>>().join(" ")) {
                if sel == ":root" {
                    self.vars.extend(decls.iter().filter(|(k, _)| k.starts_with("--")).map(|(k, v)| (k.clone(), v.clone())));
                }
                if let Some(class) = single_class(&sel) {
                    self.classes.entry(class.to_string()).or_default().extend(decls.clone());
                }
                self.base.insert(sel.clone(), base.to_path_buf());
                self.rules.entry(sel).or_default().extend(decls.clone());
            }
            rest = &rest[(close + 1).min(rest.len())..];
        }
    }

    /// A property of the rule written `selector`, with `var(…)` resolved.
    pub fn get(&self, selector: &str, property: &str) -> Option<String> {
        self.rules.get(selector).and_then(|d| d.get(property)).map(|v| self.resolve(v))
    }

    /// `var(--x, fallback)` replaced by the variable's value (one level of fallback).
    pub fn resolve(&self, value: &str) -> String {
        let mut v = value.to_string();
        for _ in 0..4 {
            let Some(open) = v.find("var(") else { break };
            let Some(close) = v[open..].find(')').map(|k| open + k) else { break };
            let inner = &v[open + 4..close];
            let (name, fallback) = inner.split_once(',').map_or((inner.trim(), ""), |(n, f)| (n.trim(), f.trim()));
            let value = self.vars.get(name).cloned().unwrap_or_else(|| fallback.to_string());
            v = format!("{}{}{}", &v[..open], value, &v[close + 1..]);
        }
        v
    }
}

/// `a: b; c: d` as a map, names in lower case, `!important` dropped.
fn parse_decls(body: &str) -> Decls {
    body.split(';')
        .filter_map(|d| d.split_once(':'))
        .map(|(k, v)| (k.trim().to_ascii_lowercase(), v.trim().trim_end_matches("!important").trim().to_string()))
        .filter(|(k, v)| !k.is_empty() && !v.is_empty())
        .collect()
}

/// The class of a selector that is one class, maybe on an element (`.sN2`, `a.button1`).
fn single_class(sel: &str) -> Option<&str> {
    let (element, class) = sel.split_once('.')?;
    let simple = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    (element.chars().all(|c| c.is_ascii_alphabetic()) && simple(class)).then_some(class)
}

/// How a box is styled: what its roles' classes say, in the units of [`Len`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BoxStyle {
    pub width: Option<Len>,
    pub height: Option<Len>,
    pub max_height: Option<Len>,
    /// Laid out in a row with its neighbours (`display: inline-block`).
    pub inline: bool,
    /// Border width in pixels and colour.
    pub border: Option<(f64, Rgb)>,
    pub radius: f64,
    pub padding: f64,
    /// Vertical and horizontal outer margins in pixels.
    pub margin: [f64; 2],
    pub background: Option<Rgb>,
    /// The fill's opacity (0–1).
    pub opacity: f64,
    pub color: Option<Rgb>,
    pub font: Option<Len>,
    /// `transform: scale(…)`.
    pub scale: Option<f64>,
    /// `left`, `center`, `right` or `justify`.
    pub align: Option<String>,
    pub float_right: bool,
    /// Its content scrolls (`overflow: auto`) instead of growing it.
    pub scroll: bool,
}

/// The pixels of the first length in a shorthand (`5px`, `5px 0px`).
fn first_px(v: &str) -> Option<f64> {
    v.split_whitespace().next().and_then(Len::parse).map(|l| l.px)
}

impl BoxStyle {
    /// The style the classes of `roles` give, in the order the roles are written; Asciidoctor's
    /// own roles (`text-center`, `right`) count too.
    pub fn of(roles: &[String], sheet: &Sheet) -> BoxStyle {
        let mut s = BoxStyle { opacity: 1.0, ..BoxStyle::default() };
        for role in roles {
            match role.as_str() {
                "text-center" => s.align = Some("center".into()),
                "text-left" => s.align = Some("left".into()),
                "text-right" => s.align = Some("right".into()),
                "text-justify" => s.align = Some("justify".into()),
                "right" => s.float_right = true,
                _ => {}
            }
            let Some(decls) = sheet.classes.get(role) else { continue };
            for (k, v) in decls {
                let v = sheet.resolve(v);
                s.apply(k, &v);
            }
        }
        s
    }

    fn apply(&mut self, property: &str, v: &str) {
        match property {
            "width" => self.width = Len::css(v),
            "height" => self.height = Len::css(v),
            "max-height" => self.max_height = Len::css(v),
            "display" => self.inline = v.contains("inline"),
            "border" => self.border = border(v),
            "border-radius" => self.radius = first_px(v).unwrap_or(0.0),
            "padding" => self.padding = first_px(v).unwrap_or(0.0),
            "margin" => {
                let parts: Vec<f64> = v.split_whitespace().filter_map(Len::parse).map(|l| l.px).collect();
                self.margin = match parts[..] {
                    [a] => [a, a],
                    [a, b, ..] => [a, b],
                    [] => self.margin,
                };
            }
            "background-color" | "background" => {
                if let Some((c, a)) = color_alpha(v) {
                    (self.background, self.opacity) = (Some(c), a);
                }
            }
            "color" => self.color = color(v),
            "font-size" => self.font = Len::css(v),
            "text-align" => self.align = Some(v.trim().to_string()),
            "float" => self.float_right = v.trim() == "right",
            "overflow" | "overflow-y" => self.scroll = matches!(v.trim(), "auto" | "scroll"),
            "transform" => {
                if let Some(inner) = v.trim().strip_prefix("scale(").and_then(|r| r.split(')').next()) {
                    self.scale = inner.split(',').next().and_then(|n| n.trim().parse().ok());
                }
            }
            _ => {}
        }
    }

    /// Whether it draws anything of its own (a frame or a fill).
    pub fn drawn(&self) -> bool {
        self.border.is_some() || self.background.is_some()
    }
}

/// `3px solid rgb(5,5,5)`: the width and colour (none for `none` or a zero width).
fn border(v: &str) -> Option<(f64, Rgb)> {
    let mut tokens = Vec::new();
    let (mut cur, mut depth) = (String::new(), 0);
    for c in v.chars() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            _ => {}
        }
        if c.is_whitespace() && depth == 0 {
            tokens.push(std::mem::take(&mut cur));
        } else {
            cur.push(c);
        }
    }
    tokens.push(cur);
    let tokens: Vec<&str> = tokens.iter().map(String::as_str).filter(|t| !t.is_empty()).collect();
    if tokens.contains(&"none") || tokens.contains(&"hidden") {
        return None;
    }
    let width = tokens.iter().find_map(|t| Len::parse(t)).map_or(3.0, |l| l.px);
    let colour = tokens.iter().find_map(|t| color(t)).unwrap_or([0, 0, 0]);
    (width > 0.0).then_some((width, colour))
}

/// The look of the lesson's slides: canvas, fonts, colours, background.
#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    /// The slide's canvas in CSS pixels (`revealjs_width` × `revealjs_height`).
    pub canvas: (f64, f64),
    pub background: Rgb,
    pub text: Rgb,
    pub heading: Rgb,
    pub link: Rgb,
    /// Type size of the body, in pixels.
    pub font_px: f64,
    /// Font stacks as written (`Lato, sans-serif`).
    pub main_font: String,
    pub heading_font: String,
    pub heading_upper: bool,
    /// Heading sizes h1, h2, h3 in `em`.
    pub headings: [f64; 3],
    /// The gap between blocks, in pixels.
    pub block_margin: f64,
    /// Paragraph alignment (`.reveal section .paragraph { text-align }`).
    pub paragraph_align: Option<String>,
    /// Picture margins (vertical, horizontal) in pixels.
    pub picture_margin: [f64; 2],
    /// Highlighted code on a dark background.
    pub code_dark: bool,
    /// The slides' background picture.
    pub background_picture: Option<PathBuf>,
    /// The space reveal.js leaves around the canvas, as a share of it (`revealjs_margin`).
    pub margin: f64,
}

impl Default for Theme {
    /// reveal.js's own defaults (its `white` theme) on its default canvas.
    fn default() -> Self {
        Theme {
            canvas: (960.0, 700.0),
            background: [255, 255, 255],
            text: [0x22, 0x22, 0x22],
            heading: [0x22, 0x22, 0x22],
            link: [0x2a, 0x76, 0xdd],
            font_px: 42.0,
            main_font: "Source Sans Pro, Helvetica, sans-serif".into(),
            heading_font: "Source Sans Pro, Helvetica, sans-serif".into(),
            heading_upper: true,
            headings: [2.5, 1.6, 1.3],
            block_margin: 20.0,
            paragraph_align: None,
            picture_margin: [0.0, 0.0],
            code_dark: true,
            background_picture: None,
            margin: 0.04,
        }
    }
}

impl Theme {
    /// The theme `sheet` describes (the reveal.js theme's CSS and the lesson's own, in that order).
    pub fn of(sheet: &Sheet, canvas: (f64, f64), code_dark: bool) -> Theme {
        let mut t = Theme { canvas, code_dark, ..Theme::default() };
        let var = |name: &str| sheet.vars.get(name).map(|v| sheet.resolve(v));
        if let Some(c) = var("--r-background-color").as_deref().and_then(color) {
            t.background = c;
        }
        if let Some(c) = var("--r-main-color").as_deref().and_then(color) {
            t.text = c;
        }
        if let Some(c) = var("--r-heading-color").as_deref().and_then(color) {
            t.heading = c;
        }
        if let Some(c) = var("--r-link-color").as_deref().and_then(color) {
            t.link = c;
        }
        if let Some(px) = var("--r-main-font-size").as_deref().and_then(Len::parse) {
            t.font_px = px.of(0.0, canvas.1, 16.0);
        }
        if let Some(f) = var("--r-main-font") {
            t.main_font = f;
        }
        if let Some(f) = var("--r-heading-font") {
            t.heading_font = f;
        }
        if let Some(v) = var("--r-heading-text-transform") {
            t.heading_upper = v.trim() == "uppercase";
        }
        for (k, name) in ["--r-heading1-size", "--r-heading2-size", "--r-heading3-size"].iter().enumerate() {
            if let Some(l) = var(name).as_deref().and_then(Len::parse) {
                t.headings[k] = if l.em > 0.0 { l.em } else { l.px / t.font_px };
            }
        }
        if let Some(l) = var("--r-block-margin").as_deref().and_then(Len::parse) {
            t.block_margin = l.px;
        }
        t.paragraph_align = sheet.get(".reveal section .paragraph", "text-align");
        if let Some(m) = sheet.get(".reveal section img", "margin") {
            let parts: Vec<f64> = m.split_whitespace().filter_map(Len::parse).map(|l| l.px).collect();
            t.picture_margin = match parts[..] {
                [a] => [a, a],
                [a, b, ..] => [a, b],
                [] => t.picture_margin,
            };
        }
        t.background_picture = background_url(sheet);
        t
    }

    /// The first family of `stack` that `has` knows, else `None`.
    pub fn family(stack: &str, has: &dyn Fn(&str) -> bool) -> Option<String> {
        stack.split(',').map(|f| f.trim().trim_matches(['"', '\'']).to_string()).find(|f| has(f))
    }
}

/// The background picture lessons give their slides, resolved against the folder of the
/// rule that names it.
fn background_url(sheet: &Sheet) -> Option<PathBuf> {
    for (sel, decls) in sheet.rules.iter().filter(|(s, _)| s.contains("slide-background") || s.ends_with("section")) {
        let Some(v) = decls.get("background-image").or_else(|| decls.get("background")) else { continue };
        let Some(start) = v.find("url(") else { continue };
        let inner = v[start + 4..].split(')').next().unwrap_or_default().trim().trim_matches(['"', '\'']);
        if inner.is_empty() || inner.contains("://") || inner.starts_with("data:") {
            continue;
        }
        let base = sheet.base.get(sel).cloned().unwrap_or_default();
        // Relative to the published page, which sits beside the style files' folder or a level
        // below the course: tried from the rule's folder and up.
        let mut dir = Some(base.as_path());
        for _ in 0..4 {
            let Some(d) = dir else { break };
            let p = d.join(inner);
            if p.is_file() {
                return Some(p);
            }
            let stripped: PathBuf = std::path::Path::new(inner).components().filter(|c| !matches!(c, std::path::Component::ParentDir)).collect();
            let p = d.join(&stripped);
            if p.is_file() {
                return Some(p);
            }
            dir = d.parent();
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn box_classes_give_widths_borders_fills_and_colours_and_the_theme_its_variables() {
        let mut sheet = Sheet::default();
        sheet.add(
            ":root { --r-main-color: #657b83; --r-main-font-size: 40px; --r-heading2-size: 2.11em; }\n\
             @media screen { .x { color: red } }\n\
             /* boxes */ .sN2 {width: calc(50% - 60px); vertical-align: top; display: inline-block;}\n\
             .bBlack {border: 3px solid rgb(5,5,5) ; border-radius: 10px; padding: 5px; margin: 5px 0px;}\n\
             .bgCyan {background-color: cyan;} .tRed { color: red;} .h800 {height: 800px !important;}\n\
             .reveal section .paragraph { text-align: justify }",
            std::path::Path::new("."),
        );
        let roles: Vec<String> = ["sN2", "bBlack", "bgCyan", "tRed", "h800", "text-center"].map(String::from).to_vec();
        let s = BoxStyle::of(&roles, &sheet);
        assert!(s.inline && s.drawn());
        let w = s.width.unwrap().of(1600.0, 1200.0, 40.0);
        assert!(w < 800.0 && w > 700.0, "{w}");
        assert_eq!(s.border, Some((3.0, [5, 5, 5])));
        assert_eq!((s.background, s.color), (Some([0, 255, 255]), Some([255, 0, 0])));
        assert!(s.height.unwrap().of(0.0, 1200.0, 40.0) > 700.0 && s.align.as_deref() == Some("center"));
        assert!(!sheet.classes.contains_key("x"), "rules inside @media are passed over");
        let t = Theme::of(&sheet, (1600.0, 1200.0), true);
        assert_eq!(t.text, [0x65, 0x7b, 0x83]);
        assert!(t.headings[1] > 2.0 && t.font_px == 40.0 && t.paragraph_align.as_deref() == Some("justify"));
        // `font-size: 50%` is half the parent's type, however wide the box.
        let half = Len::css("50%").unwrap().font(700.0, 40.0);
        assert!(half > 0.0 && half < 40.0, "{half}");
    }
}
