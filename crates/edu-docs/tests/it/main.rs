//! Behaviour of the documentation commands on the sample bundle and on broken bundles.

use deckcraft_engine::Session;
use serde_json::{Value, json};

fn session() -> Session {
    // Registration is process-wide; a second call reports the commands already known.
    let _ = edu_docs::register();
    Session::with_new()
}

fn sample() -> String {
    format!("{}/../../edu/examples/docs-sample", env!("CARGO_MANIFEST_DIR"))
}

fn ids(v: &Value, key: &str) -> Vec<String> {
    v[key].as_array().into_iter().flatten().filter_map(|e| e["id"].as_str().map(str::to_string)).collect()
}

#[test]
fn the_sample_bundle_browses_searches_and_excerpts() {
    let mut s = session();
    let top = s.execute("edu.docsOpen", &json!({"path": sample()})).unwrap();
    assert_eq!(ids(&top, "children"), ["lesson"]);
    let class = s.execute("edu.docsOpen", &json!({"path": sample(), "parent": "lesson.Stats"})).unwrap();
    assert_eq!(ids(&class, "children"), ["lesson.Stats.add", "lesson.Stats.mean"]);
    let found = s.execute("edu.docsSearch", &json!({"path": sample(), "query": "mean"})).unwrap();
    assert_eq!(ids(&found, "results").first().map(String::as_str), Some("lesson.mean"), "{found}");
    let page = s.execute("edu.docsPage", &json!({"path": sample(), "id": "lesson.mean", "sections": ["Brief", "Notes"]})).unwrap();
    let text = page["text"].as_str().unwrap();
    assert!(text.contains("## Brief") && text.contains("ZeroDivisionError") && !text.contains("## Examples"), "{text}");
    let links = page["links"].as_array().unwrap();
    assert!(links.iter().any(|l| l["id"] == "lesson.Stats.mean" && l["known"] == true));
    assert!(links.iter().any(|l| l["id"] == "lesson.median" && l["known"] == false), "unknown targets are reported, not followed");
    let short = s.execute("edu.docsPage", &json!({"path": sample(), "id": "lesson.mean", "max_lines": 4})).unwrap();
    assert!(short["cut"] == true && short["text"].as_str().unwrap().lines().count() == 4);
}

