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

/// The Python source with the system's `python3` as the env: a standard-library function comes
/// back as a normalised page; a missing name is an error that says why.
#[cfg(unix)]
#[test]
fn a_python_lookup_returns_a_normalised_page_and_explains_a_missing_name() {
    if std::process::Command::new("python3").arg("--version").output().is_err() {
        return; // no Python on this machine: nothing to check
    }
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
