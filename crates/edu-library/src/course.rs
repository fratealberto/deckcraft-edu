//! # course — a lesson library built from course sources by a `course.toml` (F11d, D-094)
//!
//! ## What it does
//! `edu.importCourse {manifest, target}` reads the manifest (FORMATS §9) and, lesson by lesson,
//! runs `edu.importAsciidoc` on its slide file with its chapters and assets into
//! `<target>/<out>/<name>.deckcraft`, then writes `<target>/library.toml` in the manifest's
//! order, a group per `out` parent folder. Nothing is written into the source folders; a deck
//! that exists already is kept (listed, not imported again), so a re-run fills in only what is
//! new. Programs of the lessons are copied, never run (C5).
//!
//! ## Libraries used and why
//! `toml` + `serde` read the manifest (already used for `library.toml`).
//!
//! ## Rust concepts used here
//! - `#[serde(untagged)]`: an asset is either a folder name or `{from, to}`, and serde tries each
//!   shape in turn.

use std::path::{Component, Path, PathBuf};

use deckcraft_engine::cmd::{CommandSpec, always};
use deckcraft_engine::{EngineError, Session};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::scan::{self, Deck};

pub(crate) const COURSE: &str = "edu.importCourse";
/// Largest manifest read, in bytes.
const MAX_MANIFEST: u64 = 1 << 20;

#[derive(Debug, Deserialize)]
struct Manifest {
    #[serde(default)]
    aspect: Option<String>,
    /// Every asset is linked, not copied (D-105).
    #[serde(default)]
    link_assets: bool,
    /// Links made in the library itself, beside the lessons' folders (D-105): for demos that
    /// reach a course's shared folder (`../../media`) from their own.
    #[serde(default)]
    link: Vec<Link>,
    #[serde(default)]
    lesson: Vec<Entry>,
}

#[derive(Debug, Deserialize)]
struct Entry {
    /// The lesson's folder in the library.
    out: String,
    /// The slide file.
    slides: String,
    #[serde(default)]
    chapters: Option<Vec<Chapter>>,
    #[serde(default)]
    assets: Vec<Asset>,
    /// The deck's file name (default: the last part of `out`).
    #[serde(default)]
    name: Option<String>,
    /// The environment (or logical name, D-095) its programs run in.
    #[serde(default)]
    env: Option<String>,
    /// Folders a file the lesson names is looked for in when it is not beside it.
    #[serde(default)]
    search: Vec<String>,
}

/// `[[link]] from = "chapters/media", to = "03.MachineLearning/media"`.
#[derive(Debug, Deserialize)]
struct Link {
    from: String,
    /// Inside the library.
    to: String,
}

