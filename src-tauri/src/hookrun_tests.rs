use super::*;
use crate::autoconf::{AutoConfig, HarnessAuto, TriggerFile};
use crate::matcher::Triggers;
use std::fs;
use std::path::Path;
use tempfile::TempDir;

struct Fx {
    data: TempDir,
    skills: TempDir,
}

fn write(dir: &Path, rel: &str, body: &str) {
    let p = dir.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, body).unwrap();
}

impl Fx {
    fn new() -> Fx {
        let fx = Fx { data: TempDir::new().unwrap(), skills: TempDir::new().unwrap() };
        write(
            fx.skills.path(),
            "pdf/SKILL.md",
            "---\nname: pdf\ndescription: Reads PDF files, extracts text and tables, fills in forms, and merges or splits documents.\n---\nPDFBODYWORD read with pypdf.\n",
        );
        write(
            fx.skills.path(),
            "docx/SKILL.md",
            "---\nname: docx\ndescription: Creates and edits Word documents with tracked changes, comments and formatting.\n---\nDOCXBODYWORD\n",
        );
        write(
            fx.skills.path(),
            "systematic-debugging/SKILL.md",
            "---\nname: systematic-debugging\ndescription: Use when encountering any bug, test failure, or unexpected behavior, before proposing fixes.\n---\nDEBUGBODYWORD\n",
        );
        fx.config(true);
        fx
    }

    fn config(&self, enabled: bool) {
        let mut cfg = AutoConfig::default();
        cfg.harnesses.insert("claude-code".into(), HarnessAuto { enabled, skills_dir: self.skills.path().to_string_lossy().into_owned() });
        crate::autoconf::save_config(self.data.path(), &cfg).unwrap();
    }

    fn triggers(&self, name: &str, t: Triggers) {
        let mut file = crate::autoconf::load_triggers(self.data.path()).unwrap();
        file.skills.insert(name.to_lowercase(), t);
        crate::autoconf::save_triggers(self.data.path(), &file).unwrap();
    }

    fn run(&self, prompt: &str, session: Option<&str>) -> Option<String> {
        self.run_at(prompt, session, 1_000_000)
    }

    fn run_at(&self, prompt: &str, session: Option<&str>, now: u64) -> Option<String> {
        let mut v = serde_json::json!({ "prompt": prompt, "hook_event_name": "UserPromptSubmit", "cwd": "C:/x" });
        if let Some(s) = session {
            v["session_id"] = s.into();
        }
        run(&v.to_string(), self.data.path(), "claude-code", now)
    }
}

fn context(out: &str) -> String {
    let v: serde_json::Value = serde_json::from_str(out).expect("hook output is JSON");
    assert_eq!(v["hookSpecificOutput"]["hookEventName"], "UserPromptSubmit");
    v["hookSpecificOutput"]["additionalContext"].as_str().unwrap().to_string()
}

const PDF_PROMPT: &str = "extract the text and tables from this pdf and fill the forms";

#[test]
fn a_matching_prompt_loads_the_skill_text_and_says_where_it_lives() {
    let fx = Fx::new();
    let ctx = context(&fx.run(PDF_PROMPT, None).expect("a match"));
    assert!(ctx.contains("PDFBODYWORD"), "{ctx}");
    assert!(ctx.contains("pdf") && ctx.contains("SKILL.md"), "{ctx}");
    assert!(!ctx.contains("DOCXBODYWORD") && !ctx.contains("DEBUGBODYWORD"));
}

#[test]
fn a_prompt_that_matches_nothing_adds_nothing() {
    let fx = Fx::new();
    assert!(fx.run("what is the weather today", None).is_none());
    assert!(fx.run("", None).is_none());
}

#[test]
fn it_fails_open_on_anything_odd() {
    let fx = Fx::new();
    let d = fx.data.path();
    assert!(run("not json", d, "claude-code", 1).is_none());
    assert!(run("{}", d, "claude-code", 1).is_none());
    assert!(run("{\"prompt\": 5}", d, "claude-code", 1).is_none());
    assert!(run(&serde_json::json!({"prompt": PDF_PROMPT}).to_string(), d, "opencode", 1).is_none(), "no config for that harness");
    let empty = TempDir::new().unwrap();
    assert!(run(&serde_json::json!({"prompt": PDF_PROMPT}).to_string(), empty.path(), "claude-code", 1).is_none(), "no config at all");
}

#[test]
fn it_is_silent_when_the_harness_is_switched_off() {
    let fx = Fx::new();
    fx.config(false);
    assert!(fx.run(PDF_PROMPT, None).is_none());
}

#[test]
fn it_is_silent_when_the_skills_folder_is_gone() {
    let fx = Fx::new();
    let mut cfg = AutoConfig::default();
    cfg.harnesses.insert("claude-code".into(), HarnessAuto { enabled: true, skills_dir: "C:/definitely/not/here".into() });
    crate::autoconf::save_config(fx.data.path(), &cfg).unwrap();
    assert!(fx.run(PDF_PROMPT, None).is_none());
}

