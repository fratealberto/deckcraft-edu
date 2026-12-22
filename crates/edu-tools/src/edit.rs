//! # edit — change one entry of `tools.toml`, keeping everything else (F4)
//!
//! ## What it does
//! [`ToolsFile`] holds the file's text as a `toml_edit` document: [`ToolsFile::set`] writes one
//! `[envs.x]` / `[runners.x]` / `[renderers.x]` table (its own comments and the rest of the file stay as they
//! are), [`ToolsFile::remove`] deletes one. [`save`] writes the user's file atomically (a
//! temporary file renamed over it).
//!
//! ## Libraries used and why
//! `toml_edit` (MIT OR Apache-2.0, already in the graph through `toml`): a document model that
//! remembers comments, spacing and order, which `toml` drops.
//!
//! ## Rust concepts used here
//! - `T: Serialize` lets [`ToolsFile::set`] take an `Env`, a `Runner` or a `Renderer` alike.

use serde::Serialize;
use toml_edit::{DocumentMut, Item, Table};

use crate::Error;

/// The sections whose entries [`ToolsFile`] edits.
pub const SECTIONS: [&str; 4] = ["envs", "runners", "renderers", "docs.providers"];

/// A `tools.toml` being edited.
pub struct ToolsFile {
    doc: DocumentMut,
}

impl ToolsFile {
    /// Read `text` (empty: a new file with `version = 1`).
    pub fn parse(text: &str) -> Result<Self, Error> {
        let mut doc: DocumentMut = text.parse().map_err(|e: toml_edit::TomlError| Error::Config(e.to_string()))?;
        if !doc.contains_key("version") {
            doc.insert("version", toml_edit::value(1));
        }
        Ok(ToolsFile { doc })
    }

    /// Put `entry` at `[section.name]`, replacing its keys but keeping the comment above it.
    pub fn set<T: Serialize>(&mut self, section: &str, name: &str, entry: &T) -> Result<(), Error> {
        check(section, name)?;
        let new = toml_edit::ser::to_document(entry).map_err(|e| Error::Config(e.to_string()))?;
        let table = self.section(section)?;
        let decor = table.get(name).and_then(Item::as_table).map(|t| t.decor().clone());
        let mut fresh: Table = new.as_table().clone();
        fresh.set_implicit(false);
        // Inline tables (env_vars = { … }) read better than sub-tables here.
        for (_, item) in fresh.iter_mut() {
            if let Item::Table(t) = item {
                *item = Item::Value(toml_edit::Value::InlineTable(t.clone().into_inline_table()));
            }
        }
        if let Some(decor) = decor {
            *fresh.decor_mut() = decor;
        }
        table.insert(name, Item::Table(fresh));
        Ok(())
    }

    /// Set `[docs] docsets` (the docsets folder, D-061); `None` removes it.
    pub fn set_docsets(&mut self, folder: Option<&str>) -> Result<(), Error> {
        let item = self.doc.entry("docs").or_insert_with(|| Item::Table(Table::new()));
        let table = item.as_table_mut().ok_or_else(|| Error::Config("`docs` is not a table".into()))?;
        match folder {
            Some(f) => {
                table.insert("docsets", toml_edit::value(f));
            }
            None => {
                table.remove("docsets");
            }
        }
        Ok(())
    }

    /// Delete `[section.name]`; `false` when it was not there.
    pub fn remove(&mut self, section: &str, name: &str) -> Result<bool, Error> {
        check(section, name)?;
        Ok(self.section(section)?.remove(name).is_some())
    }

    /// The `[section]` table (`docs.providers` is `[docs]`'s `providers`), created (implicit, so no
    /// empty header is written) when missing.
    fn section(&mut self, section: &str) -> Result<&mut Table, Error> {
        let mut table: &mut Table = self.doc.as_table_mut();
        for part in section.split('.') {
            let item = table.entry(part).or_insert_with(|| {
                let mut t = Table::new();
                t.set_implicit(true);
                Item::Table(t)
            });
            table = item.as_table_mut().ok_or_else(|| Error::Config(format!("`{section}` is not a table")))?;
        }
        Ok(table)
    }

    /// The edited text.
    pub fn text(&self) -> String {
        self.doc.to_string()
    }
}

fn check(section: &str, name: &str) -> Result<(), Error> {
    if !SECTIONS.contains(&section) {
        return Err(Error::Config(format!("`{section}` can't be edited here")));
    }
    let ok = !name.is_empty() && name.len() <= 64 && name.chars().all(|c| c.is_ascii_alphanumeric() || "-_".contains(c));
    if ok { Ok(()) } else { Err(Error::Config(format!("`{name}` is not a valid name: use letters, digits, - and _"))) }
}

