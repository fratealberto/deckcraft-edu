//! # docset — Dash/Zeal docsets read in place (D-061)
//!
//! ## What it does
//! A docset is a folder `Name.docset/Contents/` with `Info.plist` (its title), an SQLite index
//! (`Resources/docSet.dsidx`) and the HTML pages (`Resources/Documents/`, or packed in
//! `Resources/tarix.tgz`). [`list`] finds the docsets in the folder the user set
//! (`[docs] docsets` in `tools.toml`, e.g. Zeal's docset folder). [`search`] looks names up in
//! the index, in both layouts it comes in: Dash's `searchIndex` table, or the Core Data tables
//! (`ZTOKEN`…) of docsets made by Apple's tools. [`page`] reads one page: from `Documents/`, or
//! from the archive at the offset `tarixIndex.db` gives, so a single page is read without
//! unpacking the archive. [`lookup`] puts it together: a symbol → its part of the page as a
//! [`Doc`](crate::normalize::Doc), through [`super::html`]. Nothing is run; files are only read.
//!
//! ## Libraries used and why
//! - `rusqlite` (MIT, bundled SQLite: public domain): the indexes are SQLite databases. They are
//!   opened read-only and `immutable`, so no lock file is needed on a Windows drive seen from WSL.
//! - `flate2` (already in the graph): inflates the archive from a page's offset.
//!
//! ## Rust concepts used here
//! - `?` on `rusqlite::Result` inside a closure that returns `Result`, mapped once to a message.

use std::io::Read;
use std::path::{Path, PathBuf};

use rusqlite::{Connection, OpenFlags};

use super::html;
use crate::normalize::{Ctx, Doc};

/// The largest page read, in bytes.
const MAX_PAGE: u64 = 16 << 20;

/// A docset found in the folder.
#[derive(Clone, Debug, PartialEq)]
pub struct Docset {
    /// The folder name without `.docset` (what commands use).
    pub name: String,
    /// The title from `Info.plist`.
    pub title: String,
    pub dir: PathBuf,
}

/// A name found in a docset's index.
#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub name: String,
    /// The index's type (`Function`, `func`, `cl`, `Method`…).
    pub kind: String,
    /// The page, relative to `Documents/`, with `#anchor` when there is one.
    pub path: String,
}

/// The docsets folder as this system sees it: a Windows path (`D:/…`) from WSL becomes `/mnt/d/…`.
pub fn folder(configured: &str) -> PathBuf {
    let host = edu_tools::platform::host();
    if matches!(host, edu_tools::platform::Host::Wsl { .. })
        && edu_tools::platform::is_windows_path(configured)
        && let Some(p) = edu_tools::platform::to_wsl(&configured.replace('\\', "/"))
    {
        return PathBuf::from(p);
    }
    PathBuf::from(configured)
}

/// The docsets in `dir`, by name.
pub fn list(dir: &Path) -> Result<Vec<Docset>, String> {
    let entries = std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let mut out: Vec<Docset> = entries
        .filter_map(Result::ok)
        .filter_map(|e| {
            let file = e.file_name().to_string_lossy().into_owned();
            let name = file.strip_suffix(".docset")?.to_string();
            let path = e.path();
            path.join("Contents/Resources/docSet.dsidx").is_file().then(|| {
                let plist = std::fs::read_to_string(path.join("Contents/Info.plist")).unwrap_or_default();
                let title = plist_value(&plist, "CFBundleName").unwrap_or_else(|| name.replace('_', " "));
                Docset { name, title, dir: path }
            })
        })
        .collect();
    out.sort_by_key(|d| d.name.to_lowercase());
    Ok(out)
}

/// The docset called `name` in `dir`.
pub fn find(dir: &Path, name: &str) -> Result<Docset, String> {
    list(dir)?.into_iter().find(|d| d.name.eq_ignore_ascii_case(name)).ok_or_else(|| format!("no docset `{name}` in {}", dir.display()))
}

