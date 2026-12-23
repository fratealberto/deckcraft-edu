//! # look — the interface theme, density and show wheel (F8b, UX18, D-067, D-096)
//!
//! ## What it does
//! DeckCraft draws its window from Craft theme tokens but offers only Light and Dark. Edu adds a
//! choice of **interface theme** — Craft's built-in themes and five Edu themes in `themes/`
//! (rounder corners, a vivid accent, light and dark) — and of **density** (compact or roomy).
//! The choice is kept in `look.json` beside the user's `tools.toml` and applied to the window's
//! root values every frame through the extension `root` hook (seam S5); Light/Dark stays
//! DeckCraft's own setting.
//!
//! ## Libraries used and why
//! - `craft::theme` (`format::parse`, `builtins`, `ThemeId`, `Size`): the theme model the window
//!   already uses, so every control follows the chosen theme with no colour of our own.
//!
//! ## Rust concepts
//! - `LazyLock`: the embedded theme files are parsed once, on first use, then shared.
//! - `std::mem::replace`: `RootEnv`'s builders take `self` by value; the hook swaps the value out
//!   of the `&mut`, builds the new one and puts it back.
//!
//! ## Upstream touch points
//! `Extension::root` (S5), `RootEnv::{set_theme, library_theme, density}`.

use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use craft::theme::{Size, ThemeDef, ThemeId};
use craft::ui::runtime::env::RootEnv;
use serde_json::{Value, json};

/// The Edu theme files (our own seeds and corner radii).
const FILES: [&str; 5] = [
    include_str!("../themes/ocean.json"),
    include_str!("../themes/forest.json"),
    include_str!("../themes/amber.json"),
    include_str!("../themes/violet.json"),
    include_str!("../themes/rose.json"),
];

static EDU_THEMES: LazyLock<Vec<Arc<ThemeDef>>> =
    LazyLock::new(|| FILES.iter().filter_map(|text| craft::theme::format::parse(text.as_bytes()).ok()).map(|f| Arc::new(f.theme)).collect());

/// The choices of console lines kept.
pub(crate) const CONSOLE_LINES: [usize; 5] = [100, 200, 500, 1000, 2000];

/// The choices of most presentations open at once (0: no limit).
pub(crate) const MAX_OPEN: [usize; 6] = [0, 3, 5, 8, 12, 20];

/// The user's choice: a theme id (empty: DeckCraft's own) and a density (`None`: DeckCraft's).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Look {
    pub theme: String,
    pub roomy: Option<bool>,
    /// The wheel and touchpad turn slides in the show (upstream's way); off by default (D-096).
    pub wheel_turns: bool,
    /// Output lines a run leaves in its console, to scroll back through.
    pub console_lines: usize,
    /// The current slide and the number of slides at the bottom of the show (D-106).
    pub slide_number: bool,
    /// Most presentations open at once; opening one more closes the oldest (0: no limit, D-106).
    pub max_open: usize,
}

impl Default for Look {
    fn default() -> Self {
        Look {
            theme: String::new(),
            roomy: None,
            wheel_turns: false,
            console_lines: edu_console::kind::DEFAULT_KEPT,
            slide_number: false,
            max_open: 0,
        }
    }
}

/// The choice, read from `look.json` on first use.
static LOOK: LazyLock<Mutex<Look>> = LazyLock::new(|| {
    let look = load();
    edu_console::kind::set_kept_lines(look.console_lines);
    Mutex::new(look)
});

fn file() -> Option<std::path::PathBuf> {
    Some(edu_tools::config::user_path()?.with_file_name("look.json"))
}

fn load() -> Look {
    let Some(text) = file().and_then(|f| std::fs::read_to_string(f).ok()) else { return Look::default() };
    let v: Value = serde_json::from_str(&text).unwrap_or_default();
    Look {
        theme: v["theme"].as_str().unwrap_or_default().to_string(),
        roomy: v["roomy"].as_bool(),
        wheel_turns: v["show_wheel_turns"].as_bool().unwrap_or(false),
        console_lines: v["console_lines"].as_u64().and_then(|n| usize::try_from(n).ok()).unwrap_or(edu_console::kind::DEFAULT_KEPT),
        slide_number: v["show_slide_number"].as_bool().unwrap_or(false),
        max_open: v["max_open"].as_u64().and_then(|n| usize::try_from(n).ok()).unwrap_or(0),
    }
}

/// The current choice.
pub(crate) fn current() -> Look {
    LOOK.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

/// Keep `look` and save it (a failed save is reported, the choice still applies now).
pub(crate) fn set(look: Look) -> Result<(), String> {
    *LOOK.lock().unwrap_or_else(PoisonError::into_inner) = look.clone();
    edu_console::kind::set_kept_lines(look.console_lines);
    let Some(path) = file() else { return Ok(()) };
    let text = json!({
        "theme": look.theme, "roomy": look.roomy, "show_wheel_turns": look.wheel_turns, "console_lines": look.console_lines,
        "show_slide_number": look.slide_number, "max_open": look.max_open,
    })
    .to_string();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))
}

/// Every theme on offer: id and name, DeckCraft's own first (empty id), then Edu's, then Craft's.
pub(crate) fn themes() -> Vec<(String, String)> {
    let mut out = vec![(String::new(), "DeckCraft".to_string())];
    out.extend(EDU_THEMES.iter().map(|t| (t.id.to_string(), t.name.clone())));
    out.extend(craft::theme::builtins().iter().map(|t| (t.id.to_string(), t.name.clone())));
    out
}

/// The extension's `root` hook: the chosen theme and density over DeckCraft's root values.
pub(crate) fn root(root: &mut RootEnv) {
    let look = current();
    if !look.theme.is_empty() {
        if let Some(def) = EDU_THEMES.iter().find(|t| t.id.to_string() == look.theme) {
            let r = std::mem::replace(root, RootEnv::new());
            *root = r.library_theme(def.clone());
        } else if let Ok(id) = ThemeId::parse(&look.theme) {
            root.set_theme(id);
        }
    }
    if let Some(roomy) = look.roomy {
        let r = std::mem::replace(root, RootEnv::new());
        *root = r.density(if roomy { Size::Comfortable } else { Size::Compact });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_edu_theme_file_is_a_valid_theme_with_a_unique_id() {
        assert_eq!(EDU_THEMES.len(), FILES.len(), "a theme file failed to parse");
        let ids: std::collections::HashSet<String> = themes().into_iter().map(|(id, _)| id).collect();
        assert_eq!(ids.len(), themes().len());
    }
}
