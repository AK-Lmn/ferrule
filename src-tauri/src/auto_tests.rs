use super::*;
use crate::autoconf;
use crate::harness::registry;
use std::fs;
use tempfile::TempDir;

struct Fx {
    home: TempDir,
    data: TempDir,
    exe: std::path::PathBuf,
}

fn write(p: &std::path::Path, body: &str) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, body).unwrap();
}

impl Fx {
    fn new() -> Fx {
        let home = TempDir::new().unwrap();
        fs::create_dir_all(home.path().join(".claude").join("skills")).unwrap();
        let data = TempDir::new().unwrap();
        let exe = home.path().join("app").join("ferrule-hook.exe");
        write(&exe, "exe");
        write(
            &home.path().join(".claude/skills/pdf/SKILL.md"),
            "---\nname: pdf\ndescription: Reads PDF files, extracts text and tables, fills in forms.\n---\nbody\n",
        );
        Fx { home, data, exe }
    }
    fn defs(&self) -> Vec<HarnessDef> {
        registry(self.home.path())
    }
    fn settings(&self) -> std::path::PathBuf {
        self.home.path().join(".claude").join("settings.json")
    }
    fn view(&self) -> AutoView {
        view(&self.defs(), self.home.path(), self.data.path(), &self.exe)
    }
    fn set(&self, id: &str, on: bool) -> Result<(), String> {
        set_enabled(&self.defs(), self.home.path(), self.data.path(), &self.exe, id, on)
    }
    fn claude(&self) -> HarnessAutoView {
        self.view().harnesses.into_iter().find(|h| h.id == "claude-code").unwrap()
    }
    fn open_code(&self) -> HarnessAutoView {
        self.view().harnesses.into_iter().find(|h| h.id == "opencode").unwrap()
    }
    /// OpenCode's config folder, which only exists when OpenCode is installed.
    fn oc_config(&self) -> std::path::PathBuf {
        self.home.path().join(".config").join("opencode")
    }
    fn with_opencode(self) -> Fx {
        fs::create_dir_all(self.oc_config()).unwrap();
        self
    }
    fn oc_plugin(&self) -> std::path::PathBuf {
        self.oc_config().join("plugins").join("ferrule").join("server.js")
    }
}

#[test]
fn every_harness_is_listed_with_an_honest_reason() {
    let fx = Fx::new();
    let v = fx.view();
    let ids: Vec<&str> = v.harnesses.iter().map(|h| h.id.as_str()).collect();
    let all: Vec<String> = crate::harness::registry(std::path::Path::new("H")).into_iter().map(|d| d.id).collect();
    assert_eq!(ids, all);
    let by = |id: &str| v.harnesses.iter().find(|h| h.id == id).unwrap();
    assert!(by("claude-code").can_enable && by("claude-code").blocker.is_none());
    for id in ids.iter().filter(|id| !["claude-code", "opencode"].contains(id)) {
        assert!(!by(id).can_enable, "{id}");
        assert!(by(id).explain.to_lowercase().contains("own matching"), "{id}: {}", by(id).explain);
    }
    assert!(!by("opencode").can_enable, "OpenCode is not installed in this fixture");
    assert!(by("opencode").blocker.as_deref().unwrap().to_lowercase().contains("not look installed"));
    assert!(by("opencode").explain.to_lowercase().contains("plugin"), "{}", by("opencode").explain);
    assert!(!by("opencode").explain.to_lowercase().contains("not built yet"), "{}", by("opencode").explain);
    for id in ["claude-code", "opencode"] {
        assert!(by(id).switchable, "{id}");
    }
    for id in ["codex", "antigravity", "paseo", "agents"] {
        assert!(!by(id).switchable, "{id}");
    }
    assert!(v.hook_exe_found);
}

#[test]
fn claude_code_cannot_be_switched_on_without_the_hook_program_or_the_app() {
    let fx = Fx::new();
    fs::remove_file(&fx.exe).unwrap();
    let c = fx.claude();
    assert!(!c.can_enable);
    assert!(c.blocker.unwrap().contains("ferrule-hook"));
    assert!(!fx.view().hook_exe_found);

    let fx = Fx::new();
    fs::remove_dir_all(fx.home.path().join(".claude")).unwrap();
    let c = fx.claude();
    assert!(!c.can_enable);
    assert!(c.blocker.unwrap().to_lowercase().contains("not look installed"));
}

#[test]
fn switching_on_writes_the_hook_and_the_config() {
    let fx = Fx::new();
    fx.set("claude-code", true).unwrap();
    let text = fs::read_to_string(fx.settings()).unwrap();
    assert!(text.contains("ferrule-hook.exe") && text.contains("UserPromptSubmit"), "{text}");
    let cfg = autoconf::load_config(fx.data.path()).unwrap();
    let h = &cfg.harnesses["claude-code"];
    assert!(h.enabled);
    assert!(h.skills_dir.replace('\\', "/").ends_with(".claude/skills"), "{}", h.skills_dir);
    let c = fx.claude();
    assert!(c.enabled && !c.out_of_date && c.error.is_none());
}