/// Write `text` as the user's `tools.toml` (atomically), after checking that it parses.
#[cfg(not(target_arch = "wasm32"))]
pub fn save(text: &str) -> Result<std::path::PathBuf, Error> {
    crate::config::parse(text)?;
    let path = crate::config::user_path().ok_or_else(|| Error::Config("no configuration folder (HOME is not set)".into()))?;
    let io = |e: std::io::Error| Error::Config(format!("{}: {e}", path.display()));
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(io)?;
    }
    let tmp = path.with_extension("toml.tmp");
    std::fs::write(&tmp, text).map_err(io)?;
    std::fs::rename(&tmp, &path).map_err(io)?;
    Ok(path)
}

/// The user's `tools.toml` text; empty when there is none.
#[cfg(not(target_arch = "wasm32"))]
pub fn read_user() -> Result<String, Error> {
    let Some(path) = crate::config::user_path() else { return Ok(String::new()) };
    match std::fs::read_to_string(&path) {
        Ok(text) => Ok(text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(Error::Config(format!("{}: {e}", path.display()))),
    }
}

/// The web build has no configuration file.
#[cfg(target_arch = "wasm32")]
pub fn save(_text: &str) -> Result<std::path::PathBuf, Error> {
    Err(Error::Unavailable)
}

/// The web build has no configuration file.
#[cfg(target_arch = "wasm32")]
pub fn read_user() -> Result<String, Error> {
    Err(Error::Unavailable)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Env, Runner, parse};

    const FILE: &str =
        "# my tools\nversion = 1\n\n# the WSL env\n[envs.a]   # trailing\npython = \"/usr/bin/python3\"\n\n[runners.py]\ncmd = \"{python}\"\n";

    #[test]
    fn setting_an_entry_keeps_the_other_comments_and_entries() {
        let mut f = ToolsFile::parse(FILE).unwrap();
        let env = Env { label: "A".into(), python: "/opt/py".into(), env_vars: [("K".to_string(), "1".to_string())].into(), ..Env::default() };
        f.set("envs", "a", &env).unwrap();
        f.set("runners", "node", &Runner { cmd: Some("node".into()), args: vec!["{file}".into()], ..Runner::default() }).unwrap();
        let text = f.text();
        assert!(text.starts_with("# my tools\n") && text.contains("# the WSL env\n"), "{text}");
        let tools = parse(&text).unwrap();
        assert_eq!(tools.envs["a"].python, "/opt/py");
        assert_eq!(tools.envs["a"].env_vars["K"], "1");
        assert_eq!(tools.runners.len(), 2);
        assert!(f.remove("runners", "py").unwrap() && !f.remove("runners", "py").unwrap());
        assert_eq!(parse(&f.text()).unwrap().runners.len(), 1);
    }

    #[test]
    fn the_docsets_folder_is_set_and_removed_without_touching_providers() {
        let mut f = ToolsFile::parse("version = 1\n[docs.providers.man]\ncmd = \"man\"\n").unwrap();
        f.set_docsets(Some("D:/Docsets")).unwrap();
        let tools = crate::config::parse(&f.text()).unwrap();
        assert_eq!((tools.docs.docsets.as_deref(), tools.docs.providers.len()), (Some("D:/Docsets"), 1));
        f.set_docsets(None).unwrap();
        assert!(crate::config::parse(&f.text()).unwrap().docs.docsets.is_none());
    }

    #[test]
    fn a_documentation_provider_is_set_under_docs_next_to_the_docsets_folder() {
        let mut f = ToolsFile::parse("version = 1\n[docs]\ndocsets = \"D:/Docsets\"\n").unwrap();
        f.set("docs.providers", "pydoc", &Runner { cmd: Some("pydoc".into()), args: vec!["{symbol}".into()], ..Runner::default() }).unwrap();
        let tools = crate::config::parse(&f.text()).unwrap();
        assert_eq!((tools.docs.docsets.as_deref(), tools.docs.providers["pydoc"].cmd.as_deref()), (Some("D:/Docsets"), Some("pydoc")));
        assert!(f.remove("docs.providers", "pydoc").unwrap());
        assert!(crate::config::parse(&f.text()).unwrap().docs.providers.is_empty());
    }

    #[test]
    fn a_new_file_gets_a_version_and_bad_names_are_refused() {
        let mut f = ToolsFile::parse("").unwrap();
        f.set("runners", "x", &Runner { cmd: Some("x".into()), ..Runner::default() }).unwrap();
        assert!(f.text().contains("version = 1") && f.text().contains("[runners.x]"), "{}", f.text());
        assert!(f.set("runners", "a b", &Runner::default()).is_err());
        assert!(f.set("docs", "x", &Runner::default()).is_err(), "a section outside SECTIONS is refused");
        assert!(ToolsFile::parse("[a\n").is_err());
    }
}
