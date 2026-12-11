use super::*;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use tempfile::TempDir;

/// A fake home with its own settings and ledger files, so nothing reads the real %APPDATA%.
fn ctx(t: &TempDir) -> Context {
    let home = t.path().join("home");
    fs::create_dir_all(&home).unwrap();
    Context {
        settings: t.path().join("appdata/settings.json"),
        ledger: t.path().join("appdata/deployments.json"),
        sources: t.path().join("appdata/sources.json"),
        home,
    }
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
    assert_eq!(c.sources, crate::sources::default_path(home));
}

// ---- Write commands -------------------------------------------------------------------------

/// A skill in the shared folder (`~/.skills`), on no harness yet, with Claude Code installed.
fn shared_skill(c: &Context, name: &str) -> PathBuf {
    fs::create_dir_all(c.home.join(".claude/skills")).unwrap();
    write_skill(&c.home.join(".skills"), name, name)
}

fn ledger_records(c: &Context) -> Vec<Value> {
    let v: Value = serde_json::from_str(&fs::read_to_string(&c.ledger).unwrap()).unwrap();
    v["records"].as_array().unwrap().clone()
}

#[test]
fn enable_dry_run_says_where_it_would_go_and_writes_nothing() {
    let t = TempDir::new().unwrap();
    let c = ctx(&t);
    shared_skill(&c, "pdf");
    let out = go(&c, &["enable", "pdf", "--harness", "claude-code", "--dry-run", "--json"]);
    assert_eq!(out.code, EXIT_OK, "{}", out.stderr);
    let v = json(&out);
    assert_eq!(v["schema"], 1);
    assert_eq!(v["dryRun"], true);
    assert_eq!(v["harnessId"], "claude-code");
    assert_eq!(v["mode"], "junction");
    assert_eq!(v["alreadyOn"], false);
    assert!(v["dest"].as_str().unwrap().ends_with("pdf"));
    assert!(!c.home.join(".claude/skills/pdf").exists());
    assert!(!c.ledger.exists());
}

#[test]
fn enable_links_the_skill_and_records_it() {
    let t = TempDir::new().unwrap();
    let c = ctx(&t);
    shared_skill(&c, "pdf");
    let out = go(&c, &["enable", "pdf", "--harness", "claude-code", "--json"]);
    assert_eq!(out.code, EXIT_OK, "{}", out.stderr);
    assert_eq!(json(&out)["dryRun"], false);
    assert!(c.home.join(".claude/skills/pdf/SKILL.md").exists());
    let records = ledger_records(&c);
    assert_eq!(records.len(), 1);
    assert_eq!(records[0]["harnessId"], "claude-code");
    // A second run finds it already on and changes nothing.
    let again = json(&go(&c, &["enable", "pdf", "--harness", "claude-code", "--json"]));
    assert_eq!(again["alreadyOn"], true);
}

#[test]
fn enable_takes_a_full_skill_path_too() {
    let t = TempDir::new().unwrap();
    let c = ctx(&t);
    let dir = shared_skill(&c, "pdf");
    let out = go(&c, &["enable", dir.to_str().unwrap(), "--harness", "claude-code", "--dry-run"]);
    assert_eq!(out.code, EXIT_OK, "{}", out.stderr);
    assert!(out.stdout.contains("Would turn on"), "{}", out.stdout);
}

#[test]
fn enable_refuses_a_harness_that_is_not_installed() {
    let t = TempDir::new().unwrap();
    let c = ctx(&t);
    shared_skill(&c, "pdf");
    for dry in [true, false] {
        let mut args = vec!["enable", "pdf", "--harness", "codex"];
        if dry {
            args.push("--dry-run");
        }
        let out = go(&c, &args);
        assert_eq!(out.code, EXIT_REFUSED, "dry={dry}");
        assert!(out.stderr.contains("does not look installed"), "{}", out.stderr);
    }
    assert!(!c.home.join(".codex").exists());
}

#[test]
fn enable_and_disable_need_a_skill_and_a_harness() {
    let t = TempDir::new().unwrap();
    let c = ctx(&t);
    shared_skill(&c, "pdf");
    assert_eq!(go(&c, &["enable", "pdf"]).code, EXIT_USAGE);
    assert_eq!(go(&c, &["enable", "--harness", "claude-code"]).code, EXIT_USAGE);
    assert_eq!(go(&c, &["disable", "pdf"]).code, EXIT_USAGE);
    let out = go(&c, &["enable", "nope", "--harness", "claude-code"]);
    assert_eq!(out.code, EXIT_USAGE);
    assert!(out.stderr.contains("nope"), "{}", out.stderr);
}

