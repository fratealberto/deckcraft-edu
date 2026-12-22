//! # command — `edu.insertCode` and `edu.updateCode`
//!
//! ## What it does
//! `edu.insertCode` builds an `edu.code` element from the parameters and adds it to the current
//! slide: the PNG and SVG pictures become media, the shape is a picture carrying the envelope in
//! its tags, and it ends up selected. `edu.updateCode` changes an element's fields and redraws its
//! pictures at the shape's size (or a new `rect`): the block is a window on the code, so a size
//! change shows more or fewer lines and columns and never stretches the text (D-033).
//! `Session::execute` makes each command one undo step and puts the presentation back if any part
//! fails.
//!
//! ## Libraries used and why
//! `deckcraft-engine` (`CommandSpec`, `Session::edit`), `deckcraft-model` (shapes), `edu-core`.
//!
//! ## Rust concepts used here
//! - A `CommandSpec` stores plain `fn` pointers (`run`, `enabled`), so the command bodies are free
//!   functions rather than closures capturing state.
//! - `let Some(x) = … else { return … };` (let-else) unpacks a value or leaves the function early.
//!
//! ## Upstream touch points
//! - Registered through `deckcraft_engine::register_specs` (seam S4).
//! - Follows `insert.picture` (`crates/engine/src/cmd/insert/picture.rs`) for media and shape.

use deckcraft_engine::cmd::{CommandSpec, has_slide};
use deckcraft_engine::model::style::PictureFill;
use deckcraft_engine::model::{Presentation, Shape, ShapeId, ShapeKind, Xfrm};
use deckcraft_engine::{EngineError, Session};
use edu_core::element::{self, Envelope};
use edu_core::fallback::Fallback;
use edu_core::settings::Context;
use serde_json::{Value, json};

use crate::file;
use crate::kind::{self, CodeData, Source, View};
use crate::source::Select;

const INSERT: &str = "edu.insertCode";
const UPDATE: &str = "edu.updateCode";
const REINDENT: &str = "edu.reindentCode";
/// Spaces per level when `edu.reindentCode` gets no `width`.
const DEFAULT_WIDTH: usize = 4;
/// Longest alt-text excerpt of the code, in characters.
const ALT_TEXT: usize = 200;
/// Without a `rect`, a new block is cut to this share of the slide.
const MAX_SHARE: f64 = 0.9;

