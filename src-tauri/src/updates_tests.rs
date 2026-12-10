use super::*;
use crate::harness::registry;
use crate::installer::{self, Fetch, GitHost, InstallRequest, Limits};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use tempfile::TempDir;

// ---- deciding from hashes ----

fn h<'a>(recorded_tree: Option<&'a str>, recorded_md: &'a str, local: (&'a str, &'a str), remote: (&'a str, &'a str)) -> Hashes<'a> {
    Hashes { recorded_tree, recorded_md, local_tree: local.0, local_md: local.1, remote_tree: remote.0, remote_md: remote.1 }
}

#[test]
fn nothing_changed_anywhere_is_up_to_date() {
    assert_eq!(decide(&h(Some("T"), "M", ("T", "M"), ("T", "M"))), Verdict { upstream: false, local: false });
}

#[test]
fn a_change_upstream_with_no_edit_here_is_an_update() {
    assert_eq!(decide(&h(Some("T"), "M", ("T", "M"), ("T2", "M"))), Verdict { upstream: true, local: false });
}

#[test]
fn an_edit_here_with_nothing_new_upstream_is_not_an_update() {
    assert_eq!(decide(&h(Some("T"), "M", ("L", "LM"), ("T", "M"))), Verdict { upstream: false, local: true });
}

#[test]
fn an_edit_here_and_a_change_upstream_are_both_reported() {
    assert_eq!(decide(&h(Some("T"), "M", ("L", "LM"), ("T2", "M2"))), Verdict { upstream: true, local: true });
}

#[test]
fn a_local_copy_that_already_matches_upstream_needs_nothing() {
    assert_eq!(decide(&h(Some("T"), "M", ("T2", "M2"), ("T2", "M2"))), Verdict { upstream: false, local: false });
}

#[test]
fn old_records_without_a_folder_hash_fall_back_to_skill_md() {
    // Only a script changed upstream, and SKILL.md here is as installed: an update.
    assert_eq!(decide(&h(None, "M", ("T", "M"), ("T2", "M"))), Verdict { upstream: true, local: false });
    // SKILL.md was edited here and upstream is as installed: no update, a local change.
    assert_eq!(decide(&h(None, "M", ("L", "LM"), ("T", "M"))), Verdict { upstream: false, local: true });
    // SKILL.md changed upstream too.
    assert_eq!(decide(&h(None, "M", ("L", "LM"), ("T2", "M2"))), Verdict { upstream: true, local: true });
}

// ---- against real git repos on disk ----

struct Fx {
    hosts: TempDir,
    home: TempDir,
    work: TempDir,
}

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .current_dir(dir)
        .args(["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false"])
        .args(args)
        .output()
        .expect("git must be installed to run these tests");
    assert!(out.status.success(), "git {args:?} failed: {}", String::from_utf8_lossy(&out.stderr));
}

fn write(root: &Path, rel: &str, body: &str) {
    let p = root.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, body).unwrap();
}

const PDF_MD: &str = "---\nname: pdf\ndescription: reads pdfs\n---\nbody\n";

impl Fx {
    fn new() -> Fx {
        let f = Fx { hosts: TempDir::new().unwrap(), home: TempDir::new().unwrap(), work: TempDir::new().unwrap() };
        fs::create_dir_all(f.home.path().join(".claude")).unwrap();
        fs::create_dir_all(f.home.path().join(".gemini")).unwrap();
        f
    }
    fn fetch(&self) -> Fetch {
        let host = GitHost { base: format!("file:///{}", self.hosts.path().to_string_lossy().replace('\\', "/")), protocol: "file".into() };
        Fetch { host, work_dir: self.work.path().to_path_buf(), limits: Limits::default() }
    }
    fn repo_dir(&self, owner: &str, repo: &str) -> PathBuf {
        self.hosts.path().join(owner).join(format!("{repo}.git"))
    }
    fn repo(&self, owner: &str, repo: &str, files: &[(&str, &str)]) {
        let dir = self.repo_dir(owner, repo);
        fs::create_dir_all(&dir).unwrap();
        git(&dir, &["init", "-q", "-b", "main"]);
        for (rel, body) in files {
            write(&dir, rel, body);
        }
        git(&dir, &["add", "-A"]);
        git(&dir, &["commit", "-q", "-m", "init"]);
    }
    /// A new commit upstream: writes `files`, deletes `gone`.
    fn push(&self, owner: &str, repo: &str, files: &[(&str, &str)], gone: &[&str]) {
        let dir = self.repo_dir(owner, repo);
        for (rel, body) in files {
            write(&dir, rel, body);
        }
        for rel in gone {
            let p = dir.join(rel);
            if p.is_dir() { fs::remove_dir_all(p).unwrap() } else { fs::remove_file(p).unwrap() }
        }
        git(&dir, &["add", "-A"]);
        git(&dir, &["commit", "-q", "-m", "change"]);
    }
    fn shared(&self) -> PathBuf {
        self.home.path().join(".skills")
    }
    fn sources_path(&self) -> PathBuf {
        self.home.path().join("appdata").join("sources.json")
    }
    fn ledger_path(&self) -> PathBuf {
        self.home.path().join("appdata").join("deployments.json")
    }
    fn install(&self, input: &str, harnesses: &[&str]) -> installer::InstallResult {
        let defs = registry(self.home.path());
        let (shared, ledger, sources) = (self.shared(), self.ledger_path(), self.sources_path());
        let req = InstallRequest { input: input.into(), harness_ids: harnesses.iter().map(|s| s.to_string()).collect(), ..Default::default() };
        let r = installer::install(&self.fetch(), &defs, &req, &installer::Paths { shared_dir: &shared, ledger: &ledger, sources: &sources }).unwrap();
        assert!(r.harnesses.iter().all(|h| h.ok), "{:?}", r.harnesses);
        r
    }
    fn records(&self) -> Vec<sources::Record> {
        sources::load(&self.sources_path()).unwrap()
    }
    fn check(&self) -> Vec<UpdateStatus> {
        check(&self.fetch(), &self.records())
    }
    fn apply(&self, skill_id: &str, overwrite_local: bool) -> Result<Applied, String> {
        apply(&self.fetch(), skill_id, overwrite_local, &self.sources_path(), &self.ledger_path())
    }
    fn work_is_clean(&self) -> bool {
        fs::read_dir(self.work.path()).unwrap().next().is_none()
    }
}