#[test]
fn switching_off_removes_the_hook_but_keeps_their_other_settings() {
    let fx = Fx::new();
    write(&fx.settings(), "{\n  \"theme\": \"dark\",\n  \"hooks\": { \"Stop\": [{ \"hooks\": [{ \"type\": \"command\", \"command\": \"mine\" }] }] }\n}\n");
    fx.set("claude-code", true).unwrap();
    fx.set("claude-code", false).unwrap();
    let v: serde_json::Value = serde_json::from_str(&fs::read_to_string(fx.settings()).unwrap()).unwrap();
    assert_eq!(v["theme"], "dark");
    assert_eq!(v["hooks"]["Stop"][0]["hooks"][0]["command"], "mine");
    assert!(v["hooks"].get("UserPromptSubmit").is_none());
    assert!(!autoconf::load_config(fx.data.path()).unwrap().harnesses["claude-code"].enabled);
    assert!(!fx.claude().enabled);
}

#[test]
fn a_failed_switch_on_leaves_the_config_as_it_was() {
    let fx = Fx::new();
    write(&fx.settings(), "{ not json");
    let err = fx.set("claude-code", true).unwrap_err();
    assert!(err.contains("not valid JSON"), "{err}");
    assert_eq!(fs::read_to_string(fx.settings()).unwrap(), "{ not json");
    let enabled = autoconf::load_config(fx.data.path()).unwrap().harnesses.get("claude-code").is_some_and(|h| h.enabled);
    assert!(!enabled, "the hook would have done nothing, but the config must not claim it is on");
    assert!(fx.claude().error.is_some(), "the screen says what is wrong");
}

#[test]
fn switching_on_without_the_hook_program_writes_nothing() {
    let fx = Fx::new();
    fs::remove_file(&fx.exe).unwrap();
    assert!(fx.set("claude-code", true).is_err());
    assert!(!fx.settings().exists());
    assert!(!autoconf::config_path(fx.data.path()).exists());
}

#[test]
fn only_claude_code_and_opencode_can_be_switched_on() {
    let fx = Fx::new().with_opencode();
    for id in ["codex", "antigravity", "paseo", "agents", "nope"] {
        assert!(fx.set(id, true).is_err(), "{id}");
    }
    assert!(!autoconf::config_path(fx.data.path()).exists());
}

#[test]
fn a_moved_app_shows_as_out_of_date_and_switching_on_again_fixes_it() {
    let fx = Fx::new();
    fx.set("claude-code", true).unwrap();
    let moved = fx.home.path().join("elsewhere").join("ferrule-hook.exe");
    write(&moved, "exe");
    let v = view(&fx.defs(), fx.home.path(), fx.data.path(), &moved);
    let c = v.harnesses.iter().find(|h| h.id == "claude-code").unwrap();
    assert!(c.enabled && c.out_of_date);
    set_enabled(&fx.defs(), fx.home.path(), fx.data.path(), &moved, "claude-code", true).unwrap();
    let v = view(&fx.defs(), fx.home.path(), fx.data.path(), &moved);
    assert!(!v.harnesses.iter().find(|h| h.id == "claude-code").unwrap().out_of_date);
}

#[test]
fn it_warns_when_claude_code_has_all_hooks_switched_off() {
    let fx = Fx::new();
    write(&fx.settings(), "{ \"disableAllHooks\": true }");
    fx.set("claude-code", true).unwrap();
    assert!(fx.claude().hooks_disabled);
}

#[test]
fn the_skills_folder_follows_a_changed_setting() {
    let fx = Fx::new();
    fx.set("claude-code", true).unwrap();
    let mut defs = fx.defs();
    let moved = fx.home.path().join("my-skills");
    defs.iter_mut().find(|d| d.id == "claude-code").unwrap().skills_dir = Some(moved.clone());
    sync(&defs, fx.data.path()).unwrap();
    assert_eq!(autoconf::load_config(fx.data.path()).unwrap().harnesses["claude-code"].skills_dir, moved.to_string_lossy());
}

// ---- testing a prompt ----

#[test]
fn a_prompt_can_be_tested_before_anything_is_switched_on() {
    let fx = Fx::new();
    let r = test_prompt(&fx.defs(), fx.data.path(), "claude-code", "extract text and tables from this pdf and fill forms").unwrap();
    assert_eq!(r.len(), 1);
    assert_eq!(r[0].name, "pdf");
    assert_eq!(r[0].action, "load");
    assert!(r[0].reason.contains("description"));
    assert!(test_prompt(&fx.defs(), fx.data.path(), "claude-code", "what is the weather").unwrap().is_empty());
    assert!(test_prompt(&fx.defs(), fx.data.path(), "nope", "x").is_err());
}