pub(crate) fn specs() -> Vec<CommandSpec> {
    // No menu place until the Edu panel exists (P1.8): the commands are headless-only for now.
    vec![
        CommandSpec {
            id: INSERT,
            label: "Code Block",
            menu: &[],
            shortcut: None,
            params: "{text: string | path: file (relative to the deck), select?: {region}|{symbol}|{lines: [first,last]}|{} (default: whole file), language?: name or file extension (default: the file's), font?: family, size?: pt, theme?: light|dark, preset?: deck style preset (empty clears), line_numbers?: bool, wrap?: bool, fit?: bool (shrink the font so the whole code fits the window), interactive?: bool (step through the highlight ranges in the show), runner?: tools.toml runner, env?: tools.toml environment (empty: by the language / the runner's default), timeout_s?: seconds a run may live (0: until its slide is left in the show), highlight?: [line|[first,last]] (from 1), first_line?: n (from 1), rect?: [x,y,w,h] (the window on the code; default: all of it, cut to 90 % of the slide)} → {id, syntax}",
            enabled: has_slide,
            run: insert_code,
            journal: true,
            undoable: true,
        },
        CommandSpec {
            id: UPDATE,
            label: "Update Code Block",
            menu: &[],
            shortcut: None,
            params: "{id: shape id, text?: string, path?: file (relative to the deck), select?: {region}|{symbol}|{lines: [first,last]}|{}, language?: name or file extension, font?: family, size?: pt, theme?: light|dark, preset?: deck style preset (empty clears), line_numbers?: bool, wrap?: bool, fit?: bool (shrink the font so the whole code fits the window), interactive?: bool (step through the highlight ranges in the show), runner?, env? (empty clears), timeout_s?: seconds a run may live (0: until its slide is left in the show; null clears), highlight?: [line|[first,last]] ([] clears), first_line?: n (the window's first line, at most the last line), rect?: [x,y,w,h] (default: the shape's current size)} → {id, syntax, first_line}",
            enabled: has_slide,
            run: update_code,
            journal: true,
            undoable: true,
        },
        CommandSpec {
            id: REINDENT,
            label: "Reindent Code",
            menu: &[],
            shortcut: None,
            params: "{id: shape id, width?: spaces per level, 1–16 (default 4)} → {id, syntax, changed: bool} (brace languages by nesting, others rescaled; F1c)",
            enabled: has_slide,
            run: reindent_code,
            journal: true,
            undoable: true,
        },
        CommandSpec {
            id: crate::sync::STATUS,
            label: "Code Sources",
            menu: &[],
            shortcut: None,
            params: "{} → {blocks: [{slide (from 0), id, path, select, file: ok|changed|relinked|missing|broken, detail, edited: bool}]} (every file-backed code block of the deck)",
            enabled: deckcraft_engine::cmd::has_doc,
            run: crate::sync::status,
            journal: false,
            undoable: false,
        },
        CommandSpec {
            id: crate::sync::REFRESH,
            label: "Refresh Code from Files",
            menu: &[],
            shortcut: None,
            params: "{ids?: [shape id] (default: every file-backed block), force?: bool (also replace code edited on the slide)} → {refreshed: [id], unchanged: [id], skipped: [{id, reason}]}",
            enabled: deckcraft_engine::cmd::has_doc,
            run: crate::sync::refresh,
            journal: true,
            undoable: true,
        },
        CommandSpec {
            id: crate::sync::WRITE,
            label: "Write Code to File",
            menu: &[],
            shortcut: None,
            params: "{id: shape id, confirm?: bool (default false: only show the diff)} → {path, changed: bool, diff: unified text, written: bool} (refused when the file changed, moved, is missing or read-only; Undo restores the block, not the file)",
            enabled: deckcraft_engine::cmd::has_doc,
            run: crate::sync::write,
            journal: true,
            undoable: true,
        },
    ]
}

fn bad(cmd: &str, msg: impl std::fmt::Display) -> EngineError {
    EngineError::BadParams { cmd: cmd.into(), msg: msg.to_string() }
}

/// Reads the parameters of one command, with its id in every error.
struct Params<'a> {
    cmd: &'static str,
    p: &'a Value,
}

