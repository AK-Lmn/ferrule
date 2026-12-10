use super::*;
use crate::harness::{registry, HarnessDef};
use crate::remove::Paths;
use crate::scanner::{kind_of, LinkKind};
use crate::{ledger, manage, remove};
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
    fn paths(&self) -> Paths {
        let store = self.p().join("appdata");
        Paths {
            ledger: store.join("deployments.json"),
            sources: store.join("sources.json"),
            shared: self.p().join(".skills"),
            store,
        }
    }
    fn dir_of(&self, id: &str) -> PathBuf {
        self.defs.iter().find(|d| d.id == id).unwrap().skills_dir.clone().unwrap()
    }
    fn skill(&self, parent: &Path, folder: &str, body: &str) -> PathBuf {
        let s = parent.join(folder);
        fs::create_dir_all(&s).unwrap();
        fs::write(s.join("SKILL.md"), format!("---\nname: pdf\ndescription: d\n---\n{body}\n")).unwrap();
        s
    }
    fn deploy(&self, skill: &Path, harness: &str) {
        manage::enable_recorded(&self.defs, skill, harness, &self.paths().ledger).unwrap();
    }
}

fn resolves_to(link: &Path, target: &Path) -> bool {
    matches!((fs::canonicalize(link), fs::canonicalize(target)), (Ok(a), Ok(b)) if a == b)
}

#[test]
fn the_dropped_copy_goes_and_its_harness_gets_the_kept_one() {
    let fx = Fx::new(&[".claude", ".codex"]);
    let keep = fx.skill(&fx.p().join(".skills"), "pdf", "same");
    fx.deploy(&keep, "claude-code");
    let drop = fx.skill(&fx.dir_of("codex"), "pdf", "same");

    let done = resolve(&fx.defs, &keep, std::slice::from_ref(&drop), &fx.paths()).unwrap();

    let codex = fx.dir_of("codex").join("pdf");
    assert_eq!(kind_of(&codex).unwrap(), LinkKind::Junction);
    assert!(resolves_to(&codex, &keep));
    assert!(resolves_to(&fx.dir_of("claude-code").join("pdf"), &keep));
    assert_eq!(done.linked, ["codex"]);
    assert_eq!(done.removed.len(), 1);
    assert_eq!(remove::list(&fx.paths()).unwrap().len(), 1, "the dropped copy is backed up");
}

#[test]
fn keeping_a_harness_folder_copy_does_not_delete_it_with_its_twin() {
    let fx = Fx::new(&[".claude", ".codex", ".gemini"]);
    let drop = fx.skill(&fx.p().join(".skills"), "pdf", "same");
    fx.deploy(&drop, "claude-code");
    fx.deploy(&drop, "antigravity");
    let keep = fx.skill(&fx.dir_of("codex"), "pdf", "same");

    let done = resolve(&fx.defs, &keep, std::slice::from_ref(&drop), &fx.paths()).unwrap();

    assert!(keep.join("SKILL.md").is_file(), "the kept skill must survive");
    assert!(!drop.exists());
    assert!(resolves_to(&fx.dir_of("claude-code").join("pdf"), &keep));
    assert_eq!(kind_of(&fx.dir_of("antigravity").join("pdf")).unwrap(), LinkKind::Folder);
    let mut linked = done.linked.clone();
    linked.sort();
    assert_eq!(linked, ["antigravity", "claude-code"]);
    let records = ledger::load(&fx.paths().ledger).unwrap();
    let keep_real = crate::scanner::strip_verbatim(fs::canonicalize(&keep).unwrap());
    assert!(records.iter().all(|r| ledger::same_skill(&r.skill_id, &keep_real)));
}

#[test]
fn a_duplicate_under_another_folder_name_is_replaced_by_the_kept_name() {
    let fx = Fx::new(&[".claude"]);
    let keep = fx.skill(&fx.p().join(".skills"), "pdf", "same");
    let drop = fx.skill(&fx.dir_of("claude-code"), "pdf-old", "same");

    resolve(&fx.defs, &keep, std::slice::from_ref(&drop), &fx.paths()).unwrap();

    assert!(!drop.exists());
    assert!(resolves_to(&fx.dir_of("claude-code").join("pdf"), &keep));
}

#[test]
fn a_harness_already_holding_the_kept_skill_is_left_as_it_is() {
    let fx = Fx::new(&[".claude"]);
    let keep = fx.skill(&fx.p().join(".skills"), "pdf", "new");
    fx.deploy(&keep, "claude-code");
    let drop = fx.skill(&fx.dir_of("claude-code"), "pdf-old", "old");

    let done = resolve(&fx.defs, &keep, &[drop], &fx.paths()).unwrap();

    assert!(done.linked.is_empty());
    assert!(resolves_to(&fx.dir_of("claude-code").join("pdf"), &keep));
}

#[test]
fn a_different_skill_in_the_way_stops_everything_before_any_change() {
    let fx = Fx::new(&[".claude", ".codex"]);
    let keep = fx.skill(&fx.p().join(".skills"), "pdf", "same");
    let drop = fx.skill(&fx.dir_of("codex"), "pdf-old", "same");
    let blocker = fx.skill(&fx.dir_of("codex"), "pdf", "an unrelated skill");

    let err = resolve(&fx.defs, &keep, std::slice::from_ref(&drop), &fx.paths()).unwrap_err();

    assert!(err.contains("Codex"), "got: {err}");
    assert!(drop.join("SKILL.md").is_file());
    assert!(blocker.join("SKILL.md").is_file());
}

#[test]
fn keeping_one_of_the_dropped_or_nothing_to_drop_is_refused() {
    let fx = Fx::new(&[".claude"]);
    let keep = fx.skill(&fx.p().join(".skills"), "pdf", "same");
    assert!(resolve(&fx.defs, &keep, &[], &fx.paths()).is_err());
    assert!(resolve(&fx.defs, &keep, std::slice::from_ref(&keep), &fx.paths()).is_err());
    assert!(keep.join("SKILL.md").is_file());
}
