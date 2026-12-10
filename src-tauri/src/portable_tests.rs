use super::*;
use crate::harness::registry;
use crate::installer::{Fetch, GitHost, Limits};
use crate::matcher::Triggers;
use crate::{autoconf, ledger, manage, scan, sources};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use tempfile::TempDir;

const PDF_MD: &str = "---\nname: pdf\ndescription: reads pdfs\n---\nbody\n";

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

impl Fx {
    fn new(harness_dirs: &[&str]) -> Fx {
        let f = Fx { hosts: TempDir::new().unwrap(), home: TempDir::new().unwrap(), work: TempDir::new().unwrap() };
        for d in harness_dirs {
            fs::create_dir_all(f.home.path().join(d)).unwrap();
        }
        f
    }
    fn p(&self) -> &Path {
        self.home.path()
    }
    fn fetch(&self) -> Fetch {
        let host = GitHost { base: format!("file:///{}", self.hosts.path().to_string_lossy().replace('\\', "/")), protocol: "file".into() };
        Fetch { host, work_dir: self.work.path().to_path_buf(), limits: Limits::default() }
    }
    fn repo(&self, owner: &str, repo: &str, files: &[(&str, &str)]) -> String {
        let dir = self.hosts.path().join(owner).join(format!("{repo}.git"));
        fs::create_dir_all(&dir).unwrap();
        git(&dir, &["init", "-q", "-b", "main"]);
        for (rel, body) in files {
            let p = dir.join(rel);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, body).unwrap();
        }
        git(&dir, &["add", "-A"]);
        git(&dir, &["commit", "-q", "-m", "init"]);
        format!("{owner}/{repo}")
    }
    fn paths(&self) -> Paths {
        let store = self.p().join("appdata");
        Paths {
            shared: self.p().join(".skills"),
            ledger: store.join("deployments.json"),
            sources: store.join("sources.json"),
            ferrule_dir: store.clone(),
        }
    }
    fn defs(&self) -> Vec<crate::harness::HarnessDef> {
        registry(self.p())
    }
    fn dir_of(&self, id: &str) -> PathBuf {
        self.defs().into_iter().find(|d| d.id == id).unwrap().skills_dir.unwrap()
    }
    fn shared_skill(&self, folder: &str) -> PathBuf {
        let s = self.p().join(".skills").join(folder);
        fs::create_dir_all(&s).unwrap();
        fs::write(s.join("SKILL.md"), format!("---\nname: {folder}\ndescription: d\n---\nb\n")).unwrap();
        s
    }
    fn deploy(&self, skill: &Path, harness: &str) {
        manage::enable_recorded(&self.defs(), skill, harness, &self.paths().ledger).unwrap();
    }
    fn skills(&self) -> Vec<crate::library::Skill> {
        scan::scan_defs(self.defs()).skills
    }
    fn export(&self) -> ExportFile {
        let p = self.paths();
        export(&self.skills(), &sources::load(&p.sources).unwrap(), &autoconf::load_triggers(&p.ferrule_dir).unwrap())
    }
}

fn item(name: &str, folder: &str, source: Option<&str>, harnesses: &[&str]) -> ExportSkill {
    ExportSkill {
        name: name.into(),
        folder: folder.into(),
        source: source.map(str::to_string),
        harnesses: harnesses.iter().map(|s| s.to_string()).collect(),
    }
}

fn file(skills: Vec<ExportSkill>) -> ExportFile {
    ExportFile { version: 1, exported_at: "2026-12-10T00:00:00Z".into(), skills, triggers: Default::default() }
}

fn kw(words: &[&str]) -> Triggers {
    Triggers { keywords: words.iter().map(|s| s.to_string()).collect(), ..Default::default() }
}

// ---- export ----

#[test]
fn export_lists_each_skill_with_its_harnesses_source_and_rules() {
    let fx = Fx::new(&[".claude", ".codex"]);
    let repo = fx.repo("acme", "tools", &[("skills/pdf/SKILL.md", PDF_MD)]);
    let defs = fx.defs();
    let p = fx.paths();
    let req = crate::installer::InstallRequest { input: repo, harness_ids: vec!["claude-code".into(), "codex".into()], ..Default::default() };
    crate::installer::install(&fx.fetch(), &defs, &req, &crate::installer::Paths { shared_dir: &p.shared, ledger: &p.ledger, sources: &p.sources }).unwrap();
    let local = fx.shared_skill("notes");
    fx.deploy(&local, "claude-code");
    let mut t = autoconf::TriggerFile::default();
    t.skills.insert("pdf".into(), kw(&["invoice"]));
    autoconf::save_triggers(&p.ferrule_dir, &t).unwrap();

    let out = fx.export();

    assert_eq!(out.version, 1);
    let pdf = out.skills.iter().find(|s| s.folder == "pdf").unwrap();
    assert_eq!(pdf.harnesses, ["claude-code", "codex"]);
    assert!(pdf.source.as_deref().unwrap().contains("acme/tools"));
    let notes = out.skills.iter().find(|s| s.folder == "notes").unwrap();
    assert_eq!(notes.source, None);
    assert_eq!(notes.harnesses, ["claude-code"]);
    assert_eq!(out.triggers.get("pdf"), Some(&kw(&["invoice"])));
    let text = serde_json::to_string(&out).unwrap();
    assert!(!text.contains(&fx.p().to_string_lossy().replace('\\', "\\\\").to_string()), "no local paths in the file");
}