#[test]
fn a_persons_own_keyword_loads_a_skill_its_description_would_not() {
    let fx = Fx::new();
    assert!(fx.run("open it in acrobat", None).is_none());
    fx.triggers("PDF", Triggers { keywords: vec!["acrobat".into()], ..Triggers::default() });
    let ctx = context(&fx.run("open it in acrobat", None).expect("keyword match"));
    assert!(ctx.contains("PDFBODYWORD"));
}

#[test]
fn a_muted_skill_stays_quiet() {
    let fx = Fx::new();
    fx.triggers("pdf", Triggers { muted: true, ..Triggers::default() });
    assert!(fx.run(PDF_PROMPT, None).is_none());
}

#[test]
fn a_loose_match_is_only_a_suggestion_without_the_skill_text() {
    let fx = Fx::new();
    let ctx = context(&fx.run("can you merge these documents", None).expect("a suggestion"));
    assert!(ctx.contains("pdf"));
    assert!(!ctx.contains("PDFBODYWORD"), "a suggestion must not load the body");
}

#[test]
fn the_same_skill_is_not_loaded_again_in_the_same_session_until_much_later() {
    let fx = Fx::new();
    assert!(fx.run(PDF_PROMPT, Some("s1")).is_some());
    assert!(fx.run(PDF_PROMPT, Some("s1")).is_none(), "already loaded");
    // Eight prompts later the text may have scrolled out of reach, so it loads again.
    for _ in 0..7 {
        assert!(fx.run("thanks", Some("s1")).is_none());
    }
    assert!(fx.run(PDF_PROMPT, Some("s1")).is_some());
}

#[test]
fn another_session_gets_its_own_copy() {
    let fx = Fx::new();
    assert!(fx.run(PDF_PROMPT, Some("s1")).is_some());
    assert!(fx.run(PDF_PROMPT, Some("s2")).is_some());
}

#[test]
fn a_prompt_without_a_session_always_loads() {
    let fx = Fx::new();
    assert!(fx.run(PDF_PROMPT, None).is_some());
    assert!(fx.run(PDF_PROMPT, None).is_some());
}

#[test]
fn old_sessions_are_forgotten() {
    let fx = Fx::new();
    fx.run_at(PDF_PROMPT, Some("old"), 1_000);
    fx.run_at(PDF_PROMPT, Some("new"), 1_000 + 10 * 86_400);
    let state = fs::read_to_string(fx.data.path().join("hook-state.json")).unwrap();
    assert!(!state.contains("\"old\""), "{state}");
    assert!(state.contains("\"new\""));
}

#[test]
fn a_huge_skill_is_cut_with_a_note() {
    let fx = Fx::new();
    let body = "word ".repeat(40_000);
    write(fx.skills.path(), "pdf/SKILL.md", &format!("---\nname: pdf\ndescription: Reads PDF files, extracts text and tables, fills in forms.\n---\n{body}"));
    let ctx = context(&fx.run(PDF_PROMPT, None).unwrap());
    assert!(ctx.len() < 60_000, "{} bytes", ctx.len());
    assert!(ctx.to_lowercase().contains("cut"), "the note says it was shortened");
}

#[test]
fn folders_without_a_readable_skill_are_skipped() {
    let fx = Fx::new();
    fs::create_dir_all(fx.skills.path().join("empty")).unwrap();
    write(fx.skills.path(), "notes.txt", "not a folder");
    fs::write(fx.skills.path().join("binary").join("x"), "").ok();
    write(fx.skills.path(), "bad/SKILL.md", "\u{0}\u{1}");
    assert!(fx.run(PDF_PROMPT, None).is_some());
}

#[test]
fn it_never_writes_into_the_skills_folder() {
    let fx = Fx::new();
    let before: Vec<_> = walk(fx.skills.path());
    fx.run(PDF_PROMPT, Some("s"));
    assert_eq!(walk(fx.skills.path()), before);
}

fn walk(p: &Path) -> Vec<String> {
    let mut out = Vec::new();
    for e in fs::read_dir(p).unwrap().flatten() {
        out.push(e.path().to_string_lossy().into_owned());
        if e.path().is_dir() {
            out.extend(walk(&e.path()));
        }
    }
    out.sort();
    out
}

#[test]
fn the_triggers_file_roundtrips_and_a_missing_one_is_empty() {
    let d = TempDir::new().unwrap();
    assert_eq!(crate::autoconf::load_triggers(d.path()).unwrap(), TriggerFile::default());
    let mut f = TriggerFile::default();
    f.skills.insert("pdf".into(), Triggers { keywords: vec!["a".into()], regex: vec!["b".into()], globs: vec!["*.c".into()], muted: true });
    crate::autoconf::save_triggers(d.path(), &f).unwrap();
    assert_eq!(crate::autoconf::load_triggers(d.path()).unwrap(), f);
}

#[test]
fn a_corrupt_triggers_file_is_an_error_not_silently_reset() {
    let d = TempDir::new().unwrap();
    fs::write(d.path().join("triggers.json"), "{ nope").unwrap();
    assert!(crate::autoconf::load_triggers(d.path()).is_err());
    // The hook itself carries on without it.
    let fx = Fx::new();
    fs::write(fx.data.path().join("triggers.json"), "{ nope").unwrap();
    assert!(fx.run(PDF_PROMPT, None).is_some());
}