#[test]
fn a_name_shared_by_two_skills_must_be_given_as_a_path() {
    let t = TempDir::new().unwrap();
    let c = ctx(&t);
    shared_skill(&c, "pdf");
    write_skill(&c.home.join(".codex/skills"), "pdf-old", "pdf");
    let out = go(&c, &["enable", "pdf", "--harness", "claude-code", "--dry-run"]);
    assert_eq!(out.code, EXIT_USAGE);
    assert!(out.stderr.contains("pdf-old"), "should list both paths: {}", out.stderr);
}

#[test]
fn disable_dry_run_lists_what_it_would_remove() {
    let t = TempDir::new().unwrap();
    let c = ctx(&t);
    shared_skill(&c, "pdf");
    assert_eq!(go(&c, &["enable", "pdf", "--harness", "claude-code"]).code, EXIT_OK);
    let out = go(&c, &["disable", "pdf", "--harness", "claude-code", "--dry-run", "--json"]);
    assert_eq!(out.code, EXIT_OK, "{}", out.stderr);
    let v = json(&out);
    assert_eq!(v["dryRun"], true);
    assert_eq!(v["remove"].as_array().unwrap().len(), 1);
    assert!(c.home.join(".claude/skills/pdf").exists());
    assert_eq!(ledger_records(&c).len(), 1);
}

#[test]
fn disable_removes_the_link_keeps_the_skill_and_updates_the_record() {
    let t = TempDir::new().unwrap();
    let c = ctx(&t);
    let shared = shared_skill(&c, "pdf");
    go(&c, &["enable", "pdf", "--harness", "claude-code"]);
    let out = go(&c, &["disable", "pdf", "--harness", "claude-code", "--json"]);
    assert_eq!(out.code, EXIT_OK, "{}", out.stderr);
    assert_eq!(json(&out)["removed"], 1);
    assert!(!c.home.join(".claude/skills/pdf").exists());
    assert!(shared.join("SKILL.md").exists());
    assert!(ledger_records(&c).is_empty());
}

#[test]
fn disable_refuses_to_delete_the_only_copy() {
    let t = TempDir::new().unwrap();
    let c = ctx(&t);
    let only = write_skill(&c.home.join(".claude/skills"), "notes", "notes");
    for args in [vec!["disable", "notes", "--harness", "claude-code", "--dry-run"], vec!["disable", "notes", "--harness", "claude-code"]] {
        let out = go(&c, &args);
        assert_eq!(out.code, EXIT_REFUSED);
        assert!(out.stderr.contains("only copy"), "{}", out.stderr);
    }
    assert!(only.join("SKILL.md").exists());
}

/// A skill folder outside the home, standing in for a download.
fn source_skill(t: &TempDir, name: &str) -> PathBuf {
    write_skill(&t.path().join("download"), name, name)
}

#[test]
fn install_dry_run_shows_the_skill_and_copies_nothing() {
    let t = TempDir::new().unwrap();
    let c = ctx(&t);
    fs::create_dir_all(c.home.join(".claude/skills")).unwrap();
    let src = source_skill(&t, "csv-cleaner");
    let out = go(&c, &["install", src.to_str().unwrap(), "--harness", "claude-code", "--dry-run", "--json"]);
    assert_eq!(out.code, EXIT_OK, "{}", out.stderr);
    let v = json(&out);
    assert_eq!(v["dryRun"], true);
    assert_eq!(v["skills"][0]["name"], "csv-cleaner");
    assert_eq!(v["skills"][0]["status"], "fresh");
    assert_eq!(v["harnesses"], serde_json::json!(["claude-code"]));
    assert!(!c.home.join(".skills").exists());
    assert!(!c.home.join(".claude/skills/csv-cleaner").exists());
}

#[test]
fn install_copies_into_the_shared_folder_and_links_it() {
    let t = TempDir::new().unwrap();
    let c = ctx(&t);
    fs::create_dir_all(c.home.join(".claude/skills")).unwrap();
    let src = source_skill(&t, "csv-cleaner");
    let out = go(&c, &["install", src.to_str().unwrap(), "--harness", "claude-code", "--json"]);
    assert_eq!(out.code, EXIT_OK, "{}", out.stderr);
    let v = json(&out);
    assert_eq!(v["dryRun"], false);
    assert_eq!(v["name"], "csv-cleaner");
    assert_eq!(v["harnesses"][0]["ok"], true);
    assert!(c.home.join(".skills/csv-cleaner/SKILL.md").exists());
    assert!(c.home.join(".claude/skills/csv-cleaner/SKILL.md").exists());
}

