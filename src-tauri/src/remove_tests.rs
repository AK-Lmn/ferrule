use super::*;
use crate::harness::{registry, HarnessDef, LinkMode};
use crate::{ledger, manage, sources};
use std::fs;
use std::path::{Path, PathBuf};
use tempfile::TempDir;

struct Fx {
    home: TempDir,
    defs: Vec<HarnessDef>,
}

impl Fx {
    fn new(harness_dirs: &[&str]) -> Fx {
        let home = TempDir::new().unwrap();
        for d in harness_dirs {
            fs::create_dir_all(home.path().join(d)).unwrap();
        }
        let defs = registry(home.path());
        Fx { home, defs }
    }
    fn p(&self) -> &Path {
        self.home.path()
    }
    fn store(&self) -> PathBuf {
        self.p().join("appdata")
    }
    fn paths(&self) -> Paths {
        Paths {
            store: self.store(),
            ledger: self.store().join("deployments.json"),
            sources: self.store().join("sources.json"),
            shared: self.p().join(".skills"),
        }
    }
    fn dir_of(&self, id: &str) -> PathBuf {
        self.defs.iter().find(|d| d.id == id).unwrap().skills_dir.clone().unwrap()
    }
    fn skill(&self, parent: &Path, name: &str, body: &str) -> PathBuf {
        let s = parent.join(name);
        fs::create_dir_all(s.join("tools")).unwrap();
        fs::write(s.join("SKILL.md"), format!("---\nname: {name}\ndescription: d\n---\n{body}\n")).unwrap();
        fs::write(s.join("tools/run.py"), "x\n").unwrap();
        s
    }
    fn shared(&self, name: &str) -> PathBuf {
        self.skill(&self.p().join(".skills"), name, "shared body")
    }
    fn deploy(&self, skill: &Path, harness: &str) {
        manage::enable_recorded(&self.defs, skill, harness, &self.paths().ledger).unwrap();
    }
    fn record_source(&self, skill: &Path) {
        sources::save(
            &self.paths().sources,
            &[sources::Record {
                skill_id: skill.to_string_lossy().into_owned(),
                source: "https://github.com/o/r/tree/main/alpha".into(),
                installed_at: "2026-12-01T00:00:00Z".into(),
                content_hash: "h".into(),
                tree_hash: None,
                updated_at: None,
            }],
        )
        .unwrap();
    }
}

fn exists(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok()
}

#[test]
fn removing_deletes_the_skill_and_every_deployment() {
    let fx = Fx::new(&[".claude", ".gemini"]);
    let skill = fx.shared("alpha");
    fx.deploy(&skill, "claude-code");
    fx.deploy(&skill, "antigravity");

    let done = remove(&fx.defs, &skill, &fx.paths()).unwrap();

    assert!(!exists(&skill));
    assert!(!exists(&fx.dir_of("claude-code").join("alpha")));
    assert!(!exists(&fx.dir_of("antigravity").join("alpha")));
    assert_eq!(done.name, "alpha");
    assert_eq!(done.removed.len(), 2);
    assert!(done.left_alone.is_empty());
}

#[test]
fn the_backup_holds_every_file() {
    let fx = Fx::new(&[".claude"]);
    let skill = fx.shared("alpha");
    let done = remove(&fx.defs, &skill, &fx.paths()).unwrap();
    let saved = fx.store().join("backups").join("removed").join(&done.backup_id).join("skill");
    assert!(saved.join("SKILL.md").is_file());
    assert_eq!(fs::read_to_string(saved.join("tools/run.py")).unwrap(), "x\n");
}

#[test]
fn ledger_and_source_records_are_dropped() {
    let fx = Fx::new(&[".claude"]);
    let skill = fx.shared("alpha");
    let other = fx.shared("beta");
    fx.deploy(&skill, "claude-code");
    fx.deploy(&other, "claude-code");
    fx.record_source(&skill);

    remove(&fx.defs, &skill, &fx.paths()).unwrap();

    let records = ledger::load(&fx.paths().ledger).unwrap();
    assert_eq!(records.len(), 1);
    assert!(records[0].skill_id.ends_with("beta"));
    assert!(sources::load(&fx.paths().sources).unwrap().is_empty());
}

#[test]
fn a_copy_with_local_edits_is_left_alone_and_reported() {
    let fx = Fx::new(&[".claude", ".gemini"]);
    let skill = fx.shared("alpha");
    fx.deploy(&skill, "antigravity");
    let copy = fx.dir_of("antigravity").join("alpha");
    fs::write(copy.join("tools/run.py"), "edited\n").unwrap();

    let done = remove(&fx.defs, &skill, &fx.paths()).unwrap();

    assert!(!exists(&skill));
    assert!(copy.join("tools/run.py").is_file());
    assert_eq!(done.left_alone.len(), 1);
    assert!(ledger::same_path(&done.left_alone[0], &copy.to_string_lossy()));
}

#[test]
fn a_skill_whose_only_copy_is_in_a_harness_folder_can_be_removed() {
    let fx = Fx::new(&[".claude"]);
    let only = fx.skill(&fx.dir_of("claude-code"), "solo", "only here");
    let done = remove(&fx.defs, &only, &fx.paths()).unwrap();
    assert!(!exists(&only));
    assert!(done.removed.is_empty());
}