/// `<key>name</key><string>value</string>` in a property list.
fn plist_value(plist: &str, key: &str) -> Option<String> {
    let at = plist.find(&format!("<key>{key}</key>"))?;
    let rest = &plist[at..];
    let start = rest.find("<string>")? + 8;
    let end = rest[start..].find("</string>")?;
    Some(rest[start..start + end].trim().to_string())
}

fn open(db: &Path) -> Result<Connection, String> {
    // `immutable=1`: read without locks (the file may sit on a Windows drive or a read-only disk).
    let uri = format!("file:{}?immutable=1", db.to_string_lossy().replace('?', "%3f").replace('#', "%23"));
    Connection::open_with_flags(uri, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI).map_err(|e| format!("{}: {e}", db.display()))
}

/// Names in `ds` containing `query` (case-insensitive): exact matches first, then lists naming it
/// (`printf, fprintf, …`), then the shortest.
pub fn search(ds: &Docset, query: &str, limit: usize) -> Result<Vec<Hit>, String> {
    let db = open(&ds.dir.join("Contents/Resources/docSet.dsidx"))?;
    let like = format!("%{}%", query.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_"));
    let dash =
        db.prepare("SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'searchIndex'").and_then(|mut s| s.exists([])).unwrap_or(false);
    let sql = if dash {
        "SELECT name, type, path FROM searchIndex WHERE name LIKE ?1 ESCAPE '\\'
         ORDER BY name = ?2 DESC, lower(name) = lower(?2) DESC,
           instr(',' || replace(lower(name), ' ', '') || ',', ',' || lower(?2) || ',') > 0 DESC, length(name), name LIMIT ?3"
    } else {
        "SELECT t.ZTOKENNAME, ty.ZTYPENAME, f.ZPATH || coalesce('#' || m.ZANCHOR, '')
         FROM ZTOKEN t JOIN ZTOKENMETAINFORMATION m ON t.ZMETAINFORMATION = m.Z_PK
         JOIN ZFILEPATH f ON m.ZFILE = f.Z_PK JOIN ZTOKENTYPE ty ON t.ZTOKENTYPE = ty.Z_PK
         WHERE t.ZTOKENNAME LIKE ?1 ESCAPE '\\'
         ORDER BY t.ZTOKENNAME = ?2 DESC, lower(t.ZTOKENNAME) = lower(?2) DESC,
           instr(',' || replace(lower(t.ZTOKENNAME), ' ', '') || ',', ',' || lower(?2) || ',') > 0 DESC, length(t.ZTOKENNAME), t.ZTOKENNAME LIMIT ?3"
    };
    let run = || -> rusqlite::Result<Vec<Hit>> {
        let mut stmt = db.prepare(sql)?;
        let rows = stmt.query_map(rusqlite::params![like, query, limit as i64], |r| {
            Ok(Hit { name: r.get(0)?, kind: r.get(1)?, path: clean_path(&r.get::<_, String>(2)?) })
        })?;
        rows.collect()
    };
    run().map_err(|e| format!("{}: {e}", ds.name))
}

/// Index paths may carry Dash's `<dash_entry_…>` markers and `%` escapes before the anchor.
fn clean_path(path: &str) -> String {
    let mut out = String::new();
    let mut rest = path;
    while let Some(at) = rest.find("<dash_entry_") {
        out.push_str(&rest[..at]);
        rest = rest[at..].find('>').map_or("", |e| &rest[at + e + 1..]);
    }
    out.push_str(rest);
    match out.split_once('#') {
        Some((file, anchor)) => format!("{}#{anchor}", html::percent_decode(file)),
        None => html::percent_decode(&out),
    }
}

/// The page at `path` (relative to `Documents/`, without its anchor).
pub fn page(ds: &Docset, path: &str) -> Result<String, String> {
    let file = path.split('#').next().unwrap_or(path);
    if file.split('/').any(|p| p == "..") {
        return Err(format!("`{file}` leaves the docset"));
    }
    let res = ds.dir.join("Contents/Resources");
    let direct = res.join("Documents").join(file);
    if direct.is_file() {
        let mut bytes = Vec::new();
        std::fs::File::open(&direct).and_then(|f| f.take(MAX_PAGE).read_to_end(&mut bytes)).map_err(|e| format!("{}: {e}", direct.display()))?;
        return Ok(String::from_utf8_lossy(&bytes).into_owned());
    }
    from_archive(&res, file)
}

/// A page packed in `tarix.tgz`: `tarixIndex.db` maps its path to "block offset blocks"; the gzip
/// stream can be inflated from `offset`, where the page's tar header starts.
fn from_archive(res: &Path, file: &str) -> Result<String, String> {
    let index = open(&res.join("tarixIndex.db"))?;
    let suffix = format!("%/Contents/Resources/Documents/{}", file.replace('%', "\\%").replace('_', "\\_"));
    let hash: String = index
        .query_row("SELECT hash FROM tarindex WHERE path LIKE ?1 ESCAPE '\\' LIMIT 1", [suffix], |r| r.get(0))
        .map_err(|_| format!("`{file}` is not in the docset"))?;
    let parts: Vec<u64> = hash.split_whitespace().filter_map(|p| p.parse().ok()).collect();
    let [_, offset, blocks] = parts[..] else { return Err(format!("unreadable index entry for `{file}`")) };
    let archive = res.join("tarix.tgz");
    let mut f = std::fs::File::open(&archive).map_err(|e| format!("{}: {e}", archive.display()))?;
    std::io::Seek::seek(&mut f, std::io::SeekFrom::Start(offset)).map_err(|e| format!("{}: {e}", archive.display()))?;
    let want = (blocks * 512).min(MAX_PAGE + 1024);
    let mut raw = Vec::new();
    flate2::read::DeflateDecoder::new(f).take(want).read_to_end(&mut raw).map_err(|e| format!("{}: {e}", archive.display()))?;
    // A tar header: the size is octal at bytes 124..136. GNU long names come as an extra entry.
    let mut at = 0;
    loop {
        let header = raw.get(at..at + 512).ok_or_else(|| format!("`{file}`: archive entry cut short"))?;
        let size_text: String = header[124..136].iter().map(|&b| b as char).filter(|c| c.is_digit(8)).collect();
        let size = usize::from_str_radix(&size_text, 8).map_err(|_| format!("`{file}`: unreadable archive entry"))?;
        if header[156] == b'L' {
            at += 512 + size.div_ceil(512) * 512;
            continue;
        }
        let body = raw.get(at + 512..at + 512 + size).ok_or_else(|| format!("`{file}`: archive entry cut short"))?;
        return Ok(String::from_utf8_lossy(body).into_owned());
    }
}

/// `symbol` looked up in `ds`: the first hit (exact name first), its page, its part of the page.
pub fn lookup(ds: &Docset, symbol: &str, ctx: &mut Ctx) -> Result<(Hit, Doc), String> {
    let hit = search(ds, symbol, 1)?.into_iter().next().ok_or_else(|| format!("`{symbol}` is not in the {} docset", ds.title))?;
    let text = page(ds, &hit.path)?;
    let anchor = hit.path.split_once('#').map(|(_, a)| a);
    Ok((hit.clone(), html::entry(&text, anchor, ctx)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dash_markers_and_escapes_are_removed_from_index_paths() {
        assert_eq!(
            clean_path("<dash_entry_name=vector><dash_entry_originalName=std%3A%3Avector>en.cppreference.com/cpp/container/vector.html"),
            "en.cppreference.com/cpp/container/vector.html"
        );
        assert_eq!(clean_path("doc/a%20b.html#//apple_ref/Function/x%5Fy"), "doc/a b.html#//apple_ref/Function/x%5Fy");
    }
}