impl Params<'_> {
    /// The value of `key`, with `null` treated as absent.
    fn get(&self, key: &str) -> Option<&Value> {
        self.p.get(key).filter(|v| !v.is_null())
    }

    fn string(&self, key: &str) -> Result<Option<String>, EngineError> {
        self.get(key).map(|v| v.as_str().map(str::to_string).ok_or_else(|| bad(self.cmd, format!("`{key}` must be a string")))).transpose()
    }

    fn number(&self, key: &str) -> Result<Option<f64>, EngineError> {
        self.get(key).map(|v| v.as_f64().ok_or_else(|| bad(self.cmd, format!("`{key}` must be a number")))).transpose()
    }

    fn count(&self, key: &str) -> Result<Option<usize>, EngineError> {
        self.get(key)
            .map(|v| v.as_u64().and_then(|n| usize::try_from(n).ok()).ok_or_else(|| bad(self.cmd, format!("`{key}` must be a whole number"))))
            .transpose()
    }

    /// `rect`: four finite numbers, with a width and height inside `kind::VIEW_RANGE`.
    fn rect(&self) -> Result<Option<Xfrm>, EngineError> {
        let Some(v) = self.get("rect") else { return Ok(None) };
        let n: Vec<f64> = v.as_array().map(|a| a.iter().filter_map(Value::as_f64).filter(|x| x.is_finite()).collect()).unwrap_or_default();
        match n[..] {
            [x, y, w, h] if kind::VIEW_RANGE.contains(&w) && kind::VIEW_RANGE.contains(&h) => Ok(Some(Xfrm::new(x, y, w, h))),
            _ => Err(bad(self.cmd, "`rect` must be [x, y, w, h] in points, with w and h from 1 to 10000")),
        }
    }

    /// `highlight`: a list of lines and `[first, last]` pairs.
    fn highlight(&self) -> Result<Option<Vec<[usize; 2]>>, EngineError> {
        let Some(v) = self.get("highlight") else { return Ok(None) };
        let line = |v: &Value| v.as_u64().and_then(|n| usize::try_from(n).ok());
        let wrong = || bad(self.cmd, "`highlight` must be a list of lines and [first, last] pairs");
        let items = v.as_array().ok_or_else(wrong)?;
        items
            .iter()
            .map(|item| match item {
                Value::Array(pair) => match pair.as_slice() {
                    [a, b] => Some([line(a)?, line(b)?]),
                    _ => None,
                },
                _ => line(item).map(|n| [n, n]),
            })
            .collect::<Option<Vec<_>>>()
            .map(Some)
            .ok_or_else(wrong)
    }

    /// Apply every field present in the parameters to `data`.
    fn apply(&self, data: &mut CodeData) -> Result<(), EngineError> {
        if let Some(text) = self.string("text")? {
            data.text = text;
        }
        if let Some(language) = self.string("language")? {
            data.language = language;
        }
        if let Some(font) = self.string("font")? {
            data.style.font = Some(font);
        }
        if let Some(size) = self.number("size")? {
            data.style.size_pt = Some(size);
        }
        if let Some(theme) = self.string("theme")? {
            data.style.theme = Some(theme);
        }
        if let Some(preset) = self.string("preset")? {
            // An empty name clears it.
            data.style.preset = Some(preset).filter(|p| !p.is_empty());
        }
        if let Some(runner) = self.string("runner")? {
            data.runner = runner;
        }
        if let Some(env) = self.string("env")? {
            data.env = env;
        }
        if let Some(v) = self.p.get("timeout_s") {
            // Read raw: `get` hides null, which clears the limit here. 0 means "until the slide is left" (D-073).
            data.timeout_s = if v.is_null() {
                None
            } else {
                Some(v.as_u64().filter(|n| *n <= 86_400).ok_or_else(|| bad(self.cmd, "`timeout_s` must be 0–86400 seconds or null"))?)
            };
        }
        if let Some(v) = self.get("interactive") {
            data.interactive = v.as_bool().ok_or_else(|| bad(self.cmd, "`interactive` must be true or false"))?;
        }
        if let Some(v) = self.get("wrap") {
            data.style.wrap = Some(v.as_bool().ok_or_else(|| bad(self.cmd, "`wrap` must be true or false"))?);
        }
        if let Some(v) = self.get("fit") {
            data.style.fit = Some(v.as_bool().ok_or_else(|| bad(self.cmd, "`fit` must be true or false"))?);
        }
        if let Some(v) = self.get("line_numbers") {
            data.style.line_numbers = Some(v.as_bool().ok_or_else(|| bad(self.cmd, "`line_numbers` must be true or false"))?);
        }
        if let Some(highlight) = self.highlight()? {
            data.highlight = highlight;
        }
        if let Some(path) = self.string("path")? {
            let select = data.source.take().map(|s| s.select).unwrap_or_default();
            data.source = Some(Source { path, select, hash: None, other: Default::default() });
        }
        if let Some(v) = self.get("select") {
            let select: Select =
                serde_json::from_value(v.clone()).map_err(|_| bad(self.cmd, "`select` must be {region}, {symbol}, {lines: [first, last]} or {}"))?;
            let source = data.source.as_mut().ok_or_else(|| bad(self.cmd, "`select` needs a `path`"))?;
            source.select = select;
        }
        if let Some(first_line) = self.count("first_line")? {
            let view = data.view.get_or_insert(View { width_pt: 0.0, height_pt: 0.0, first_line: 1 });
            view.first_line = first_line;
        }
        Ok(())
    }
}