#[test]
fn install_reports_a_harness_that_could_not_take_it_with_exit_1() {
    let t = TempDir::new().unwrap();
    let c = ctx(&t);
    fs::create_dir_all(c.home.join(".claude/skills")).unwrap();
    let src = source_skill(&t, "csv-cleaner");
    let out = go(&c, &["install", src.to_str().unwrap(), "--harness", "claude-code", "--harness", "codex", "--json"]);
    assert_eq!(out.code, EXIT_ISSUES, "{}", out.stdout);
    let v = json(&out);
    let codex = v["harnesses"].as_array().unwrap().iter().find(|h| h["harnessId"] == "codex").unwrap();
    assert_eq!(codex["ok"], false);
    assert!(c.home.join(".claude/skills/csv-cleaner").exists());
}

#[test]
fn install_needs_a_source_and_a_harness() {
    let t = TempDir::new().unwrap();
    let c = ctx(&t);
    let src = source_skill(&t, "csv-cleaner");
    assert_eq!(go(&c, &["install"]).code, EXIT_USAGE);
    assert_eq!(go(&c, &["install", src.to_str().unwrap()]).code, EXIT_USAGE);
    assert_eq!(go(&c, &["install", src.to_str().unwrap(), "--harness", "nope"]).code, EXIT_USAGE);
}

#[test]
fn dry_run_is_only_for_write_commands() {
    let t = TempDir::new().unwrap();
    assert_eq!(go(&ctx(&t), &["scan", "--dry-run"]).code, EXIT_USAGE);
}

#[test]
fn help_documents_the_write_commands() {
    let t = TempDir::new().unwrap();
    let out = go(&ctx(&t), &["--help"]);
    for word in ["enable", "disable", "install", "--dry-run", "4 "] {
        assert!(out.stdout.contains(word), "help is missing {word}: {}", out.stdout);
    }
}

// ---- The Ferrule skill (skills/ferrule/SKILL.md) -------------------------------------------

/// Every `ferrule-cli ...` line in the skill's code blocks, as arguments.
fn skill_examples() -> Vec<Vec<String>> {
    let text = include_str!("../../skills/ferrule/SKILL.md");
    let mut in_code = false;
    let mut out = Vec::new();
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            in_code = !in_code;
            continue;
        }
        let line = line.trim();
        if in_code && let Some(rest) = line.strip_prefix("ferrule-cli ") {
            let rest = rest.split(" #").next().unwrap_or(rest);
            out.push(rest.split_whitespace().map(String::from).collect());
        }
    }
    out
}

#[test]
fn every_command_the_skill_shows_is_one_the_cli_accepts() {
    let examples = skill_examples();
    for args in &examples {
        let ok = matches!(args.first().map(String::as_str), Some("--help" | "--version")) || parse(args).is_ok();
        assert!(ok, "the skill shows a command the CLI rejects: ferrule-cli {}", args.join(" "));
    }
    for cmd in ["scan", "list", "doctor", "enable", "disable", "install"] {
        assert!(examples.iter().any(|a| a[0] == cmd), "the skill never shows `ferrule-cli {cmd}`");
    }
    for write in ["enable", "disable", "install"] {
        assert!(
            examples.iter().any(|a| a[0] == write && a.iter().any(|x| x == "--dry-run")),
            "the skill never shows {write} with --dry-run"
        );
    }
}

#[test]
fn the_skill_has_a_name_and_a_when_to_use_description() {
    let text = include_str!("../../skills/ferrule/SKILL.md").replace("\r\n", "\n");
    let front = text.strip_prefix("---\n").and_then(|t| t.split("\n---\n").next()).expect("frontmatter");
    assert!(front.lines().any(|l| l == "name: ferrule"), "{front}");
    let desc = front.lines().find_map(|l| l.strip_prefix("description: ")).expect("description");
    assert!(desc.starts_with("Use when"), "{desc}");
    assert!(desc.len() <= 1024);
}

#[test]
fn install_dry_run_says_which_harnesses_would_refuse() {
    let t = TempDir::new().unwrap();
    let c = ctx(&t);
    fs::create_dir_all(c.home.join(".claude")).unwrap();
    let src = source_skill(&t, "csv-cleaner");
    let out = go(&c, &["install", src.to_str().unwrap(), "--harness", "claude-code", "--harness", "codex", "--dry-run", "--json"]);
    assert_eq!(out.code, EXIT_ISSUES, "a dry run that would end in exit 1 says so: {}", out.stdout);
    let v = json(&out);
    let checks = v["harnessChecks"].as_array().unwrap();
    assert_eq!(checks[0]["harnessId"], "claude-code");
    assert_eq!(checks[0]["ok"], true);
    assert_eq!(checks[1]["harnessId"], "codex");
    assert_eq!(checks[1]["ok"], false);
    assert!(checks[1]["error"].as_str().unwrap().contains("does not look installed"));
    let text = go(&c, &["install", src.to_str().unwrap(), "--harness", "codex", "--dry-run"]);
    assert!(text.stdout.contains("does not look installed"), "{}", text.stdout);
    assert!(!c.home.join(".codex").exists());
}