#[test]
fn broken_or_hostile_bundles_are_refused() {
    let mut s = session();
    let dir = std::env::temp_dir().join(format!("edu-docs-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.to_string_lossy().to_string();
    let open = |s: &mut Session, manifest: &str| {
        std::fs::write(dir.join("manifest.json"), manifest).unwrap();
        s.execute("edu.docsOpen", &json!({"path": path}))
    };
    assert!(open(&mut s, "not json").is_err());
    assert!(open(&mut s, r#"{"format": "other", "version": 1}"#).is_err());
    assert!(open(&mut s, r#"{"format": "edu-doc-bundle", "version": 2}"#).is_err());
    assert!(open(&mut s, r#"{"format": "edu-doc-bundle", "version": 1, "entries": [{"id": "a"}, {"id": "a"}]}"#).is_err(), "repeated id");
    let escape = r#"{"format": "edu-doc-bundle", "version": 1, "entries": [{"id": "a", "page": "../../etc/passwd"}]}"#;
    assert!(open(&mut s, escape).is_err(), "a page outside the bundle");
    assert!(open(&mut s, r#"{"format": "edu-doc-bundle", "version": 1, "entries": [{"id": "a", "page": "pages/missing.md"}]}"#).is_ok());
    assert!(s.execute("edu.docsPage", &json!({"path": path, "id": "a"})).is_err(), "a missing page is an error, not an empty page");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The tools override is process-wide: tests that set it take turns.
static TOOLS: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// The Python source with the system's `python3` as the env: a standard-library function comes
/// back as a normalised page; a missing name is an error that says why.
#[cfg(unix)]
#[test]
fn a_python_lookup_returns_a_normalised_page_and_explains_a_missing_name() {
    if std::process::Command::new("python3").arg("--version").output().is_err() {
        return; // no Python on this machine: nothing to check
    }
    let _turn = TOOLS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let tools = edu_tools::config::parse("[envs.sys]\npython = \"python3\"\n").unwrap();
    edu_tools::config::set_override(Some(tools));
    let mut s = session();
    let page = s.execute("edu.docsLookup", &json!({"source": "python", "env": "sys", "symbol": "textwrap.dedent"})).unwrap();
    let text = page["text"].as_str().unwrap();
    assert!(text.starts_with("# textwrap.dedent") && text.contains("## Signature") && text.contains("dedent(text)"), "{text}");
    let err = s.execute("edu.docsLookup", &json!({"source": "python", "env": "sys", "symbol": "textwrap.no_such_name"})).unwrap_err();
    assert!(err.to_string().contains("no_such_name"), "{err}");
    edu_tools::config::set_override(None);
}

/// A docset made here: `Documents/` pages for one, a tarix archive for the other.
#[cfg(not(target_arch = "wasm32"))]
fn make_docset(root: &std::path::Path, name: &str, packed: bool) {
    use std::io::Write;
    let res = root.join(format!("{name}.docset/Contents/Resources"));
    std::fs::create_dir_all(&res).unwrap();
    std::fs::write(
        root.join(format!("{name}.docset/Contents/Info.plist")),
        format!("<plist><dict><key>CFBundleName</key><string>{name} Docs</string></dict></plist>"),
    )
    .unwrap();
    let page = r##"<html><body><dl class="py function"><a class="dashAnchor" name="//apple_ref/Function/lib.twice"></a><dt id="lib.twice">lib.twice(x)</dt>
<dd><p>Doubles a number.</p><dl class="field-list"><dt>Parameters:</dt><dd><p><strong>x</strong> (<em>int</em>) – The number.</p></dd></dl></dd></dl></body></html>"##;
    let db = rusqlite::Connection::open(res.join("docSet.dsidx")).unwrap();
    db.execute_batch("CREATE TABLE searchIndex(id INTEGER PRIMARY KEY, name TEXT, type TEXT, path TEXT);").unwrap();
    db.execute("INSERT INTO searchIndex(name, type, path) VALUES ('lib.twice', 'Function', 'api/lib.html#//apple_ref/Function/lib.twice')", [])
        .unwrap();
    if !packed {
        std::fs::create_dir_all(res.join("Documents/api")).unwrap();
        std::fs::write(res.join("Documents/api/lib.html"), page).unwrap();
        return;
    }
    // A tar entry, raw-deflated after some unrelated bytes; the index points at its offset.
    let path = format!("{name}.docset/Contents/Resources/Documents/api/lib.html");
    let mut header = [0u8; 512];
    header[..path.len()].copy_from_slice(path.as_bytes());
    let size = format!("{:011o}\0", page.len());
    header[124..136].copy_from_slice(size.as_bytes());
    header[156] = b'0';
    let mut entry = header.to_vec();
    entry.extend(page.as_bytes());
    entry.resize(entry.len().div_ceil(512) * 512, 0);
    let mut enc = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
    enc.write_all(&entry).unwrap();
    let prefix = b"unrelated bytes before the entry";
    let mut archive = prefix.to_vec();
    archive.extend(enc.finish().unwrap());
    std::fs::write(res.join("tarix.tgz"), archive).unwrap();
    let ix = rusqlite::Connection::open(res.join("tarixIndex.db")).unwrap();
    ix.execute_batch("CREATE TABLE tarindex(path TEXT PRIMARY KEY COLLATE NOCASE, hash TEXT);").unwrap();
    ix.execute("INSERT INTO tarindex VALUES (?1, ?2)", rusqlite::params![path, format!("0 {} {}", prefix.len(), entry.len() / 512)]).unwrap();
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn docsets_list_search_and_look_up_pages_loose_or_packed() {
    let root = std::env::temp_dir().join(format!("edu-docsets-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    make_docset(&root, "Loose", false);
    make_docset(&root, "Packed", true);
    let _turn = TOOLS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let tools = edu_tools::config::parse(&format!("[docs]\ndocsets = {:?}\n", root.to_string_lossy())).unwrap();
    edu_tools::config::set_override(Some(tools));
    let mut s = session();
    let list = s.execute("edu.docsets", &json!({})).unwrap();
    assert_eq!(
        list["docsets"].as_array().map(|a| a.iter().map(|d| d["title"].as_str().unwrap_or("")).collect::<Vec<_>>()),
        Some(vec!["Loose Docs", "Packed Docs"])
    );
    let hits = s.execute("edu.docsetSearch", &json!({"docset": "Packed", "query": "twi"})).unwrap();
    assert_eq!(hits["results"][0]["name"], "lib.twice");
    for docset in ["Loose", "Packed"] {
        let page = s.execute("edu.docsLookup", &json!({"source": "docset", "docset": docset, "symbol": "lib.twice"})).unwrap();
        let text = page["text"].as_str().unwrap();
        assert!(
            text.contains("lib.twice(x)") && text.contains("Doubles a number.") && text.contains("- **x** (*int*) — The number."),
            "{docset}: {text}"
        );
    }
    assert!(s.execute("edu.docsLookup", &json!({"source": "docset", "docset": "Loose", "symbol": "nothing"})).is_err());
    edu_tools::config::set_override(None);
    let _ = std::fs::remove_dir_all(&root);
}

/// A `[docs.providers]` command (`cat` standing in for `man`) gives a sectioned page; a symbol
/// that looks like an option never reaches it.
#[cfg(unix)]
#[test]
fn a_documentation_command_page_is_sectioned_and_option_like_symbols_are_refused() {
    let _turn = TOOLS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = std::env::temp_dir().join(format!("edu-docs-cmd-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("tool.1"),
        "TOOL(1)            User Commands            TOOL(1)\n\nNAME\n       tool - does things\n\nSYNOPSIS\n       tool [-v] FILE\n\nOPTIONS\n       -v, --verbose\n              say more\n",
    )
    .unwrap();
    let toml = format!("[docs.providers.fake]\ncmd = \"cat\"\nargs = [\"{{symbol}}.1\"]\ncwd = {:?}\n", dir.to_string_lossy());
    edu_tools::config::set_override(Some(edu_tools::config::parse(&toml).unwrap()));
    let mut s = session();
    let page = s.execute("edu.docsLookup", &json!({"source": "command", "provider": "fake", "symbol": "tool"})).unwrap();
    assert_eq!(page["sections"], json!(["Signature", "Brief", "Parameters"]), "{page}");
    assert!(page["text"].as_str().unwrap().contains("**-v, --verbose** — say more"));
    assert!(s.execute("edu.docsLookup", &json!({"source": "command", "provider": "fake", "symbol": "--help"})).is_err());
    edu_tools::config::set_override(None);
    let _ = std::fs::remove_dir_all(&dir);
}
