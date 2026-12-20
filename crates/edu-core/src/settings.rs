//! # settings — what a deck tells its Edu elements (F8: style presets, theme colours)
//!
//! ## What it does
//! A deck keeps its Edu settings in one presentation-level tag, [`TAG`], as JSON:
//! `{"presets": {"code-small": {"size_pt": 11, "line_numbers": false}}}`. Presentation tags are
//! PowerPoint's add-in data (`p:custDataLst`), which DeckCraft and PowerPoint both keep, like the
//! element tags (D-022). Keys this version doesn't read are kept.
//!
//! A [`Context`] is what an element is drawn with besides its own payload: the deck's settings and
//! the colours of its theme. [`crate::registry::ExtensionKind::fallback`] receives it, so every
//! picture of a deck, redrawn by any command or by a repair, follows the same presets.
//!
//! ## Libraries used and why
//! `serde_json` for the tag's value; `deckcraft-model` for the presentation and its theme.
//!
//! ## Rust concepts used here
//! - `BTreeMap` keeps the presets sorted by name, so the tag is written the same way every time
//!   and lists show presets in a stable order.
//!
//! ## Upstream touch points
//! `Presentation::tags` and `Master::theme.colors` (public fields).

use std::collections::BTreeMap;

use deckcraft_model::Presentation;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::Error;
use crate::fallback::Rgb;

/// The presentation tag holding the settings.
pub const TAG: &str = "EDU_SETTINGS";

/// The deck's Edu settings.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    /// Named styles, each a partial `style` object (the keys a kind's `style` takes).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub presets: BTreeMap<String, Map<String, Value>>,
    #[serde(flatten)]
    pub other: Map<String, Value>,
}

impl Settings {
    /// The settings stored in `doc`; none stored gives the defaults.
    pub fn read(doc: &Presentation) -> Result<Self, Error> {
        match doc.tags.iter().find(|(k, _)| k == TAG) {
            Some((_, v)) => serde_json::from_str(v).map_err(|e| Error::Invalid(format!("the deck's {TAG} tag: {e}"))),
            None => Ok(Self::default()),
        }
    }

    /// Store these settings in `doc` (empty settings remove the tag).
    pub fn write(&self, doc: &mut Presentation) -> Result<(), Error> {
        doc.tags.retain(|(k, _)| k != TAG);
        if *self != Self::default() {
            doc.tags.push((TAG.into(), serde_json::to_string(self)?));
        }
        Ok(())
    }

    /// Preset `name`, or an error naming the ones there are.
    pub fn preset(&self, name: &str) -> Result<&Map<String, Value>, Error> {
        self.presets.get(name).ok_or_else(|| {
            let known: Vec<&str> = self.presets.keys().map(String::as_str).collect();
            let hint = if known.is_empty() { "the deck has no presets".to_string() } else { format!("presets: {}", known.join(", ")) };
            Error::Invalid(format!("no style preset `{name}` ({hint})"))
        })
    }
}

/// What an element is drawn with besides its payload.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Context {
    pub settings: Settings,
    /// The twelve colours of the deck's theme in DrawingML order (dark 1, light 1, dark 2, light 2,
    /// accents 1–6, hyperlink, followed hyperlink); `None` without a master.
    pub colors: Option<[Rgb; 12]>,
    /// The theme's Latin heading and body typefaces (major, minor); `None` without a master.
    pub fonts: Option<[String; 2]>,
}

impl Context {
    /// The context of `doc`: its settings and the theme of its first master.
    pub fn of(doc: &Presentation) -> Result<Self, Error> {
        let colors = doc.masters.first().map(|m| m.theme.colors.colors.map(|c| [c.r, c.g, c.b]));
        let fonts = doc.masters.first().map(|m| [m.theme.fonts.major.latin.clone(), m.theme.fonts.minor.latin.clone()]);
        Ok(Context { settings: Settings::read(doc)?, colors, fonts })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn settings_round_trip_through_the_deck_tag_and_keep_unknown_keys() {
        let mut doc = Presentation::default();
        assert_eq!(Settings::read(&doc).unwrap(), Settings::default());
        let mut s: Settings = serde_json::from_value(json!({"presets": {"small": {"size_pt": 11}}, "env": "devel"})).unwrap();
        s.write(&mut doc).unwrap();
        let back = Settings::read(&doc).unwrap();
        assert_eq!(back, s);
        assert_eq!(back.other["env"], "devel");
        assert!(back.preset("small").is_ok());
        let e = back.preset("big").unwrap_err().to_string();
        assert!(e.contains("small"), "{e}");
        s = Settings::default();
        s.write(&mut doc).unwrap();
        assert!(doc.tags.iter().all(|(k, _)| k != TAG), "empty settings leave no tag");
    }

    #[test]
    fn a_damaged_tag_is_an_error_not_silent_defaults() {
        let mut doc = Presentation::default();
        doc.tags.push((TAG.into(), "{not json".into()));
        assert!(Settings::read(&doc).is_err());
    }
}
