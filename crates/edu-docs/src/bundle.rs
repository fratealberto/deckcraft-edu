//! # bundle — open a doc bundle and read its pages
//!
//! [`Bundle::open`] reads `manifest.json` and checks it: the format name and version, entry ids
//! present and unique, page paths that stay inside the bundle (a bundle comes from a program or
//! another computer, so `../` or an absolute path is refused, not followed). Files have size
//! limits, so a broken provider can't make the app read gigabytes.
//!
//! Rust note: [`Bundle::entry`] returns `Option<&Entry>`, a borrow of the entry inside the
//! manifest: no copy, and the compiler keeps the bundle alive while it is used.

use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::Error;

/// The format name in `manifest.json`.
pub const FORMAT: &str = "edu-doc-bundle";
const MAX_MANIFEST: u64 = 32 << 20;
const MAX_PAGE: u64 = 4 << 20;

/// `manifest.json`.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Manifest {
    pub format: String,
    pub version: u32,
    #[serde(default)]
    pub library: String,
    #[serde(default)]
    pub library_version: String,
    #[serde(default)]
    pub generated: String,
    #[serde(default)]
    pub entries: Vec<Entry>,
}

/// One documented symbol.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
pub struct Entry {
    pub id: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    #[serde(default)]
    pub signatures: Vec<String>,
    #[serde(default)]
    pub summary: String,
    /// The page, relative to the bundle folder.
    #[serde(default)]
    pub page: String,
}

/// An opened bundle: its folder and checked manifest.
#[derive(Clone, Debug)]
pub struct Bundle {
    pub dir: PathBuf,
    pub manifest: Manifest,
}

fn read(path: &Path, max: u64) -> Result<String, Error> {
    let shown = path.display().to_string();
    let len = std::fs::metadata(path).map_err(|e| Error::Io(shown.clone(), e))?.len();
    if len > max {
        return Err(Error::Format(format!("{shown} is larger than {} MiB", max >> 20)));
    }
    std::fs::read_to_string(path).map_err(|e| Error::Io(shown, e))
}

/// `page` as a path inside the bundle: relative, no `..`.
fn inside(page: &str) -> bool {
    let p = Path::new(page);
    !page.is_empty() && p.components().all(|c| matches!(c, Component::Normal(_) | Component::CurDir))
}

impl Bundle {
    /// Read and check `dir/manifest.json`.
    pub fn open(dir: &Path) -> Result<Bundle, Error> {
        let text = read(&dir.join("manifest.json"), MAX_MANIFEST)?;
        let manifest: Manifest = serde_json::from_str(&text).map_err(|e| Error::Format(format!("manifest.json: {e}")))?;
        Self::check(&manifest)?;
        Ok(Bundle { dir: dir.to_path_buf(), manifest })
    }

    fn check(m: &Manifest) -> Result<(), Error> {
        if m.format != FORMAT || m.version != 1 {
            return Err(Error::Format(format!("expected format `{FORMAT}` version 1, found `{}` version {}", m.format, m.version)));
        }
        let mut seen = std::collections::HashSet::new();
        for e in &m.entries {
            if e.id.trim().is_empty() {
                return Err(Error::Format("an entry has no id".into()));
            }
            if !seen.insert(e.id.as_str()) {
                return Err(Error::Format(format!("entry `{}` appears twice", e.id)));
            }
            if !e.page.is_empty() && !inside(&e.page) {
                return Err(Error::Format(format!("entry `{}`: page `{}` is outside the bundle", e.id, e.page)));
            }
        }
        Ok(())
    }

    /// The entry with this id.
    pub fn entry(&self, id: &str) -> Option<&Entry> {
        self.manifest.entries.iter().find(|e| e.id == id)
    }

    /// The Markdown page of entry `id` (empty when the entry has none).
    pub fn page(&self, id: &str) -> Result<String, Error> {
        let e = self.entry(id).ok_or_else(|| Error::Unknown(id.to_string()))?;
        if e.page.is_empty() {
            return Ok(String::new());
        }
        read(&self.dir.join(&e.page), MAX_PAGE)
    }

    /// Entries whose parent is `parent` (`None`: the top level, i.e. no parent or a parent that is
    /// not itself an entry), in manifest order.
    pub fn children(&self, parent: Option<&str>) -> Vec<&Entry> {
        self.manifest
            .entries
            .iter()
            .filter(|e| match (parent, e.parent.as_deref()) {
                (Some(p), Some(q)) => p == q,
                (None, None) => true,
                (None, Some(q)) => self.entry(q).is_none(),
                (Some(_), None) => false,
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_must_stay_inside_the_bundle() {
        assert!(inside("pages/a.md") && inside("./pages/a.md"));
        assert!(!inside("../secret.md") && !inside("/etc/passwd") && !inside("pages/../../x") && !inside(""));
    }
}
