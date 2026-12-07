use super::*;
use serde_json::{json, Value};
use std::fs;
use tempfile::TempDir;

const CMD: &str = "\"C:/Program Files/Ferrule/ferrule-hook.exe\" claude-code";

struct Fx {
    dir: TempDir,
}

impl Fx {
    fn new() -> Fx {
        Fx { dir: TempDir::new().unwrap() }
    }
    fn path(&self) -> std::path::PathBuf {
        self.dir.path().join("settings.json")
    }
    fn put(&self, v: &Value) {
        fs::write(self.path(), serde_json::to_string_pretty(v).unwrap() + "\n").unwrap();
    }
    fn raw(&self, text: &str) {
        fs::write(self.path(), text).unwrap();
    }
    fn get(&self) -> Value {
        serde_json::from_str(&fs::read_to_string(self.path()).unwrap()).unwrap()
    }
    fn text(&self) -> String {
        fs::read_to_string(self.path()).unwrap()
    }
    fn backup(&self) -> std::path::PathBuf {
        self.dir.path().join("settings.json.ferrule-backup")
    }
}

fn theirs() -> Value {
    json!({
        "zebra": 1,
        "hooks": {
            "UserPromptSubmit": [{ "hooks": [{ "type": "command", "command": "node \"C:/me/skill-reminder.mjs\"", "timeout": 10 }] }],
            "PostToolUse": [{ "matcher": "Edit|Write", "hooks": [{ "type": "command", "command": "lint" }] }]
        },
        "alpha": { "nested": [1, 2, 3] },
        "theme": "dark"
    })
}

fn ours(v: &Value) -> Vec<Value> {
    v["hooks"]["UserPromptSubmit"]
        .as_array()
        .map(|groups| {
            groups
                .iter()
                .flat_map(|g| g["hooks"].as_array().cloned().unwrap_or_default())
                .filter(|h| is_ours(h["command"].as_str().unwrap_or("")))
                .collect()
        })
        .unwrap_or_default()
}

// ---- telling our hook from theirs ----

#[test]
fn our_command_is_recognised_however_it_is_written() {
    for c in [
        CMD,
        "C:/x/ferrule-hook.exe claude-code",
        "\"C:\\\\Users\\\\me\\\\ferrule-hook.exe\" claude-code",
        "\"C:\\Users\\me\\ferrule-hook\" claude-code",
        "ferrule-hook claude-code",
    ] {
        assert!(is_ours(c), "{c}");
    }
}

#[test]
fn other_commands_are_not_ours() {
    for c in ["", "node \"C:/me/skill-reminder.mjs\"", "echo ferrule-hook", "C:/x/ferrule-hook-old.exe a", "C:/x/my-ferrule-hook.exe", "ferrule claude-code"] {
        assert!(!is_ours(c), "{c}");
    }
}

#[test]
fn the_command_uses_forward_slashes_and_quotes_the_path() {
    let c = command_for(std::path::Path::new("C:\\Program Files\\Ferrule\\ferrule-hook.exe"), "claude-code");
    assert_eq!(c, CMD);
    assert!(is_ours(&c));
}

// ---- switching on ----

#[test]
fn switching_on_adds_one_hook_and_keeps_everything_else_as_it_was() {
    let fx = Fx::new();
    fx.put(&theirs());
    assert_eq!(enable(&fx.path(), CMD).unwrap(), Change::Changed);
    let v = fx.get();
    assert_eq!(ours(&v).len(), 1);
    assert_eq!(ours(&v)[0]["command"], CMD);
    assert_eq!(ours(&v)[0]["type"], "command");
    // Their own hook is still first and untouched, and every other key is intact.
    assert_eq!(v["hooks"]["UserPromptSubmit"][0], theirs()["hooks"]["UserPromptSubmit"][0]);
    assert_eq!(v["hooks"]["PostToolUse"], theirs()["hooks"]["PostToolUse"]);
    assert_eq!(v["alpha"], theirs()["alpha"]);
    assert_eq!(v["zebra"], 1);
    assert_eq!(v["theme"], "dark");
}

#[test]
fn the_order_of_their_keys_is_kept() {
    let fx = Fx::new();
    fx.put(&theirs());
    enable(&fx.path(), CMD).unwrap();
    let keys: Vec<String> = fx.get().as_object().unwrap().keys().cloned().collect();
    assert_eq!(keys, ["zebra", "hooks", "alpha", "theme"]);
}