/// Read `data.source` (the deck's folder first, then relinking) into `data.text`, with its hash and
/// the path as stored; the language defaults to the file's extension.
fn load(s: &Session, cmd: &str, data: &mut CodeData) -> Result<(), EngineError> {
    let Some(source) = data.source.as_mut() else { return Ok(()) };
    let deck = s.doc()?.path.clone();
    let found = file::resolve(deck.as_deref(), source).map_err(|e| bad(cmd, e))?;
    if data.language.is_empty()
        && let Some(ext) = std::path::Path::new(&found.path).extension()
    {
        data.language = ext.to_string_lossy().into_owned();
    }
    (source.path, source.hash) = (found.path, Some(found.hash));
    data.text = found.text;
    Ok(())
}

/// The pictures of `data` drawn in a `w`×`h` window (keeping its first line).
fn draw_at(cmd: &str, cx: &Context, data: &mut CodeData, w: f64, h: f64) -> Result<(Fallback, String), EngineError> {
    let first_line = data.view.map_or(1, |v| v.first_line);
    data.view = Some(View { width_pt: w, height_pt: h, first_line });
    // The window can't start past the last line (0 stays, for `check` to refuse).
    let total = kind::lines(data, cx).total;
    if let Some(v) = data.view.as_mut() {
        v.first_line = first_line.min(total);
    }
    kind::fallback(data, cx).map_err(|e| bad(cmd, e))
}

/// The deck's presets and theme colours.
fn context(s: &Session, cmd: &str) -> Result<Context, EngineError> {
    Context::of(&s.doc()?.doc).map_err(|e| bad(cmd, e))
}

/// Store `pictures` as the picture of `shape` and `data` as its payload.
fn dress(doc: &mut Presentation, cmd: &str, shape: &mut Shape, data: &CodeData, pictures: Fallback, syntax: &str) -> Result<(), EngineError> {
    edu_core::repair::set_pictures(doc, shape, pictures).map_err(|e| bad(cmd, e))?;
    let excerpt: String = data.text.chars().take(ALT_TEXT).collect();
    shape.descr = format!("Code ({syntax}): {excerpt}");
    let envelope = Envelope { kind: kind::KIND.into(), version: kind::VERSION, data: serde_json::to_value(data).map_err(|e| bad(cmd, e))? };
    element::write(shape, &envelope).map_err(|e| bad(cmd, e))
}

fn insert_code(s: &mut Session, p: &Value) -> deckcraft_engine::Result<Value> {
    let params = Params { cmd: INSERT, p };
    let mut data = CodeData::default();
    if params.get("text").is_none() && params.get("path").is_none() {
        return Err(bad(INSERT, "`text` or `path` is required"));
    }
    params.apply(&mut data)?;
    if data.source.is_some() {
        load(s, INSERT, &mut data)?;
    }
    let rect = params.rect()?;
    let slide = s.doc()?.doc.slide_size;
    let cx = context(s, INSERT)?;
    let (pictures, syntax, rect) = match rect {
        Some(rect) => {
            let (pictures, syntax) = draw_at(INSERT, &cx, &mut data, rect.w, rect.h)?;
            (pictures, syntax, rect)
        }
        None => {
            // The natural size, cut (never scaled) to fit the slide, centred.
            let (whole, _) = kind::fallback(&CodeData { view: None, ..data.clone() }, &cx).map_err(|e| bad(INSERT, e))?;
            let w = whole.width_pt.min(slide.width * MAX_SHARE).max(1.0);
            let h = whole.height_pt.min(slide.height * MAX_SHARE).max(1.0);
            let (pictures, syntax) = draw_at(INSERT, &cx, &mut data, w, h)?;
            (pictures, syntax, Xfrm::new((slide.width - w) / 2.0, (slide.height - h) / 2.0, w, h))
        }
    };
    let id = s.edit(|doc, sel| {
        let id = ShapeId(doc.alloc_id().ok_or_else(|| bad(INSERT, "the presentation has no room for more objects"))?);
        let mut shape = Shape { id, name: edu_core::label::next(doc, kind::KIND).unwrap_or_default(), xfrm: Some(rect), ..Default::default() };
        shape.kind = ShapeKind::Picture { fill: PictureFill::default() };
        dress(doc, INSERT, &mut shape, &data, pictures, &syntax)?;
        deckcraft_engine::shapes_mut(doc, sel).ok_or_else(|| bad(INSERT, "no slide"))?.push(shape);
        sel.shapes = vec![id];
        sel.text = None;
        Ok(id)
    })?;
    Ok(json!({"id": id.0, "syntax": syntax}))
}

