//! Integration tests of `edu-console`: runs driven through the engine, with `sh` as the runner
//! (Unix only), as `deckcraft-cli run` and MCP `run_command` drive them.
#![cfg(unix)]

use std::sync::Once;

use deckcraft_engine::{Session, sample};
use edu_console::kind::{self, ConsoleData};
use edu_core::element;
use serde_json::{Value, json};

fn session() -> Session {
    static REGISTER: Once = Once::new();
    REGISTER.call_once(|| {
        edu_code::register().expect("code");
        edu_console::register().expect("console");
        let tools =
            edu_tools::config::parse("[runners.sh]\ncmd = \"sh\"\nargs = [\"{file}\"]\nextensions = [\"sh\"]\nstdin = true\ntimeout_s = 20\nrepl = [\"-i\"]\nrepl_init = [\"X=41\"]\n[runners.tagged]\ncmd = \"sh\"\nargs = [\"-c\", \"echo tagged\"]\n[runners.figsh]\ncmd = \"sh\"\nargs = [\"{file}\"]\nfigures = true\n")
                .unwrap();
        edu_tools::config::set_override(Some(tools));
    });
    let mut s = Session::new();
    sample::open_sample(&mut s).expect("sample");
    s
}

fn console(s: &Session, id: &Value) -> ConsoleData {
    let id = id.as_u64().unwrap() as u32;
    let shape = s.doc().unwrap().current_slide().unwrap().shapes.iter().find(|x| x.id.0 == id).cloned().expect("console on the slide");
    let e = element::read(&shape).unwrap().expect("an Edu element");
    assert_eq!(e.kind, kind::KIND);
    serde_json::from_value(e.data).unwrap()
}

fn block(s: &mut Session, text: &str) -> Value {
    s.execute("edu.insertCode", &json!({"text": text, "language": "sh", "rect": [40, 40, 400, 120]})).unwrap()["id"].clone()
}

#[test]
fn a_waited_run_creates_the_console_with_the_output_in_one_undo_step() {
    let mut s = session();
    let id = block(&mut s, "echo hello\necho oops >&2\nexit 2\n");
    let shapes = s.doc().unwrap().current_slide().unwrap().shapes.len();
    let r = s.execute("edu.run", &json!({"id": id, "wait": 10})).unwrap();
    assert_eq!(r["state"], "exited");
    let data = console(&s, &r["console"]);
    assert_eq!(data.source as u64, id.as_u64().unwrap());
    assert!(data.output.iter().any(|l| l.stream == "out" && l.text == "hello"), "{:?}", data.output);
    assert!(data.output.iter().any(|l| l.stream == "err" && l.text == "oops"));
    assert!(data.status.contains("exit 2"), "{}", data.status);
    // Below the block, on the slide.
    let c = s.doc().unwrap().current_slide().unwrap().shapes.iter().find(|x| x.id.0 as u64 == r["console"].as_u64().unwrap()).unwrap().xfrm.unwrap();
    assert!(c.y >= 160.0 && c.y + c.h <= s.doc().unwrap().doc.slide_size.height);
    s.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(s.doc().unwrap().current_slide().unwrap().shapes.len(), shapes);
}