#[test]
fn it_works_on_a_file_that_has_no_hooks_yet_or_does_not_exist() {
    let fx = Fx::new();
    assert_eq!(enable(&fx.path(), CMD).unwrap(), Change::Changed);
    assert_eq!(ours(&fx.get()).len(), 1);
    assert!(!fx.backup().exists(), "nothing to back up when there was no file");

    let fx = Fx::new();
    fx.put(&json!({ "theme": "dark" }));
    enable(&fx.path(), CMD).unwrap();
    assert_eq!(fx.get()["theme"], "dark");
    assert_eq!(ours(&fx.get()).len(), 1);
}

#[test]
fn the_first_change_keeps_a_backup_of_the_original_and_it_is_never_overwritten() {
    let fx = Fx::new();
    fx.put(&theirs());
    let original = fx.text();
    enable(&fx.path(), CMD).unwrap();
    assert_eq!(fs::read_to_string(fx.backup()).unwrap(), original);
    disable(&fx.path()).unwrap();
    enable(&fx.path(), CMD).unwrap();
    assert_eq!(fs::read_to_string(fx.backup()).unwrap(), original, "still the very first state");
}

#[test]
fn switching_on_twice_changes_nothing_the_second_time() {
    let fx = Fx::new();
    fx.put(&theirs());
    enable(&fx.path(), CMD).unwrap();
    let after_first = fx.text();
    assert_eq!(enable(&fx.path(), CMD).unwrap(), Change::Unchanged);
    assert_eq!(fx.text(), after_first);
    assert_eq!(ours(&fx.get()).len(), 1);
}

#[test]
fn a_moved_app_updates_the_command_in_place() {
    let fx = Fx::new();
    fx.put(&theirs());
    enable(&fx.path(), "\"C:/old/ferrule-hook.exe\" claude-code").unwrap();
    assert_eq!(enable(&fx.path(), CMD).unwrap(), Change::Changed);
    assert_eq!(ours(&fx.get()).len(), 1);
    assert_eq!(ours(&fx.get())[0]["command"], CMD);
    assert_eq!(fx.get()["hooks"]["UserPromptSubmit"][0], theirs()["hooks"]["UserPromptSubmit"][0]);
}

#[test]
fn duplicates_of_ours_are_collapsed_to_one() {
    let fx = Fx::new();
    let mut v = theirs();
    let ours_entry = json!({ "hooks": [{ "type": "command", "command": CMD }] });
    v["hooks"]["UserPromptSubmit"].as_array_mut().unwrap().push(ours_entry.clone());
    v["hooks"]["UserPromptSubmit"].as_array_mut().unwrap().push(ours_entry);
    fx.put(&v);
    enable(&fx.path(), CMD).unwrap();
    assert_eq!(ours(&fx.get()).len(), 1);
}

#[test]
fn a_group_that_also_holds_their_hook_keeps_it() {
    let fx = Fx::new();
    fx.put(&json!({ "hooks": { "UserPromptSubmit": [{ "hooks": [
        { "type": "command", "command": "mine" },
        { "type": "command", "command": "\"C:/old/ferrule-hook.exe\" claude-code" }
    ] }] } }));
    enable(&fx.path(), CMD).unwrap();
    let hooks = fx.get()["hooks"]["UserPromptSubmit"][0]["hooks"].clone();
    assert_eq!(hooks[0]["command"], "mine");
    assert_eq!(ours(&fx.get()).len(), 1);
    disable(&fx.path()).unwrap();
    assert_eq!(fx.get()["hooks"]["UserPromptSubmit"][0]["hooks"][0]["command"], "mine");
}

#[test]
fn crlf_line_endings_and_a_bom_survive() {
    let fx = Fx::new();
    fx.raw("\u{feff}{\r\n  \"theme\": \"dark\"\r\n}\r\n");
    enable(&fx.path(), CMD).unwrap();
    let t = fx.text();
    assert!(t.starts_with('\u{feff}'), "BOM kept");
    assert!(t.contains("\r\n") && !t.replace("\r\n", "").contains('\n'), "every line break is CRLF");
    assert_eq!(serde_json::from_str::<Value>(t.trim_start_matches('\u{feff}')).unwrap()["theme"], "dark");
}