fn reindent_code(s: &mut Session, p: &Value) -> deckcraft_engine::Result<Value> {
    let params = Params { cmd: REINDENT, p };
    let id = params.count("id")?.and_then(|n| u32::try_from(n).ok()).ok_or_else(|| bad(REINDENT, "`id` (a shape id) is required"))?;
    let width = match params.count("width")? {
        None => DEFAULT_WIDTH,
        Some(n) => Some(n).filter(|w| crate::indent::WIDTHS.contains(w)).ok_or_else(|| bad(REINDENT, "`width` must be 1 to 16"))?,
    };
    let not_code = || bad(REINDENT, format!("shape {id} is not a code block on the current slide"));
    let shape = s.doc()?.current_slide().and_then(|slide| slide.shapes.iter().find(|x| x.id.0 == id)).ok_or_else(not_code)?;
    let envelope = element::read(shape).map_err(|e| bad(REINDENT, e))?.filter(|e| e.kind == kind::KIND).ok_or_else(not_code)?;
    let data: CodeData = serde_json::from_value(envelope.data).map_err(|e| bad(REINDENT, e))?;
    let text = crate::indent::reindent(&data.text, &data.language, width);
    if text == data.text {
        return Ok(json!({"id": id, "changed": false}));
    }
    let mut answer = update_code(s, &json!({"id": id, "text": text}))?;
    answer["changed"] = json!(true);
    Ok(answer)
}

fn update_code(s: &mut Session, p: &Value) -> deckcraft_engine::Result<Value> {
    let params = Params { cmd: UPDATE, p };
    let id = params.count("id")?.and_then(|n| u32::try_from(n).ok()).ok_or_else(|| bad(UPDATE, "`id` (a shape id) is required"))?;
    let not_code = || bad(UPDATE, format!("shape {id} is not a code block on the current slide"));
    let shape = s.doc()?.current_slide().and_then(|slide| slide.shapes.iter().find(|x| x.id.0 == id)).cloned().ok_or_else(not_code)?;
    let envelope = element::read(&shape).map_err(|e| bad(UPDATE, e))?.filter(|e| e.kind == kind::KIND).ok_or_else(not_code)?;
    let mut data: CodeData = serde_json::from_value(envelope.data).map_err(|e| bad(UPDATE, e))?;
    params.apply(&mut data)?;
    if params.get("path").is_some() || params.get("select").is_some() {
        load(s, UPDATE, &mut data)?;
    }
    let rect = params.rect()?;
    let mut xfrm = shape.xfrm.unwrap_or_default();
    if let Some(r) = rect {
        (xfrm.x, xfrm.y, xfrm.w, xfrm.h) = (r.x, r.y, r.w, r.h);
    }
    if !kind::VIEW_RANGE.contains(&xfrm.w) || !kind::VIEW_RANGE.contains(&xfrm.h) {
        return Err(bad(UPDATE, "the shape's size is outside 1–10000 pt; give a `rect`"));
    }
    let (pictures, syntax) = draw_at(UPDATE, &context(s, UPDATE)?, &mut data, xfrm.w, xfrm.h)?;
    s.edit(|doc, sel| {
        let list = deckcraft_engine::shapes_mut(doc, sel).ok_or_else(|| bad(UPDATE, "no slide"))?;
        let mut target = list.iter().find(|x| x.id.0 == id).cloned().ok_or_else(not_code)?;
        target.xfrm = Some(xfrm);
        dress(doc, UPDATE, &mut target, &data, pictures, &syntax)?;
        let list = deckcraft_engine::shapes_mut(doc, sel).ok_or_else(|| bad(UPDATE, "no slide"))?;
        if let Some(slot) = list.iter_mut().find(|x| x.id.0 == id) {
            *slot = target;
        }
        Ok(())
    })?;
    Ok(json!({"id": id, "syntax": syntax, "first_line": data.view.map_or(1, |v| v.first_line)}))
}