#[derive(Debug, Deserialize, serde::Serialize)]
struct Chapter {
    path: String,
    lang: String,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum Asset {
    Folder(String),
    Moved {
        from: String,
        to: String,
        #[serde(default)]
        link: Option<bool>,
    },
}

pub(crate) fn spec() -> CommandSpec {
    CommandSpec {
        id: COURSE,
        label: "Import Course",
        menu: &[],
        shortcut: None,
        params: "{manifest: course.toml (FORMATS §9), target: the library's folder, docs?: bool | env, download_pictures?: bool, attributes?: {name: value}} → {decks: [{out, path, slides, chapters, copied, linked, missing, failed}], existing: [{path, linked}], linked: n ([[link]] entries made in the library), errors: [{out, error}], library: path} (each [[lesson]] imported with edu.importAsciidoc into <target>/<out>/<name>.deckcraft with its chapters and assets (link_assets = true, or link = true on an asset, links them instead of copying); decks that exist are kept, and get the asset links they lack; library.toml written in the manifest's order; nothing is written into the source folders and nothing is run; desktop only)",
        enabled: always,
        run: import_course,
        journal: true,
        undoable: false,
    }
}

fn bad(msg: impl std::fmt::Display) -> EngineError {
    EngineError::BadParams { cmd: COURSE.into(), msg: msg.to_string() }
}

/// A relative path that stays inside its folder (no `..`, not absolute).
fn inside(rel: &str) -> bool {
    let p = Path::new(rel);
    !rel.is_empty() && p.components().all(|c| matches!(c, Component::Normal(_)))
}

fn import_course(s: &mut Session, p: &Value) -> deckcraft_engine::Result<Value> {
    if cfg!(target_arch = "wasm32") {
        return Err(bad("importing a course needs the desktop app"));
    }
    let text = |k: &str| p.get(k).and_then(Value::as_str).filter(|v| !v.trim().is_empty());
    let manifest = PathBuf::from(text("manifest").ok_or_else(|| bad("`manifest` (a course.toml) is required"))?);
    let target = PathBuf::from(text("target").ok_or_else(|| bad("`target` (the library's folder) is required"))?);
    deckcraft_engine::file_access::check_read(&manifest.to_string_lossy()).map_err(bad)?;
    deckcraft_engine::file_access::check_write(&target.to_string_lossy()).map_err(bad)?;
    let size = std::fs::metadata(&manifest).map_err(|e| bad(format!("{}: {e}", manifest.display())))?.len();
    if size > MAX_MANIFEST {
        return Err(bad(format!("{} is larger than 1 MB", manifest.display())));
    }
    let body = std::fs::read_to_string(&manifest).map_err(|e| bad(format!("{}: {e}", manifest.display())))?;
    let course: Manifest = toml::from_str(&body).map_err(|e| bad(format!("{}: {}", manifest.display(), e.message())))?;
    let base = manifest.parent().unwrap_or(Path::new(".")).to_path_buf();
    let resolve = |p: &str| base.join(p);
    let (mut decks, mut existing, mut errors, mut order) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for e in &course.lesson {
        if !inside(&e.out) {
            errors.push(json!({"out": e.out, "error": "`out` must be a folder inside the library"}));
            continue;
        }
        let name = e.name.clone().unwrap_or_else(|| e.out.rsplit('/').next().unwrap_or(&e.out).to_string());
        let rel = format!("{}/{name}.deckcraft", e.out.trim_end_matches('/'));
        let deck = target.join(&rel);
        let folder = rel.rsplit_once('/').map(|(f, _)| f.rsplit_once('/').map_or("", |(g, _)| g)).unwrap_or("").to_string();
        let entry = Deck { path: rel.clone(), folder: if folder.is_empty() { e.out.clone() } else { folder }, name: name.clone() };
        if deck.exists() {
            // A deck kept gets the links its lesson asks for and does not have yet.
            let lesson_dir = resolve(&e.slides).parent().map(Path::to_path_buf).unwrap_or_else(|| base.clone());
            let deck_dir = deck.parent().map(Path::to_path_buf).unwrap_or_else(|| target.clone());
            let linked = links(&e.assets, course.link_assets, &lesson_dir, &deck_dir, &resolve, &mut errors, &e.out);
            existing.push(json!({"path": deck.to_string_lossy(), "linked": linked}));
            order.push(entry);
            continue;
        }
        let assets: Vec<Value> = e
            .assets
            .iter()
            .map(|a| match a {
                Asset::Folder(f) => json!({"from": f, "to": f, "link": course.link_assets}),
                Asset::Moved { from, to, link } => {
                    json!({"from": resolve(from).to_string_lossy(), "to": to, "link": link.unwrap_or(course.link_assets)})
                }
            })
            .collect();
        let mut q = json!({
            "path": resolve(&e.slides).to_string_lossy(),
            "target": deck.to_string_lossy(),
            "assets": assets,
        });
        if let Some(ch) = &e.chapters {
            let list: Vec<Value> = ch.iter().map(|c| json!({"path": resolve(&c.path).to_string_lossy(), "lang": c.lang})).collect();
            q["chapters"] = json!(list);
        }
        if !e.search.is_empty() {
            q["search"] = json!(e.search.iter().map(|d| resolve(d).to_string_lossy().into_owned()).collect::<Vec<_>>());
        }
        if let Some(env) = &e.env {
            q["env"] = json!(env);
        }
        if let Some(a) = &course.aspect {
            q["aspect"] = json!(a);
        }
        for key in ["docs", "download_pictures", "attributes"] {
            if let Some(v) = p.get(key) {
                q[key] = v.clone();
            }
        }
        match s.execute("edu.importAsciidoc", &q) {
            Ok(r) => {
                decks.push(json!({
                    "out": e.out, "path": r["path"], "slides": r["slides"], "chapters": r["chapters"],
                    "copied": r["copied"], "linked": r["linked"], "missing": r["missing"], "failed": r["failed"],
                }));
                order.push(entry);
                let _ = s.execute("file.close", &json!({}));
            }
            Err(err) => errors.push(json!({"out": e.out, "error": err.to_string()})),
        }
    }
    let mut linked = 0;
    for l in &course.link {
        let (from, dest) = (resolve(&l.from), target.join(&l.to));
        if !inside(&l.to) || !from.exists() {
            errors.push(
                json!({"out": l.to, "error": format!("a [[link]] needs an existing `from` and a `to` inside the library ({})", from.display())}),
            );
            continue;
        }
        match edu_tools::link::make(&from, &dest) {
            Ok(edu_tools::link::Made::Linked) => linked += 1,
            Ok(edu_tools::link::Made::Kept) => {}
            Err(err) => errors.push(json!({"out": l.to, "error": format!("{}: {err}", dest.display())})),
        }
    }
    let library = target.join(scan::TREE);
    let tree = scan::tree_text(&order).map_err(bad)?;
    std::fs::create_dir_all(&target).and_then(|_| std::fs::write(&library, tree)).map_err(|e| bad(format!("{}: {e}", library.display())))?;
    Ok(json!({"decks": decks, "existing": existing, "linked": linked, "errors": errors, "library": library.to_string_lossy()}))
}

/// Make the links `assets` ask for (all of them when `all`) that a kept deck lacks; how many.
fn links(
    assets: &[Asset],
    all: bool,
    lesson_dir: &Path,
    deck_dir: &Path,
    resolve: &dyn Fn(&str) -> PathBuf,
    errors: &mut Vec<Value>,
    out: &str,
) -> usize {
    let mut made = 0;
    for a in assets {
        let (from, to) = match a {
            Asset::Folder(f) if all => (lesson_dir.join(f), f.clone()),
            Asset::Moved { from, to, link } if link.unwrap_or(all) => (resolve(from), to.clone()),
            _ => continue,
        };
        if !inside(&to) || !from.exists() {
            continue;
        }
        let dest = deck_dir.join(&to);
        if deckcraft_engine::file_access::check_write(&dest.to_string_lossy()).is_err() {
            continue;
        }
        match edu_tools::link::make(&from, &dest) {
            Ok(edu_tools::link::Made::Linked) => made += 1,
            Ok(edu_tools::link::Made::Kept) => {}
            Err(err) => errors.push(json!({"out": out, "error": format!("{}: {err}", dest.display())})),
        }
    }
    made
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_manifest_reads_folders_moved_assets_and_chapters() {
        let m: Manifest = toml::from_str(
            "version = 1\naspect = \"16:9\"\n[[lesson]]\nout = \"02.Vision/CV_3\"\nslides = \"a/pres.adoc\"\n\
             chapters = [{ path = \"a/ita.adoc\", lang = \"it\" }]\nassets = [\"imgs\", { from = \"/old/Demo\", to = \"demo\" }]\n",
        )
        .unwrap();
        let e = &m.lesson[0];
        assert!(matches!(&e.assets[1], Asset::Moved { to, .. } if to == "demo"));
        assert_eq!(e.chapters.as_ref().map(Vec::len), Some(1));
        assert!(inside("02.Vision/CV_3") && !inside("../x") && !inside("/abs"));
    }
}