// ---- plan ----

#[test]
fn the_plan_says_what_each_skill_needs() {
    let fx = Fx::new(&[".claude", ".codex"]);
    let linked = fx.shared_skill("linked");
    fx.deploy(&linked, "claude-code");
    fx.shared_skill("unlinked");
    let f = file(vec![
        item("linked", "linked", None, &["claude-code"]),
        item("unlinked", "unlinked", None, &["codex"]),
        item("pdf", "pdf", Some("acme/tools"), &["claude-code"]),
        item("gone", "gone", None, &["claude-code"]),
    ]);

    let plan = plan(&fx.defs(), &f, &fx.skills(), &fx.paths().shared);
    let actions: Vec<(&str, Action)> = plan.iter().map(|i| (i.folder.as_str(), i.action)).collect();
    assert_eq!(
        actions,
        [("linked", Action::Present), ("unlinked", Action::Link), ("pdf", Action::Install), ("gone", Action::Missing)]
    );
    assert_eq!(plan[1].harnesses, ["codex"]);
}

#[test]
fn harnesses_this_pc_does_not_have_are_set_aside() {
    let fx = Fx::new(&[".claude"]);
    fx.shared_skill("tool");
    let plan = plan(&fx.defs(), &file(vec![item("tool", "tool", None, &["claude-code", "codex"])]), &fx.skills(), &fx.paths().shared);
    assert_eq!(plan[0].harnesses, ["claude-code"]);
    assert_eq!(plan[0].not_here, ["codex"]);
}

// ---- apply ----

#[test]
fn applying_links_installs_and_reports_what_could_not_be_done() {
    let fx = Fx::new(&[".claude", ".codex"]);
    let repo = fx.repo("acme", "tools", &[("skills/pdf/SKILL.md", PDF_MD)]);
    let unlinked = fx.shared_skill("unlinked");
    let f = file(vec![
        item("unlinked", "unlinked", None, &["codex"]),
        item("pdf", "pdf", Some(&repo), &["claude-code", "codex"]),
        item("gone", "gone", None, &["claude-code"]),
    ]);

    let out = apply(&fx.fetch(), &fx.defs(), &f, &fx.skills(), &fx.paths());

    assert!(fs::canonicalize(fx.dir_of("codex").join("unlinked")).unwrap() == fs::canonicalize(&unlinked).unwrap());
    assert!(fx.dir_of("claude-code").join("pdf/SKILL.md").is_file());
    assert!(fx.dir_of("codex").join("pdf/SKILL.md").is_file());
    assert!(fx.paths().shared.join("pdf/SKILL.md").is_file());
    let by: Vec<(&str, bool)> = out.items.iter().map(|o| (o.folder.as_str(), o.ok)).collect();
    assert_eq!(by, [("unlinked", true), ("pdf", true), ("gone", false)]);
    assert!(out.items[2].message.contains("not on this PC"), "{}", out.items[2].message);
    assert_eq!(ledger::load(&fx.paths().ledger).unwrap().len(), 3);
}

#[test]
fn rules_are_added_for_skills_without_any_and_local_rules_win() {
    let fx = Fx::new(&[".claude"]);
    let p = fx.paths();
    let mut mine = autoconf::TriggerFile::default();
    mine.skills.insert("pdf".into(), kw(&["mine"]));
    autoconf::save_triggers(&p.ferrule_dir, &mine).unwrap();
    let mut f = file(vec![]);
    f.triggers.insert("pdf".into(), kw(&["theirs"]));
    f.triggers.insert("csv".into(), kw(&["table"]));

    let out = apply(&fx.fetch(), &fx.defs(), &f, &fx.skills(), &p);

    let saved = autoconf::load_triggers(&p.ferrule_dir).unwrap();
    assert_eq!(saved.skills.get("pdf"), Some(&kw(&["mine"])));
    assert_eq!(saved.skills.get("csv"), Some(&kw(&["table"])));
    assert_eq!(out.rules_added, 1);
}

// ---- reading the file ----

#[test]
fn a_file_from_a_newer_version_or_not_json_is_refused() {
    let dir = TempDir::new().unwrap();
    let p = dir.path().join("lib.json");
    fs::write(&p, "not json").unwrap();
    assert!(read_file(&p).is_err());
    fs::write(&p, r#"{"version":2,"exportedAt":"x","skills":[],"triggers":{}}"#).unwrap();
    assert!(read_file(&p).unwrap_err().contains("newer"));
    fs::write(&p, r#"{"version":1,"exportedAt":"x","skills":[{"name":"a","folder":"..","source":null,"harnesses":[]}],"triggers":{}}"#).unwrap();
    assert!(read_file(&p).is_err(), "a folder name that walks out of the shared folder");
}

#[test]
fn writing_then_reading_round_trips() {
    let dir = TempDir::new().unwrap();
    let p = dir.path().join("lib.json");
    let f = file(vec![item("pdf", "pdf", Some("acme/tools"), &["claude-code"])]);
    write_file(&p, &f).unwrap();
    assert_eq!(read_file(&p).unwrap(), f);
}