fn read(p: PathBuf) -> String {
    fs::read_to_string(p).unwrap()
}

#[test]
fn a_fresh_install_is_up_to_date_and_leaves_no_checkout_behind() {
    let fx = Fx::new();
    fx.repo("acme", "tools", &[("skills/pdf/SKILL.md", PDF_MD)]);
    let r = fx.install("acme/tools", &["claude-code"]);
    let st = fx.check();
    assert_eq!(st.len(), 1);
    assert_eq!(st[0].skill_id, r.skill_id);
    assert_eq!(st[0].state, UpdateState::UpToDate, "{:?}", st[0].message);
    assert!(!st[0].local_changes);
    assert!(fx.work_is_clean());
}

#[test]
fn a_change_upstream_is_found_and_applying_it_reaches_every_harness() {
    let fx = Fx::new();
    fx.repo("acme", "tools", &[("skills/pdf/SKILL.md", PDF_MD), ("skills/pdf/old.txt", "old\n")]);
    let r = fx.install("acme/tools", &["claude-code", "antigravity"]);
    let new_md = "---\nname: pdf\ndescription: reads pdfs, better\n---\nnew body\n";
    fx.push("acme", "tools", &[("skills/pdf/SKILL.md", new_md), ("skills/pdf/new.txt", "new\n")], &["skills/pdf/old.txt"]);

    let st = fx.check();
    assert_eq!(st[0].state, UpdateState::Available);
    assert!(!st[0].local_changes);

    let done = fx.apply(&r.skill_id, false).unwrap();
    assert!(done.failed.is_empty(), "{:?}", done.failed);
    assert_eq!(done.refreshed.len(), 1, "the Antigravity copy is refreshed");
    // The shared copy mirrors upstream, files removed upstream included.
    let shared = fx.shared().join("pdf");
    assert_eq!(read(shared.join("SKILL.md")), new_md);
    assert!(shared.join("new.txt").is_file());
    assert!(!shared.join("old.txt").exists());
    // Claude Code links to the shared copy; Antigravity has its own copy, refreshed.
    assert_eq!(read(fx.home.path().join(".claude/skills/pdf/SKILL.md")), new_md);
    assert_eq!(read(fx.home.path().join(".gemini/config/skills/pdf/SKILL.md")), new_md);
    assert!(!fx.home.path().join(".gemini/config/skills/pdf/old.txt").exists());

    let rec = &fx.records()[0];
    assert_eq!(rec.tree_hash.as_deref(), Some(linker::tree_hash(&shared).unwrap().as_str()));
    assert_eq!(rec.content_hash, crate::manage::skill_md_hash(&shared).unwrap());
    assert!(rec.updated_at.is_some());
    assert_eq!(fx.check()[0].state, UpdateState::UpToDate);
    assert!(fx.work_is_clean());
}

#[test]
fn an_edit_here_with_nothing_new_upstream_is_up_to_date_but_flagged() {
    let fx = Fx::new();
    fx.repo("acme", "tools", &[("skills/pdf/SKILL.md", PDF_MD)]);
    fx.install("acme/tools", &["claude-code"]);
    fs::write(fx.shared().join("pdf/SKILL.md"), "---\nname: pdf\ndescription: mine\n---\nbody\n").unwrap();
    let st = fx.check();
    assert_eq!(st[0].state, UpdateState::UpToDate);
    assert!(st[0].local_changes);
}