#[test]
fn it_never_creates_the_harness_folder() {
    let d = TempDir::new().unwrap();
    let missing = d.path().join(".claude").join("settings.json");
    let err = enable(&missing, CMD).unwrap_err();
    assert!(err.contains("does not look installed"), "{err}");
    assert!(!d.path().join(".claude").exists());
}

// ---- switching off ----

#[test]
fn switching_off_removes_only_ours_and_tidies_what_it_emptied() {
    let fx = Fx::new();
    fx.put(&theirs());
    enable(&fx.path(), CMD).unwrap();
    assert_eq!(disable(&fx.path()).unwrap(), Change::Changed);
    assert_eq!(fx.get(), theirs());
}

#[test]
fn switching_off_when_it_was_alone_leaves_no_empty_scaffolding() {
    let fx = Fx::new();
    fx.put(&json!({ "theme": "dark" }));
    enable(&fx.path(), CMD).unwrap();
    disable(&fx.path()).unwrap();
    assert_eq!(fx.get(), json!({ "theme": "dark" }));
}

#[test]
fn switching_off_when_there_is_nothing_to_remove_touches_nothing() {
    let fx = Fx::new();
    fx.put(&theirs());
    let before = fx.text();
    assert_eq!(disable(&fx.path()).unwrap(), Change::Unchanged);
    assert_eq!(fx.text(), before);
    assert!(!fx.backup().exists());

    let d = TempDir::new().unwrap();
    assert_eq!(disable(&d.path().join("settings.json")).unwrap(), Change::Unchanged);
    assert!(!d.path().join("settings.json").exists());
}

#[test]
fn an_empty_hooks_object_they_already_had_is_left_alone() {
    let fx = Fx::new();
    fx.put(&json!({ "hooks": {}, "theme": "dark" }));
    disable(&fx.path()).unwrap();
    assert_eq!(fx.get(), json!({ "hooks": {}, "theme": "dark" }));
}

// ---- files it must not touch ----

#[test]
fn a_file_it_cannot_read_as_json_is_left_exactly_as_it_was() {
    let fx = Fx::new();
    let broken = "{ \"theme\": // comment\n \"dark\" }";
    fx.raw(broken);
    assert!(enable(&fx.path(), CMD).unwrap_err().contains("not valid JSON"));
    assert!(disable(&fx.path()).unwrap_err().contains("not valid JSON"));
    assert_eq!(fx.text(), broken);
    assert!(!fx.backup().exists());
}

#[test]
fn a_shape_it_does_not_understand_is_left_alone() {
    for bad in [json!([1, 2]), json!({ "hooks": "x" }), json!({ "hooks": { "UserPromptSubmit": "x" } }), json!({ "hooks": { "UserPromptSubmit": [5] } })] {
        let fx = Fx::new();
        fx.put(&bad);
        let before = fx.text();
        assert!(enable(&fx.path(), CMD).is_err(), "{bad}");
        assert_eq!(fx.text(), before, "{bad}");
    }
}

// ---- status ----

#[test]
fn status_tells_off_on_and_out_of_date() {
    let fx = Fx::new();
    assert_eq!(status(&fx.path(), CMD).unwrap(), HookStatus { enabled: false, current: false, hooks_disabled: false });
    fx.put(&theirs());
    assert!(!status(&fx.path(), CMD).unwrap().enabled);
    enable(&fx.path(), "\"C:/old/ferrule-hook.exe\" claude-code").unwrap();
    assert_eq!(status(&fx.path(), CMD).unwrap(), HookStatus { enabled: true, current: false, hooks_disabled: false });
    enable(&fx.path(), CMD).unwrap();
    assert_eq!(status(&fx.path(), CMD).unwrap(), HookStatus { enabled: true, current: true, hooks_disabled: false });
}

#[test]
fn status_warns_when_claude_has_all_hooks_switched_off() {
    let fx = Fx::new();
    fx.put(&json!({ "disableAllHooks": true }));
    assert!(status(&fx.path(), CMD).unwrap().hooks_disabled);
}

#[test]
fn status_on_a_broken_file_is_an_error_and_changes_nothing() {
    let fx = Fx::new();
    fx.raw("nope");
    assert!(status(&fx.path(), CMD).is_err());
    assert_eq!(fx.text(), "nope");
}