#[test]
fn a_second_run_reuses_the_console_and_a_live_run_can_be_fed_and_stopped() {
    let mut s = session();
    let id = block(&mut s, "read name\necho hi $name\nsleep 30\n");
    let first = s.execute("edu.run", &json!({"id": id})).unwrap();
    let console_id = first["console"].clone();
    assert!(s.execute("edu.run", &json!({"id": id})).is_err(), "already running");
    s.execute("edu.sendInput", &json!({"id": console_id, "text": "Ada"})).unwrap();
    let until = std::time::Instant::now() + std::time::Duration::from_secs(10);
    loop {
        let out = s.execute("edu.runOutput", &json!({"id": console_id})).unwrap();
        if out["lines"].as_array().unwrap().iter().any(|l| l["t"] == "hi Ada") {
            break;
        }
        assert!(std::time::Instant::now() < until, "{out}");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert_eq!(s.execute("edu.stopRun", &json!({"id": console_id})).unwrap()["stopped"], true);
    let run = first["run"].as_u64().unwrap();
    edu_tools::run::wait(run, std::time::Duration::from_secs(10));
    let stored = s.execute("edu.runOutput", &json!({"id": console_id, "store": true})).unwrap();
    assert_eq!(stored["state"], "stopped");
    assert!(console(&s, &console_id).status.contains("stopped"));
    // Running the console runs its block again, in the same console.
    let again = s.execute("edu.run", &json!({"id": console_id, "wait": 0.01})).unwrap();
    assert_eq!(again["console"], console_id);
    s.execute("edu.stopRun", &json!({"id": console_id})).unwrap();
}

#[test]
fn the_blocks_runner_wins_over_its_consoles_and_the_language() {
    let mut s = session();
    let id = block(&mut s, "echo plain\n");
    let first = s.execute("edu.run", &json!({"id": id, "wait": 10})).unwrap();
    assert_eq!(first["runner"], "sh", "chosen by the language");
    // The console now remembers `sh`; the block's own choice must still win (UX2).
    s.execute("edu.updateCode", &json!({"id": id, "runner": "tagged"})).unwrap();
    let second = s.execute("edu.run", &json!({"id": id, "wait": 10})).unwrap();
    assert_eq!(second["runner"], "tagged");
    assert!(console(&s, &second["console"]).output.iter().any(|l| l.text == "tagged"));
}

#[test]
fn code_without_a_runner_is_refused_with_a_hint() {
    let mut s = session();
    let id = s.execute("edu.insertCode", &json!({"text": "print(1)", "language": "python"})).unwrap()["id"].clone();
    let e = s.execute("edu.run", &json!({"id": id})).unwrap_err().to_string();
    assert!(e.contains("no runner") && e.contains("py"), "{e}");
    assert!(s.execute("edu.run", &json!({"id": 999_999})).is_err());
}

#[test]
fn a_launch_button_restarts_its_single_program_and_stops_it() {
    let mut s = session();
    let dir = std::env::temp_dir().join(format!("edu-launch-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("demo.sh");
    std::fs::write(&file, "echo started in $(pwd) $1\nsleep 30\n").unwrap();
    let id = s.execute("edu.insertLaunch", &json!({"file": file, "label": "Demo", "args": ["one"]})).unwrap()["id"].clone();
    let shape = s.doc().unwrap().current_slide().unwrap().shapes.iter().find(|x| x.id.0 as u64 == id.as_u64().unwrap()).cloned().unwrap();
    assert!(shape.click.is_some(), "a click on it in the show must not advance the slide");
    let first = s.execute("edu.launch", &json!({"id": id})).unwrap()["run"].as_u64().unwrap();
    let second = s.execute("edu.launch", &json!({"id": id})).unwrap()["run"].as_u64().unwrap();
    assert_ne!(first, second);
    assert!(edu_tools::run::snapshot(first).unwrap().state.finished(), "single instance: the first one stopped");
    let until = std::time::Instant::now() + std::time::Duration::from_secs(10);
    loop {
        let st = s.execute("edu.launchStatus", &json!({"id": id})).unwrap();
        assert_eq!(st["running"], true);
        let text = st["lines"].as_array().unwrap().iter().filter_map(|l| l["t"].as_str()).collect::<Vec<_>>().join("\n");
        if text.contains("started in") {
            assert!(text.contains(dir.to_str().unwrap()) && text.ends_with("one"), "{text}");
            break;
        }
        assert!(std::time::Instant::now() < until, "{st}");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert_eq!(s.execute("edu.stopLaunch", &json!({"id": id})).unwrap()["stopped"], true);
    edu_tools::run::wait(second, std::time::Duration::from_secs(10));
    assert_eq!(s.execute("edu.launchStatus", &json!({"id": id})).unwrap()["running"], false);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_launched_program_reads_the_consoles_input_unless_the_button_has_none() {
    let mut s = session();
    let dir = std::env::temp_dir().join(format!("edu-launch-input-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("ask.sh");
    std::fs::write(&file, "printf 'name? '\nread name\necho hello $name\n").unwrap();
    let id = s.execute("edu.insertLaunch", &json!({"file": file})).unwrap()["id"].clone();
    let run = s.execute("edu.launch", &json!({"id": id})).unwrap()["run"].as_u64().unwrap();
    s.execute("edu.launchInput", &json!({"id": id, "text": "Ada"})).unwrap();
    let done = edu_tools::run::wait(run, std::time::Duration::from_secs(10)).unwrap();
    let text: Vec<&str> = done.lines.iter().map(|(_, t)| t.as_str()).collect();
    assert!(text.iter().any(|t| t.contains("hello Ada")), "{text:?}");
    s.execute("edu.updateLaunch", &json!({"id": id, "console": "none"})).unwrap();
    let run = s.execute("edu.launch", &json!({"id": id})).unwrap()["run"].as_u64().unwrap();
    assert!(s.execute("edu.launchInput", &json!({"id": id, "text": "Ada"})).is_err(), "no console, no input");
    let done = edu_tools::run::wait(run, std::time::Duration::from_secs(10)).unwrap();
    assert!(done.state.finished() && !done.lines.iter().any(|(_, t)| t.contains("hello Ada")));
    assert!(s.execute("edu.updateLaunch", &json!({"id": id, "console": "maybe"})).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_tools_commands_change_one_entry_keep_comments_and_test_it() {
    let _one = USER_FILE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut s = session();
    let dir = std::env::temp_dir().join(format!("edu-tools-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("tools.toml");
    std::fs::write(&path, "# my tools\nversion = 1\n\n# kept\n[runners.other]\ncmd = \"node\"\n").unwrap();
    edu_tools::config::set_user_path(Some(path.clone()));
    let env = json!({"label": "Echo", "python": "echo"});
    s.execute("edu.setTool", &json!({"section": "envs", "name": "e1", "entry": env})).unwrap();
    assert!(s.execute("edu.setTool", &json!({"section": "envs", "name": "bad", "entry": {"python": 3}})).is_err(), "a wrong field type is refused");
    let listed = s.execute("edu.tools", &json!({})).unwrap();
    assert_eq!(listed["envs"]["e1"]["python"], "echo");
    assert!(listed["runners"]["other"].is_object());
    let tested = s.execute("edu.testTool", &json!({"section": "envs", "name": "e1"})).unwrap();
    assert_eq!(tested["ok"], true, "{tested}");
    assert!(tested["command"] == "echo --version" && !tested["lines"].as_array().unwrap().is_empty(), "{tested}");
    s.execute("edu.setTool", &json!({"section": "envs", "name": "e2", "rename_from": "e1", "entry": env})).unwrap();
    assert_eq!(s.execute("edu.removeTool", &json!({"section": "envs", "name": "e2"})).unwrap()["removed"], true);
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("# kept") && text.contains("[runners.other]") && !text.contains("e1") && !text.contains("e2"), "{text}");
    edu_tools::config::set_user_path(None);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_renderer_is_saved_as_its_own_table_and_its_test_draws_or_says_why_not() {
    let _one = USER_FILE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut s = session();
    let dir = std::env::temp_dir().join(format!("edu-renderers-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("tools.toml");
    std::fs::write(&path, "version = 1\n# my runner\n[runners.py]\ncmd = \"python3\"\n").unwrap();
    edu_tools::config::set_user_path(Some(path.clone()));
    // A "renderer" that echoes an SVG for any input, and one that always fails.
    let good = json!({"label": "Echo", "cmd": "sh", "args": ["-c", "cat >/dev/null; printf '<svg xmlns=\"http://www.w3.org/2000/svg\"/>'"], "options": {"theme": "dark"}});
    s.execute("edu.setTool", &json!({"section": "renderers", "name": "echo", "entry": good})).unwrap();
    s.execute("edu.setTool", &json!({"section": "renderers", "name": "broken", "entry": {"cmd": "false"}})).unwrap();
    let listed = s.execute("edu.tools", &json!({})).unwrap();
    assert_eq!(listed["renderers"]["echo"]["options"]["theme"], "dark", "{listed}");
    assert_eq!(s.execute("edu.testTool", &json!({"section": "renderers", "name": "echo"})).unwrap()["ok"], true);
    let failed = s.execute("edu.testTool", &json!({"section": "renderers", "name": "broken"})).unwrap();
    assert!(failed["ok"] == false && !failed["status"].as_str().unwrap().is_empty(), "{failed}");
    assert_eq!(s.execute("edu.removeTool", &json!({"section": "renderers", "name": "broken"})).unwrap()["removed"], true);
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("# my runner") && text.contains("[renderers.echo]") && !text.contains("broken"), "{text}");
    edu_tools::config::set_user_path(None);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Tests that point `tools.toml` somewhere else run one at a time (the path is process-wide).
static USER_FILE: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[test]
fn a_deck_carries_the_tools_it_uses_and_imports_them_only_when_confirmed() {
    let _one = USER_FILE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut s = session();
    let dir = std::env::temp_dir().join(format!("edu-deck-tools-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (author, student) = (dir.join("author.toml"), dir.join("student.toml"));
    std::fs::write(
        &author,
        "[envs.e]\npython = \"python3\"\n[runners.r]\ncmd = \"{python}\"\nargs = [\"{file}\"]\ndefault_env = \"e\"\n[runners.unused]\ncmd = \"x\"\n",
    )
    .unwrap();
    std::fs::write(&student, "# mine\n").unwrap();
    edu_tools::config::set_user_path(Some(author));
    s.execute("edu.insertLaunch", &json!({"file": "/tmp/x.py", "runner": "r"})).unwrap();
    let embedded = s.execute("edu.embedTools", &json!({})).unwrap();
    assert_eq!(embedded["runners"], json!(["r"]));
    assert_eq!(embedded["envs"], json!(["e"]), "the runner's default environment comes along");
    let states = |s: &mut Session| {
        s.execute("edu.deckTools", &json!({})).unwrap()["entries"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["state"].as_str().unwrap().to_string())
            .collect::<Vec<_>>()
    };
    assert_eq!(states(&mut s), ["same", "same"]);
    edu_tools::config::set_user_path(Some(student.clone()));
    assert_eq!(states(&mut s), ["missing", "missing"]);
    let all = json!([{"section": "runners", "name": "r"}, {"section": "envs", "name": "e"}]);
    assert!(s.execute("edu.importTools", &json!({"entries": all})).is_err(), "no import without confirmation");
    assert_eq!(std::fs::read_to_string(&student).unwrap(), "# mine\n");
    s.execute("edu.importTools", &json!({"entries": all, "confirm": true})).unwrap();
    assert_eq!(states(&mut s), ["same", "same"]);
    let text = std::fs::read_to_string(&student).unwrap();
    assert!(text.contains("# mine"), "{text}");
    edu_tools::config::set_user_path(None);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn deck_tools_run_without_a_user_entry_only_once_trusted_and_a_changed_copy_asks_again() {
    let _one = USER_FILE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut s = session();
    let dir = std::env::temp_dir().join(format!("edu-deck-trust-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (author, student, script) = (dir.join("author.toml"), dir.join("student.toml"), dir.join("demo.dsh"));
    std::fs::write(&script, "echo from the deck\n").unwrap();
    let runner = |args: &str| format!("[runners.deck-sh]\ncmd = \"sh\"\nargs = [{args}\"{{file}}\"]\nextensions = [\"dsh\"]\n");
    std::fs::write(&author, runner("")).unwrap();
    std::fs::write(&student, "# mine\n").unwrap();
    edu_tools::config::set_user_path(Some(author.clone()));
    let id = s.execute("edu.insertLaunch", &json!({"file": script, "runner": "deck-sh"})).unwrap()["id"].clone();
    s.execute("edu.embedTools", &json!({})).unwrap();
    edu_tools::config::set_user_path(Some(student.clone()));
    let refused = s.execute("edu.launch", &json!({"id": id})).unwrap_err().to_string();
    assert!(refused.contains("deck-sh") && refused.contains("edu.trustDeckTools"), "{refused}");
    assert!(s.execute("edu.trustDeckTools", &json!({})).is_err(), "no use without confirmation");
    assert_eq!(s.execute("edu.trustDeckTools", &json!({"confirm": true})).unwrap()["trusted"], json!(["deck-sh"]));
    let run = s.execute("edu.launch", &json!({"id": id})).unwrap()["run"].as_u64().unwrap();
    let done = edu_tools::run::wait(run, std::time::Duration::from_secs(10)).unwrap();
    assert!(done.lines.iter().any(|(_, t)| t == "from the deck"), "{:?}", done.lines);
    assert_eq!(std::fs::read_to_string(&student).unwrap(), "# mine\n", "using the deck's tools writes nothing");
    // A different copy is not covered by the earlier confirmation.
    std::fs::write(&author, runner("\"-e\", ")).unwrap();
    edu_tools::config::set_user_path(Some(author));
    s.execute("edu.embedTools", &json!({})).unwrap();
    edu_tools::config::set_user_path(Some(student.clone()));
    assert!(s.execute("edu.launch", &json!({"id": id})).is_err(), "the changed copy needs a new confirmation");
    s.execute("edu.trustDeckTools", &json!({"confirm": true, "copy": true})).unwrap();
    let text = std::fs::read_to_string(&student).unwrap();
    assert!(text.contains("# mine") && text.contains("deck-sh"), "{text}");
    edu_tools::config::set_user_path(None);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn enabled_deck_tools_are_remembered_for_the_same_copy_until_forgotten_or_remembering_is_off() {
    let _one = USER_FILE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = std::env::temp_dir().join(format!("edu-deck-remember-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (author, student) = (dir.join("author.toml"), dir.join("student.toml"));
    std::fs::write(&author, "[runners.rem-sh]\ncmd = \"sh\"\nargs = [\"{file}\"]\n").unwrap();
    std::fs::write(&student, "# mine\n").unwrap();
    // A presentation carrying the author's tool, opened by the student (a new document each time).
    let open = || {
        let mut s = session();
        edu_tools::config::set_user_path(Some(author.clone()));
        s.execute("edu.insertLaunch", &json!({"file": "/tmp/x.sh", "runner": "rem-sh"})).unwrap();
        s.execute("edu.embedTools", &json!({})).unwrap();
        edu_tools::config::set_user_path(Some(student.clone()));
        s
    };
    let pending = |s: &Session| edu_console::deck_tools::pending(s.doc().unwrap().uid, &s.doc().unwrap().doc).len();
    let mut s = open();
    assert_eq!(pending(&s), 1);
    let again = s.execute("edu.embedTools", &json!({})).unwrap();
    assert_eq!(again["kept"], json!(["rem-sh"]), "embedding without the tool keeps the deck's entry");
    assert_eq!(pending(&s), 1);
    s.execute("edu.trustDeckTools", &json!({"confirm": true})).unwrap();
    assert_eq!(pending(&open()), 0, "the same copy is trusted at the next open");
    edu_tools::config::set_user_path(Some(dir.join("empty.toml")));
    s.execute("edu.embedTools", &json!({})).unwrap();
    edu_tools::config::set_user_path(Some(student.clone()));
    assert_eq!(pending(&s), 0, "embedding again with the same entries keeps the trust");
    assert_eq!(std::fs::read_to_string(&student).unwrap(), "# mine\n", "enabling writes nothing to tools.toml");
    let forgot = s.execute("edu.trustSettings", &json!({"forget": true})).unwrap();
    assert!(forgot["forgotten"].as_u64().unwrap() > 0);
    assert_eq!(pending(&s), 1, "forgetting asks again, also for the open presentation");
    s.execute("edu.trustSettings", &json!({"remember": false})).unwrap();
    s.execute("edu.trustDeckTools", &json!({"confirm": true})).unwrap();
    assert_eq!(pending(&s), 0, "enabled for this presentation");
    assert_eq!(pending(&open()), 1, "not remembered with remembering off");
    s.execute("edu.trustSettings", &json!({"remember": true})).unwrap();
    edu_tools::config::set_user_path(None);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn another_tools_file_goes_into_the_deck_only_after_its_commands_are_shown() {
    let _one = USER_FILE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut s = session();
    let dir = std::env::temp_dir().join(format!("edu-deck-from-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (course, student, script) = (dir.join("course.toml"), dir.join("student.toml"), dir.join("demo.csh"));
    std::fs::write(&course, "[runners.course-sh]\ncmd = \"sh\"\nargs = [\"{file}\"]\nextensions = [\"csh\"]\n").unwrap();
    std::fs::write(&student, "# mine\n").unwrap();
    std::fs::write(&script, "echo from the course\n").unwrap();
    edu_tools::config::set_user_path(Some(student.clone()));
    let id = s.execute("edu.insertLaunch", &json!({"file": script, "runner": "course-sh"})).unwrap()["id"].clone();
    let deck = |s: &mut Session| s.execute("edu.deckTools", &json!({})).unwrap()["entries"].as_array().unwrap().len();
    let shown = s.execute("edu.embedToolsFrom", &json!({"path": course})).unwrap();
    assert!(shown["entries"][0]["command"].as_str().unwrap().starts_with("sh"), "{shown}");
    assert_eq!(deck(&mut s), 0, "listing writes nothing");
    s.execute("edu.embedToolsFrom", &json!({"path": course, "confirm": true})).unwrap();
    assert_eq!(deck(&mut s), 1);
    let run = s.execute("edu.launch", &json!({"id": id})).unwrap()["run"].as_u64().unwrap();
    let done = edu_tools::run::wait(run, std::time::Duration::from_secs(10)).unwrap();
    assert!(done.lines.iter().any(|(_, t)| t == "from the course"), "{:?}", done.lines);
    assert_eq!(std::fs::read_to_string(&student).unwrap(), "# mine\n", "the user's file is untouched");
    s.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(deck(&mut s), 0, "one undo takes the copy out");
    edu_tools::config::set_user_path(None);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_launch_button_runs_its_code_block_with_the_blocks_runner() {
    let mut s = session();
    let lines = |s: &mut Session, id: &Value| {
        let run = s.execute("edu.launch", &json!({"id": id})).unwrap()["run"].as_u64().unwrap();
        edu_tools::run::wait(run, std::time::Duration::from_secs(10)).unwrap().lines.into_iter().map(|(_, t)| t).collect::<Vec<_>>()
    };
    let code = block(&mut s, "echo from the block");
    let button = s.execute("edu.insertLaunch", &json!({"block": code})).unwrap()["id"].clone();
    assert!(lines(&mut s, &button).iter().any(|t| t == "from the block"));
    s.execute("edu.updateCode", &json!({"id": code, "runner": "tagged"})).unwrap();
    assert!(lines(&mut s, &button).iter().any(|t| t == "tagged"), "the block's runner is used");
}

#[test]
fn a_failed_run_keeps_the_error_line_while_the_code_is_unchanged() {
    let mut s = session();
    let id = block(&mut s, "echo ok\nnosuchcommand-edu\nexit 3\n");
    let r = s.execute("edu.run", &json!({"id": id, "wait": 10})).unwrap();
    let data = console(&s, &r["console"]);
    assert_eq!(data.error_line, Some(2), "{:?} {}", data.output, data.status);
    assert!(data.code_hash.is_some());
    let fixed = block(&mut s, "echo ok\n");
    let r = s.execute("edu.run", &json!({"id": fixed, "wait": 10})).unwrap();
    assert_eq!(console(&s, &r["console"]).error_line, None, "a run that works marks no line");
}

#[test]
fn the_interactive_console_types_its_start_lines_then_ours() {
    let mut s = session();
    s.execute("edu.replStart", &json!({"runner": "sh"})).unwrap();
    s.execute("edu.replSend", &json!({"text": "echo answer $((X+1))"})).unwrap();
    let until = std::time::Instant::now() + std::time::Duration::from_secs(10);
    loop {
        let out = s.execute("edu.replOutput", &json!({})).unwrap();
        if out["lines"].as_array().unwrap().iter().any(|l| l["s"] == "out" && l["t"].as_str().unwrap_or_default().contains("answer 42")) {
            break;
        }
        assert!(std::time::Instant::now() < until, "{out}");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert_eq!(s.execute("edu.replStop", &json!({})).unwrap()["stopped"], true);
    assert!(s.execute("edu.replSend", &json!({"text": "x"})).is_err(), "nothing to type into once stopped");
}

/// A 4×1 PNG, written by the "program" of the figures test.
const PNG_B64: &str = "iVBORw0KGgoAAAANSUhEUgAAAAQAAAABCAIAAAB2XpiaAAAADUlEQVR4nGP4z8AARwAd7wP95hFmHQAAAABJRU5ErkJggg==";

fn shapes_of(s: &Session) -> Vec<deckcraft_engine::model::Shape> {
    s.doc().unwrap().current_slide().unwrap().shapes.clone()
}

#[test]
fn a_figure_the_run_writes_goes_beside_its_block_and_the_next_run_replaces_it() {
    let mut s = session();
    let script = format!("echo {PNG_B64} | base64 -d > \"$EDU_FIGURES/figure-001.png\"\n");
    let id = block(&mut s, &script);
    let first = s.execute("edu.run", &json!({"id": id, "runner": "figsh", "wait": 10})).unwrap();
    let fig = first["figure"].as_u64().expect("a figure on the slide");
    let picture = shapes_of(&s).into_iter().find(|x| u64::from(x.id.0) == fig).unwrap();
    assert_eq!(element::figure_of(&picture).map(u64::from), id.as_u64());
    assert!(picture.name.starts_with("fig#"));
    let (b, f) = (shapes_of(&s).iter().find(|x| Some(u64::from(x.id.0)) == id.as_u64()).unwrap().xfrm.unwrap(), picture.xfrm.unwrap());
    assert!(f.x >= b.x + b.w, "right of the block");
    assert!((f.w / f.h - 4.0).abs() < 1e-6, "the picture's proportions");
    let count = shapes_of(&s).len();
    let again = s.execute("edu.run", &json!({"id": id, "runner": "figsh", "wait": 10})).unwrap();
    assert_eq!(again["figure"].as_u64(), Some(fig), "the same picture");
    assert_eq!(shapes_of(&s).len(), count);
    // A run that draws nothing leaves the figure alone and says so.
    let plain = block(&mut s, "echo no figure\n");
    let none = s.execute("edu.run", &json!({"id": plain, "runner": "figsh", "wait": 10})).unwrap();
    assert!(none["figure"].is_null());
}

#[test]
fn every_figure_of_a_run_fills_the_blocks_figures_in_order_starting_with_the_empty_one_inserted() {
    let mut s = session();
    let script = format!("for n in 1 2; do echo {PNG_B64} | base64 -d > \"$EDU_FIGURES/figure-00$n.png\"; done\n");
    let id = block(&mut s, &script);
    let empty = s.execute("edu.insertFigure", &json!({"id": id})).unwrap();
    let placed = shapes_of(&s).into_iter().find(|x| Some(u64::from(x.id.0)) == empty["id"].as_u64()).unwrap().xfrm.unwrap();
    let r = s.execute("edu.run", &json!({"id": id, "runner": "figsh", "wait": 10})).unwrap();
    let figs: Vec<u64> = r["figures"].as_array().unwrap().iter().filter_map(Value::as_u64).collect();
    assert_eq!(figs.len(), 2, "{r}");
    assert_eq!(Some(figs[0]), empty["id"].as_u64(), "the first figure goes in the picture inserted for it");
    let shapes = shapes_of(&s);
    let of = |id: u64| shapes.iter().find(|x| u64::from(x.id.0) == id).unwrap();
    assert_eq!(of(figs[0]).xfrm.unwrap().x, placed.x, "where the author put it");
    let (first, second) = (of(figs[0]), of(figs[1]));
    assert!(second.name.starts_with(&first.name) && second.name != first.name, "{} after {}", second.name, first.name);
    let (a, b) = (first.xfrm.unwrap(), second.xfrm.unwrap());
    assert!(b.x >= a.x + a.w || b.y >= a.y + a.h, "the second does not cover the first");
    assert!(s.execute("edu.insertFigure", &json!({"id": figs[0]})).is_err(), "only a code block has figures");
}

#[test]
fn a_blocks_time_limit_replaces_the_runners_and_clears_with_null() {
    let mut s = session();
    let id = block(&mut s, "sleep 30\n");
    s.execute("edu.updateCode", &json!({"id": id, "timeout_s": 1})).unwrap();
    let r = s.execute("edu.run", &json!({"id": id, "wait": 15})).unwrap();
    assert_ne!(r["state"], "exited", "stopped by the block's limit, long before the runner's 20 s: {r}");
    assert!(r["status"].as_str().unwrap_or_default().to_lowercase().contains("time"), "{r}");
    s.execute("edu.updateCode", &json!({"id": id, "timeout_s": null})).unwrap();
    let shape = s.doc().unwrap().current_slide().unwrap().shapes.iter().find(|x| x.id.0 as u64 == id.as_u64().unwrap()).cloned().unwrap();
    let data: edu_code::kind::CodeData = serde_json::from_value(element::read(&shape).unwrap().unwrap().data).unwrap();
    assert_eq!(data.timeout_s, None);
}

/// A launch button whose file is a presentation opens it, relative to the deck's folder, and runs
/// nothing.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_button_to_a_presentation_opens_it() {
    let dir = std::env::temp_dir().join(format!("edu-console-deck-link-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("next")).unwrap();
    let mut s = session();
    s.execute("file.saveAs", &json!({"path": dir.join("next/b.deckcraft").to_string_lossy()})).unwrap();
    let mut s = session();
    s.execute("file.saveAs", &json!({"path": dir.join("a.deckcraft").to_string_lossy()})).unwrap();
    let id = s.execute("edu.insertLaunch", &json!({"file": "next/b.deckcraft", "label": "Next lesson"})).unwrap()["id"].clone();
    let r = s.execute("edu.launch", &json!({"id": id})).unwrap();
    assert!(r.get("run").is_none(), "nothing runs: {r}");
    let open = s.doc().unwrap().path.clone().unwrap_or_default();
    assert!(open.ends_with("b.deckcraft"), "{open}");
    let _ = std::fs::remove_dir_all(&dir);
}