#[test]
fn a_test_uses_the_rules_people_have_saved() {
    let fx = Fx::new();
    assert!(test_prompt(&fx.defs(), fx.data.path(), "claude-code", "open it in acrobat").unwrap().is_empty());
    set_triggers(fx.data.path(), "pdf", Triggers { keywords: vec!["acrobat".into()], ..Triggers::default() }).unwrap();
    let r = test_prompt(&fx.defs(), fx.data.path(), "claude-code", "open it in acrobat").unwrap();
    assert_eq!((r[0].name.as_str(), r[0].action.as_str()), ("pdf", "load"));
    assert!(r[0].reason.contains("acrobat"));
}

// ---- saving rules ----

#[test]
fn rules_are_cleaned_before_they_are_saved() {
    let fx = Fx::new();
    set_triggers(
        fx.data.path(),
        "PDF",
        Triggers {
            keywords: vec!["  acrobat ".into(), "".into(), "Acrobat".into(), "reader".into()],
            regex: vec![" \\bABC-\\d+\\b ".into(), "  ".into()],
            globs: vec!["**/*.pdf".into(), "".into()],
            muted: false,
        },
    )
    .unwrap();
    let saved = autoconf::load_triggers(fx.data.path()).unwrap().skills["pdf"].clone();
    assert_eq!(saved.keywords, ["acrobat", "reader"]);
    assert_eq!(saved.regex, ["\\bABC-\\d+\\b"]);
    assert_eq!(saved.globs, ["**/*.pdf"]);
}

#[test]
fn a_broken_pattern_is_refused_with_the_pattern_named() {
    let fx = Fx::new();
    let err = set_triggers(fx.data.path(), "pdf", Triggers { regex: vec!["(".into()], ..Triggers::default() }).unwrap_err();
    assert!(err.contains("(") && err.to_lowercase().contains("pattern"), "{err}");
    assert!(!autoconf::triggers_path(fx.data.path()).exists());
}

#[test]
fn too_many_or_too_long_rules_are_refused() {
    let fx = Fx::new();
    let many: Vec<String> = (0..60).map(|i| format!("w{i}")).collect();
    assert!(set_triggers(fx.data.path(), "pdf", Triggers { keywords: many, ..Triggers::default() }).is_err());
    assert!(set_triggers(fx.data.path(), "pdf", Triggers { keywords: vec!["x".repeat(300)], ..Triggers::default() }).is_err());
}

#[test]
fn clearing_every_rule_removes_the_entry_but_a_mute_is_kept() {
    let fx = Fx::new();
    set_triggers(fx.data.path(), "pdf", Triggers { keywords: vec!["a".into()], ..Triggers::default() }).unwrap();
    set_triggers(fx.data.path(), "pdf", Triggers::default()).unwrap();
    assert!(autoconf::load_triggers(fx.data.path()).unwrap().skills.is_empty());
    set_triggers(fx.data.path(), "pdf", Triggers { muted: true, ..Triggers::default() }).unwrap();
    assert!(autoconf::load_triggers(fx.data.path()).unwrap().skills["pdf"].muted);
}

#[test]
fn rules_for_other_skills_are_left_alone_and_a_corrupt_file_is_not_overwritten() {
    let fx = Fx::new();
    set_triggers(fx.data.path(), "docx", Triggers { keywords: vec!["word".into()], ..Triggers::default() }).unwrap();
    set_triggers(fx.data.path(), "pdf", Triggers { keywords: vec!["acrobat".into()], ..Triggers::default() }).unwrap();
    assert_eq!(autoconf::load_triggers(fx.data.path()).unwrap().skills.len(), 2);
    fs::write(autoconf::triggers_path(fx.data.path()), "{ nope").unwrap();
    assert!(set_triggers(fx.data.path(), "pdf", Triggers { keywords: vec!["x".into()], ..Triggers::default() }).is_err());
    assert_eq!(fs::read_to_string(autoconf::triggers_path(fx.data.path())).unwrap(), "{ nope");
}

#[test]
fn the_view_json_is_camel_case() {
    let fx = Fx::new();
    let v = serde_json::to_value(fx.view()).unwrap();
    assert!(v["hookExeFound"].is_boolean());
    assert_eq!(v["harnesses"][0]["canEnable"], true);
    assert_eq!(v["harnesses"][0]["support"], "yes");
    assert_eq!(v["harnesses"][0]["switchable"], true);
    assert!(v["harnesses"][0].get("outOfDate").is_some());
}

#[path = "auto_opencode_tests.rs"]
mod opencode_cases;
