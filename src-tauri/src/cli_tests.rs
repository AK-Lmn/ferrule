use super::*;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use tempfile::TempDir;

/// A fake home with its own settings and ledger files, so nothing reads the real %APPDATA%.
fn ctx(t: &TempDir) -> Context {
    let home = t.path().join("home");
    fs::create_dir_all(&home).unwrap();
    Context { settings: t.path().join("appdata/settings.json"), ledger: t.path().join("appdata/deployments.json"), home }
}

fn write_skill(dir: &Path, folder: &str, name: &str) -> PathBuf {
    let p = dir.join(folder);
    fs::create_dir_all(&p).unwrap();
    fs::write(p.join("SKILL.md"), format!("---\nname: {name}\ndescription: about {name}\n---\nbody of {folder}\n")).unwrap();
    p
}

fn go(c: &Context, args: &[&str]) -> Outcome {
    run(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>(), c)
}

fn json(out: &Outcome) -> Value {
    serde_json::from_str(&out.stdout).unwrap_or_else(|e| panic!("not JSON ({e}): {}", out.stdout))
}

#[test]
fn no_command_is_a_usage_error() {
    let t = TempDir::new().unwrap();
    let out = go(&ctx(&t), &[]);
    assert_eq!(out.code, EXIT_USAGE);
    assert!(out.stderr.contains("Usage"), "{}", out.stderr);
}

#[test]
fn help_lists_commands_and_exit_codes() {
    let t = TempDir::new().unwrap();
    let out = go(&ctx(&t), &["--help"]);
    assert_eq!(out.code, EXIT_OK);
    for word in ["scan", "list", "doctor", "--json", "Exit codes"] {
        assert!(out.stdout.contains(word), "help is missing {word}: {}", out.stdout);
    }
}

#[test]
fn unknown_command_and_unknown_flag_are_usage_errors() {
    let t = TempDir::new().unwrap();
    let c = ctx(&t);
    assert_eq!(go(&c, &["frobnicate"]).code, EXIT_USAGE);
    assert_eq!(go(&c, &["scan", "--nope"]).code, EXIT_USAGE);
}

#[test]
fn scan_json_reports_detected_harnesses_with_counts() {
    let t = TempDir::new().unwrap();
    let c = ctx(&t);
    write_skill(&c.home.join(".claude/skills"), "pr-review", "pr-review");
    let out = go(&c, &["scan", "--json"]);
    assert_eq!(out.code, EXIT_OK, "{}", out.stderr);
    let v = json(&out);
    assert_eq!(v["schema"], 1);
    let cc = v["harnesses"].as_array().unwrap().iter().find(|h| h["id"] == "claude-code").unwrap();
    assert_eq!(cc["name"], "Claude Code");
    assert_eq!(cc["detected"], true);
    assert_eq!(cc["skillCount"], 1);
    assert_eq!(cc["linkMode"], "junction");
    assert!(cc["skillsDir"].as_str().unwrap().ends_with("skills"));
    assert!(cc["error"].is_null());
    let cx = v["harnesses"].as_array().unwrap().iter().find(|h| h["id"] == "codex").unwrap();
    assert_eq!(cx["detected"], false);
}

#[test]
fn scan_text_names_each_harness() {
    let t = TempDir::new().unwrap();
    let c = ctx(&t);
    write_skill(&c.home.join(".claude/skills"), "pr-review", "pr-review");
    let out = go(&c, &["scan"]);
    assert_eq!(out.code, EXIT_OK);
    assert!(out.stdout.contains("Claude Code"), "{}", out.stdout);
    assert!(serde_json::from_str::<Value>(&out.stdout).is_err(), "text output should not be JSON");
}

#[test]
fn list_json_gives_harnesses_and_duplicate_flag() {
    let t = TempDir::new().unwrap();
    let c = ctx(&t);
    write_skill(&c.home.join(".claude/skills"), "pr-review", "pr-review");
    write_skill(&c.home.join(".codex/skills"), "pr-review-old", "pr-review");
    write_skill(&c.home.join(".codex/skills"), "csv-cleaner", "csv-cleaner");
    let out = go(&c, &["list", "--json"]);
    assert_eq!(out.code, EXIT_OK, "{}", out.stderr);
    let v = json(&out);
    assert_eq!(v["schema"], 1);
    let skills = v["skills"].as_array().unwrap();
    assert_eq!(skills.len(), 3);
    let csv = skills.iter().find(|s| s["name"] == "csv-cleaner").unwrap();
    assert_eq!(csv["harnesses"], serde_json::json!(["codex"]));
    assert_eq!(csv["description"], "about csv-cleaner");
    assert_eq!(csv["duplicate"], false);
    assert_eq!(csv["legacy"], serde_json::json!([]));
    let dups = skills.iter().filter(|s| s["name"] == "pr-review").collect::<Vec<_>>();
    assert_eq!(dups.len(), 2);
    assert!(dups.iter().all(|s| s["duplicate"] == true));
}