#[test]
fn an_update_over_an_edit_here_needs_the_overwrite_flag() {
    let fx = Fx::new();
    fx.repo("acme", "tools", &[("skills/pdf/SKILL.md", PDF_MD)]);
    let r = fx.install("acme/tools", &["claude-code"]);
    let mine = "---\nname: pdf\ndescription: mine\n---\nbody\n";
    fs::write(fx.shared().join("pdf/SKILL.md"), mine).unwrap();
    fx.push("acme", "tools", &[("skills/pdf/SKILL.md", "---\nname: pdf\ndescription: theirs\n---\nbody\n")], &[]);

    let st = fx.check();
    assert_eq!(st[0].state, UpdateState::Available);
    assert!(st[0].local_changes);

    let err = fx.apply(&r.skill_id, false).unwrap_err();
    assert!(err.contains("changed"), "got: {err}");
    assert_eq!(read(fx.shared().join("pdf/SKILL.md")), mine, "nothing is written without the flag");

    fx.apply(&r.skill_id, true).unwrap();
    assert!(read(fx.shared().join("pdf/SKILL.md")).contains("theirs"));
}

#[test]
fn a_skill_gone_from_its_repo_is_unavailable_and_left_alone() {
    let fx = Fx::new();
    fx.repo("acme", "tools", &[("skills/pdf/SKILL.md", PDF_MD), ("README.md", "r\n")]);
    let r = fx.install("acme/tools", &["claude-code"]);
    fx.push("acme", "tools", &[], &["skills/pdf"]);
    let st = fx.check();
    assert_eq!(st[0].state, UpdateState::Unavailable);
    assert!(st[0].message.as_deref().unwrap_or("").contains("skills/pdf"), "{:?}", st[0].message);
    assert!(fx.apply(&r.skill_id, true).is_err());
    assert_eq!(read(fx.shared().join("pdf/SKILL.md")), PDF_MD);
}

#[test]
fn a_repo_that_is_gone_is_unavailable_with_the_reason() {
    let fx = Fx::new();
    fx.repo("acme", "tools", &[("skills/pdf/SKILL.md", PDF_MD)]);
    fx.install("acme/tools", &["claude-code"]);
    fs::remove_dir_all(fx.repo_dir("acme", "tools")).unwrap();
    let st = fx.check();
    assert_eq!(st[0].state, UpdateState::Unavailable);
    assert!(st[0].message.as_deref().unwrap_or("").contains("acme/tools"), "{:?}", st[0].message);
    assert!(fx.work_is_clean());
}

#[test]
fn a_root_skill_on_a_named_branch_is_checked_on_that_branch() {
    let fx = Fx::new();
    fx.repo("acme", "solo", &[("SKILL.md", "---\nname: solo\ndescription: d\n---\nx\n")]);
    git(&fx.repo_dir("acme", "solo"), &["checkout", "-q", "-b", "dev"]);
    let r = fx.install("https://github.com/acme/solo/tree/dev", &["claude-code"]);
    fx.push("acme", "solo", &[("SKILL.md", "---\nname: solo\ndescription: d\n---\ndev change\n")], &[]);
    assert_eq!(fx.check()[0].state, UpdateState::Available);
    fx.apply(&r.skill_id, false).unwrap();
    assert!(read(fx.shared().join("solo/SKILL.md")).contains("dev change"));
}

#[test]
fn skills_installed_from_this_pc_are_not_checked() {
    let fx = Fx::new();
    let local = TempDir::new().unwrap();
    write(&local.path().join("pdf"), "SKILL.md", PDF_MD);
    fx.install(&local.path().join("pdf").to_string_lossy(), &["claude-code"]);
    assert_eq!(fx.records().len(), 1);
    assert!(fx.check().is_empty());
}

#[test]
fn applying_an_unknown_or_current_skill_is_a_plain_error() {
    let fx = Fx::new();
    fx.repo("acme", "tools", &[("skills/pdf/SKILL.md", PDF_MD)]);
    let r = fx.install("acme/tools", &["claude-code"]);
    assert!(fx.apply("C:/nowhere/x", false).unwrap_err().contains("not installed from GitHub"));
    assert!(fx.apply(&r.skill_id, false).unwrap_err().contains("up to date"));
}

#[test]
fn status_json_is_camel_case_with_kebab_states() {
    let s = UpdateStatus {
        skill_id: "C:/s/a".into(),
        source: "https://github.com/o/r".into(),
        state: UpdateState::UpToDate,
        local_changes: true,
        message: None,
    };
    let v = serde_json::to_value(&s).unwrap();
    assert_eq!(v["skillId"], "C:/s/a");
    assert_eq!(v["state"], "up-to-date");
    assert_eq!(v["localChanges"], true);
}
