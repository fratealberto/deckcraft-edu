//! Integration tests of `edu-library`: a course folder of saved presentations driven through the
//! library's commands.

use std::sync::Once;

use deckcraft_engine::Session;
use serde_json::json;

fn session() -> Session {
    static REGISTER: Once = Once::new();
    REGISTER.call_once(|| edu_library::register().expect("registered before the registry is built"));
    Session::new()
}

/// A presentation saved at `path` whose slides have `titles`.
fn deck(path: &std::path::Path, titles: &[&str]) {
    let mut s = session();
    s.execute("file.new", &json!({})).unwrap();
    for t in titles {
        s.execute("slide.new", &json!({"layout": "titleOnly", "title": t})).unwrap();
    }
    s.execute("slide.delete", &json!({"index": 0})).unwrap();
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    s.execute("file.saveAs", &json!({"path": path.to_string_lossy()})).unwrap();
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_course_folder_is_listed_searched_and_any_slide_of_it_opened() {
    let base = std::env::temp_dir().join(format!("edu-library-it-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let root = base.join("course");
    edu_tools::config::set_user_path(Some(base.join("config/tools.toml")));
    deck(&root.join("Ch1/1.2.Intro.deckcraft"), &["Intro", "Goals"]);
    deck(&root.join("Ch1/1.10.Later.deckcraft"), &["Later", "Homogeneous coordinates", "End"]);
    let mut s = session();
    assert!(s.execute("edu.librarySearch", &json!({"query": "x"})).is_err(), "no library yet");
    let open = s.execute("edu.libraryOpen", &json!({"root": root.to_string_lossy()})).unwrap();
    let paths: Vec<&str> = open["decks"].as_array().unwrap().iter().map(|d| d["path"].as_str().unwrap()).collect();
    assert_eq!(paths, ["Ch1/1.2.Intro.deckcraft", "Ch1/1.10.Later.deckcraft"], "lesson order");
    // Remembered: a new session finds the same library.
    let mut again = session();
    assert_eq!(again.execute("edu.libraryOpen", &json!({})).unwrap()["decks"], open["decks"]);
    let found = s.execute("edu.librarySearch", &json!({"query": "HOMOGENEOUS coord"})).unwrap();
    let hit = &found["hits"][0];
    assert_eq!((hit["path"].as_str(), hit["slide"].as_u64()), (Some("Ch1/1.10.Later.deckcraft"), Some(1)), "{found}");
    let contents = s.execute("edu.libraryContents", &json!({"path": "Ch1/1.10.Later.deckcraft"})).unwrap();
    let titles: Vec<&str> =
        contents["chapters"].as_array().unwrap().iter().flat_map(|c| c["slides"].as_array().unwrap()).map(|x| x["title"].as_str().unwrap()).collect();
    assert_eq!(titles, ["Later", "Homogeneous coordinates", "End"]);
    let went = s.execute("edu.libraryGoTo", &json!({"path": "Ch1/1.10.Later.deckcraft", "slide": 2})).unwrap();
    assert_eq!(went["slide"], json!(2));
    assert_eq!(s.doc().unwrap().current_slide().map(|x| x.title()), Some("End".to_string()));
    for path in ["../course/Ch1/1.2.Intro.deckcraft", "Ch1/none.deckcraft"] {
        assert!(s.execute("edu.libraryGoTo", &json!({"path": path})).is_err(), "{path}");
    }
    // The library as one book: a chapter per lesson, in the library's order.
    let page = base.join("book.html");
    let r = s.execute("edu.exportLibraryBook", &json!({"path": page.to_string_lossy(), "folder": "Ch1"})).unwrap();
    assert_eq!(r["lessons"], 2, "{r}");
    let html = std::fs::read_to_string(&page).unwrap();
    let at = |t: &str| html.find(t).unwrap_or_else(|| panic!("{t} not in the page"));
    assert!(at(">1 1.2.Intro<") < at(">2 1.10.Later<"), "a numbered chapter per lesson, in order");
    assert!(at(">2 1.10.Later<") < at(">2.2 Homogeneous coordinates<"), "slides are sections of their lesson's chapter");
    assert!(s.execute("edu.exportLibraryBook", &json!({"path": page.to_string_lossy(), "folder": "../x"})).is_err());
    edu_tools::config::set_user_path(None);
    let _ = std::fs::remove_dir_all(&base);
}