#[test]
fn list_harness_filter_keeps_only_skills_on_that_harness() {
    let t = TempDir::new().unwrap();
    let c = ctx(&t);
    write_skill(&c.home.join(".claude/skills"), "pr-review", "pr-review");
    write_skill(&c.home.join(".codex/skills"), "csv-cleaner", "csv-cleaner");
    let v = json(&go(&c, &["list", "--harness", "codex", "--json"]));
    let names: Vec<&str> = v["skills"].as_array().unwrap().iter().map(|s| s["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["csv-cleaner"]);
}

#[test]
fn list_with_unknown_harness_is_a_usage_error() {
    let t = TempDir::new().unwrap();
    let c = ctx(&t);
    let out = go(&c, &["list", "--harness", "nope"]);
    assert_eq!(out.code, EXIT_USAGE);
    assert!(out.stderr.contains("nope"), "{}", out.stderr);
    assert_eq!(go(&c, &["list", "--harness"]).code, EXIT_USAGE);
}

#[test]
fn doctor_is_ok_on_a_clean_library() {
    let t = TempDir::new().unwrap();
    let c = ctx(&t);
    write_skill(&c.home.join(".claude/skills"), "pr-review", "pr-review");
    let out = go(&c, &["doctor", "--json"]);
    assert_eq!(out.code, EXIT_OK, "{}", out.stdout);
    let v = json(&out);
    assert_eq!(v["schema"], 1);
    assert_eq!(v["ok"], true);
    assert_eq!(v["drift"], serde_json::json!([]));
    assert_eq!(v["duplicates"], serde_json::json!([]));
}

#[test]
fn doctor_reports_drift_and_duplicates_with_exit_1() {
    let t = TempDir::new().unwrap();
    let c = ctx(&t);
    let skills = c.home.join(".claude/skills");
    write_skill(&skills, "pr-review", "pr-review");
    write_skill(&c.home.join(".codex/skills"), "pr-review-old", "pr-review");
    fs::create_dir_all(c.ledger.parent().unwrap()).unwrap();
    let gone = c.home.join(".skills/gone").to_string_lossy().into_owned();
    let dest = skills.join("gone").to_string_lossy().into_owned();
    fs::write(&c.ledger, serde_json::json!({ "version": 1, "records": [{ "skillId": gone, "harnessId": "claude-code", "dest": dest, "mode": "junction" }] }).to_string()).unwrap();
    let out = go(&c, &["doctor", "--json"]);
    assert_eq!(out.code, EXIT_ISSUES, "{}", out.stdout);
    let v = json(&out);
    assert_eq!(v["ok"], false);
    assert_eq!(v["drift"][0]["kind"], "source-missing");
    assert_eq!(v["duplicates"].as_array().unwrap().len(), 1);
    let text = go(&c, &["doctor"]);
    assert_eq!(text.code, EXIT_ISSUES);
    assert!(text.stdout.contains("gone"), "{}", text.stdout);
}

#[test]
fn broken_settings_file_means_could_not_run() {
    let t = TempDir::new().unwrap();
    let c = ctx(&t);
    fs::create_dir_all(c.settings.parent().unwrap()).unwrap();
    fs::write(&c.settings, "{ not json").unwrap();
    let out = go(&c, &["scan", "--json"]);
    assert_eq!(out.code, EXIT_FAILED);
    assert!(out.stderr.contains("settings"), "{}", out.stderr);
}

#[test]
fn read_commands_write_nothing() {
    let t = TempDir::new().unwrap();
    let c = ctx(&t);
    write_skill(&c.home.join(".claude/skills"), "pr-review", "pr-review");
    for cmd in ["scan", "list", "doctor"] {
        go(&c, &[cmd, "--json"]);
    }
    assert!(!c.settings.exists() && !c.ledger.exists());
}

#[test]
fn context_for_home_uses_the_app_files() {
    let home = Path::new("C:/Users/demo");
    let c = Context::for_home(home);
    assert_eq!(c.settings, settings::default_path(home));
    assert_eq!(c.ledger, ledger::default_path(home));
}