#[test]
fn a_folder_without_skill_md_is_refused() {
    let fx = Fx::new(&[".claude"]);
    let plain = fx.p().join("plain");
    fs::create_dir_all(&plain).unwrap();
    fs::write(plain.join("notes.txt"), "keep").unwrap();
    assert!(remove(&fx.defs, &plain, &fx.paths()).is_err());
    assert!(plain.join("notes.txt").is_file());
}

#[test]
fn a_skill_folder_ferrule_does_not_know_is_refused() {
    let fx = Fx::new(&[".claude"]);
    let stray = fx.skill(&fx.p().join("Documents"), "stray", "not managed");
    let err = remove(&fx.defs, &stray, &fx.paths()).unwrap_err();
    assert!(err.contains("not in the shared folder"), "got: {err}");
    assert!(stray.join("SKILL.md").is_file());
}

#[test]
fn undo_puts_the_skill_its_deployments_and_records_back() {
    let fx = Fx::new(&[".claude", ".gemini"]);
    let skill = fx.shared("alpha");
    fx.deploy(&skill, "claude-code");
    fx.deploy(&skill, "antigravity");
    fx.record_source(&skill);
    let before = ledger::load(&fx.paths().ledger).unwrap();

    let done = remove(&fx.defs, &skill, &fx.paths()).unwrap();
    let back = undo(&done.backup_id, &fx.paths()).unwrap();

    assert!(skill.join("tools/run.py").is_file());
    let link = fx.dir_of("claude-code").join("alpha");
    assert_eq!(fs::canonicalize(&link).unwrap(), fs::canonicalize(&skill).unwrap());
    assert!(fx.dir_of("antigravity").join("alpha/tools/run.py").is_file());
    assert_eq!(back.restored.len(), 2);
    assert!(back.skipped.is_empty());
    let mut after = ledger::load(&fx.paths().ledger).unwrap();
    let mut before = before;
    after.sort_by(|a, b| a.dest.cmp(&b.dest));
    before.sort_by(|a, b| a.dest.cmp(&b.dest));
    assert_eq!(after, before);
    assert_eq!(sources::load(&fx.paths().sources).unwrap().len(), 1);
    assert!(!fx.store().join("backups").join("removed").join(&done.backup_id).exists());
}

#[test]
fn undo_refuses_when_something_now_sits_at_the_old_path() {
    let fx = Fx::new(&[".claude"]);
    let skill = fx.shared("alpha");
    let done = remove(&fx.defs, &skill, &fx.paths()).unwrap();
    fx.shared("alpha");
    assert!(undo(&done.backup_id, &fx.paths()).is_err());
    assert!(fx.store().join("backups").join("removed").join(&done.backup_id).join("skill").is_dir());
}

#[test]
fn undo_skips_a_deployment_whose_place_is_taken() {
    let fx = Fx::new(&[".claude"]);
    let skill = fx.shared("alpha");
    fx.deploy(&skill, "claude-code");
    let done = remove(&fx.defs, &skill, &fx.paths()).unwrap();
    fx.skill(&fx.dir_of("claude-code"), "alpha", "someone else's");

    let back = undo(&done.backup_id, &fx.paths()).unwrap();

    assert!(skill.is_dir());
    assert_eq!(back.skipped.len(), 1);
    assert!(fs::read_to_string(fx.dir_of("claude-code").join("alpha/SKILL.md")).unwrap().contains("someone else's"));
    assert!(ledger::load(&fx.paths().ledger).unwrap().is_empty());
}

#[test]
fn undo_rejects_an_id_that_walks_out_of_the_backup_folder() {
    let fx = Fx::new(&[".claude"]);
    for id in ["..", "../x", "a/b", "a\\b", ""] {
        assert!(undo(id, &fx.paths()).is_err(), "{id:?} should be refused");
    }
}

#[test]
fn removed_skills_are_listed_newest_first() {
    let fx = Fx::new(&[".claude"]);
    let a = fx.shared("alpha");
    let b = fx.shared("beta");
    remove(&fx.defs, &a, &fx.paths()).unwrap();
    remove(&fx.defs, &b, &fx.paths()).unwrap();
    let list = list(&fx.paths()).unwrap();
    assert_eq!(list.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["beta", "alpha"]);
    assert!(ledger::same_path(&list[1].skill_id, &a.to_string_lossy()));
}

#[test]
fn no_backups_is_an_empty_list() {
    let fx = Fx::new(&[".claude"]);
    assert!(list(&fx.paths()).unwrap().is_empty());
}

#[test]
fn json_shape_is_camel_case() {
    let fx = Fx::new(&[".claude"]);
    let skill = fx.shared("alpha");
    let done = remove(&fx.defs, &skill, &fx.paths()).unwrap();
    let v = serde_json::to_value(&done).unwrap();
    assert!(v.get("backupId").is_some() && v.get("leftAlone").is_some());
    let _ = LinkMode::Copy;
}

#[test]
fn an_identical_copy_recorded_for_another_skill_is_not_removed() {
    let fx = Fx::new(&[".claude", ".gemini"]);
    let kept = fx.shared("alpha");
    fx.deploy(&kept, "antigravity");
    // The same files again, as the only copy in Claude Code's folder.
    let twin = fx.skill(&fx.dir_of("claude-code"), "alpha", "shared body");

    let done = remove(&fx.defs, &twin, &fx.paths()).unwrap();

    assert!(!exists(&twin));
    assert!(fx.dir_of("antigravity").join("alpha/SKILL.md").is_file());
    assert!(done.removed.is_empty());
    assert_eq!(ledger::load(&fx.paths().ledger).unwrap().len(), 1);
}
