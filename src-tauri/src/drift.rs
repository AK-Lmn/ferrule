//! Drift: deployments Ferrule made that no longer match what it recorded.
//! `check` only reads. `repair` fixes one item and never touches anything it cannot prove is its own.

use crate::harness::{HarnessDef, LinkMode};
use crate::ledger::{same_path, Record};
use crate::linker;
use crate::scanner::{kind_of, LinkKind};
use serde::Serialize;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum DriftKind {
    /// Nothing at the deployment path any more.
    Missing,
    /// A link whose target cannot be read.
    Broken,
    /// A link that points somewhere other than the recorded skill.
    WrongTarget,
    /// A copy that differs from its source.
    Stale,
    /// The harness reads a different folder now, so the deployment is invisible to it.
    Moved,
    /// The skill the deployment came from is gone.
    SourceMissing,
    /// Something else sits at the path now (a plain folder where a link was recorded, or the reverse).
    Replaced,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DriftItem {
    pub dest: String,
    pub skill_id: String,
    pub skill_name: String,
    pub harness_id: String,
    pub harness_name: String,
    pub mode: LinkMode,
    pub kind: DriftKind,
    pub detail: String,
    pub repairable: bool,
    /// Repair overwrites files in the harness folder, so the UI must ask first.
    pub destructive: bool,
}

/// Compares every recorded deployment with the disk. Records for unknown harnesses are skipped.
pub fn check(records: &[Record], defs: &[HarnessDef]) -> Vec<DriftItem> {
    records
        .iter()
        .filter_map(|r| defs.iter().find(|d| d.id == r.harness_id).and_then(|def| check_one(r, def)))
        .collect()
}

fn name_of(path: &str) -> String {
    Path::new(path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

fn check_one(r: &Record, def: &HarnessDef) -> Option<DriftItem> {
    let (source, dest) = (Path::new(&r.skill_id), Path::new(&r.dest));
    let report = |kind: DriftKind, detail: String, repairable: bool, destructive: bool| {
        Some(DriftItem {
            dest: r.dest.clone(),
            skill_id: r.skill_id.clone(),
            skill_name: name_of(&r.skill_id),
            harness_id: r.harness_id.clone(),
            harness_name: def.display_name.to_string(),
            mode: r.mode,
            kind,
            detail,
            repairable,
            destructive,
        })
    };

    if !source.join("SKILL.md").is_file() {
        return report(DriftKind::SourceMissing, format!("The skill folder {} is gone.", source.display()), false, false);
    }
    let actual = match kind_of(dest) {
        Ok(k) => k,
        Err(_) => return report(DriftKind::Missing, format!("Nothing is at {} any more.", dest.display()), true, false),
    };
    let is_copy = actual == LinkKind::Folder;
    if (r.mode == LinkMode::Copy) != is_copy || (is_copy && !dest.join("SKILL.md").is_file()) {
        return report(
            DriftKind::Replaced,
            format!("Something else is at {} now. Ferrule will not touch it.", dest.display()),
            false,
            false,
        );
    }
    if let Some(dir) = &def.skills_dir {
        let in_current_folder = dest.parent().is_some_and(|p| same_path(&p.to_string_lossy(), &dir.to_string_lossy()));
        if !in_current_folder {
            return report(
                DriftKind::Moved,
                format!("{} now reads {}, not the folder this was put in.", def.display_name, dir.display()),
                true,
                false,
            );
        }
    }
    match linker::verify(source, dest, linker::mode_of(actual)) {
        Ok(()) => None,
        Err(e) if is_copy => report(DriftKind::Stale, e, true, true),
        Err(e) => {
            let elsewhere = matches!((fs::canonicalize(dest), fs::canonicalize(source)), (Ok(a), Ok(b)) if a != b);
            report(if elsewhere { DriftKind::WrongTarget } else { DriftKind::Broken }, e, true, false)
        }
    }
}

/// Repairs the deployment at `dest` and updates its record. Does nothing when it is healthy.
pub fn repair(dest: &str, records: &mut Vec<Record>, defs: &[HarnessDef]) -> Result<(), String> {
    let idx = records
        .iter()
        .position(|r| same_path(&r.dest, dest))
        .ok_or_else(|| format!("Ferrule has no record of a deployment at {dest}"))?;
    let r = records[idx].clone();
    let def = defs.iter().find(|d| d.id == r.harness_id).ok_or_else(|| format!("unknown harness {:?}", r.harness_id))?;
    let Some(item) = check_one(&r, def) else { return Ok(()) };
    if !item.repairable {
        return Err(item.detail);
    }
    let (source, dest) = (Path::new(&r.skill_id), Path::new(&r.dest));

    match item.kind {
        DriftKind::Missing => records[idx].mode = linker::link(source, dest, r.mode)?,
        DriftKind::Broken | DriftKind::WrongTarget => {
            linker::unlink(dest)?;
            records[idx].mode = linker::link(source, dest, r.mode)?;
        }
        DriftKind::Stale => linker::refresh_copy(source, dest)?,
        DriftKind::Moved => {
            let dir = def.skills_dir.as_ref().ok_or("this harness has no skills folder")?;
            let new_dest = dir.join(dest.file_name().ok_or("deployment path has no name")?);
            let mode = linker::link(source, &new_dest, def.link_mode)?;
            // Remove the old one only when it is provably Ferrule's and unchanged.
            if let Ok(kind) = kind_of(dest) {
                if linker::verify(source, dest, linker::mode_of(kind)).is_ok() {
                    let _ = linker::unlink(dest);
                }
            }
            records[idx] = Record { dest: new_dest.to_string_lossy().into_owned(), mode, ..r };
        }
        DriftKind::SourceMissing | DriftKind::Replaced => unreachable!("not repairable"),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::harness::{apply_settings, registry};
    use crate::ledger::same_path;
    use crate::linker;
    use crate::scanner::{kind_of, LinkKind};
    use crate::settings::Settings;
    use std::fs;
    use std::path::{Path, PathBuf};
    use tempfile::TempDir;

    fn make_skill(dir: &Path, name: &str, body: &str) -> PathBuf {
        let p = dir.join(name);
        fs::create_dir_all(p.join("tools")).unwrap();
        fs::write(p.join("SKILL.md"), format!("---\nname: {name}\ndescription: d\n---\n{body}\n")).unwrap();
        fs::write(p.join("tools/run.py"), "x\n").unwrap();
        p
    }

    fn s(p: &Path) -> String {
        p.to_string_lossy().into_owned()
    }

    struct World {
        home: TempDir,
        defs: Vec<HarnessDef>,
    }

    fn world() -> World {
        let home = TempDir::new().unwrap();
        let defs = registry(home.path());
        World { home, defs }
    }

    impl World {
        fn lib(&self, name: &str) -> PathBuf {
            make_skill(&self.home.path().join(".skills"), name, name)
        }
        fn dest(&self, harness: &str, name: &str) -> PathBuf {
            self.defs.iter().find(|d| d.id == harness).unwrap().skills_dir.clone().unwrap().join(name)
        }
        /// Deploys for real and returns the matching ledger record.
        fn deploy(&self, skill: &Path, harness: &str, mode: LinkMode) -> Record {
            let dest = self.dest(harness, skill.file_name().unwrap().to_str().unwrap());
            let used = linker::link(skill, &dest, mode).unwrap();
            Record { skill_id: s(skill), harness_id: harness.into(), dest: s(&dest), mode: used }
        }
    }

    // ---- check ----

    #[test]
    fn healthy_deployments_report_nothing() {
        let w = world();
        let a = w.lib("alpha");
        let records = vec![w.deploy(&a, "claude-code", LinkMode::Junction), w.deploy(&a, "antigravity", LinkMode::Copy)];
        assert_eq!(check(&records, &w.defs), vec![]);
    }

    #[test]
    fn a_removed_deployment_is_missing_and_repairable() {
        let w = world();
        let a = w.lib("alpha");
        let r = w.deploy(&a, "claude-code", LinkMode::Junction);
        linker::unlink(Path::new(&r.dest)).unwrap();
        let items = check(&[r], &w.defs);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].kind, DriftKind::Missing);
        assert!(items[0].repairable && !items[0].destructive);
        assert_eq!(items[0].skill_name, "alpha");
        assert_eq!(items[0].harness_name, "Claude Code");
    }

    #[test]
    fn a_link_whose_target_was_deleted_is_broken() {
        let w = world();
        let a = w.lib("alpha");
        let gone = w.lib("gone");
        let mut r = w.deploy(&gone, "claude-code", LinkMode::Junction);
        r.skill_id = s(&a); // record says it came from alpha, which still exists
        fs::remove_dir_all(&gone).unwrap();
        let items = check(&[r], &w.defs);
        assert_eq!(items[0].kind, DriftKind::Broken);
        assert!(items[0].repairable);
    }

    #[test]
    fn a_link_pointing_at_another_skill_is_the_wrong_target() {
        let w = world();
        let a = w.lib("alpha");
        let b = w.lib("beta");
        let mut r = w.deploy(&b, "claude-code", LinkMode::Junction);
        r.skill_id = s(&a);
        let items = check(&[r], &w.defs);
        assert_eq!(items[0].kind, DriftKind::WrongTarget);
        assert!(items[0].repairable);
    }

    #[test]
    fn a_copy_that_differs_from_its_source_is_stale_and_destructive_to_repair() {
        let w = world();
        let a = w.lib("alpha");
        let r = w.deploy(&a, "antigravity", LinkMode::Copy);
        fs::write(a.join("tools/run.py"), "v2\n").unwrap();
        let items = check(&[r], &w.defs);
        assert_eq!(items[0].kind, DriftKind::Stale);
        assert!(items[0].repairable && items[0].destructive);
    }

    #[test]
    fn a_deleted_source_is_reported_and_not_repairable() {
        let w = world();
        let a = w.lib("alpha");
        let r = w.deploy(&a, "claude-code", LinkMode::Junction);
        fs::remove_dir_all(&a).unwrap();
        let items = check(&[r], &w.defs);
        assert_eq!(items[0].kind, DriftKind::SourceMissing);
        assert!(!items[0].repairable);
    }

    #[test]
    fn a_plain_folder_where_a_link_was_recorded_is_replaced_and_not_repairable() {
        let w = world();
        let a = w.lib("alpha");
        let r = w.deploy(&a, "claude-code", LinkMode::Junction);
        linker::unlink(Path::new(&r.dest)).unwrap();
        make_skill(Path::new(&r.dest).parent().unwrap(), "alpha", "the user's own version");
        let items = check(&[r], &w.defs);
        assert_eq!(items[0].kind, DriftKind::Replaced);
        assert!(!items[0].repairable);
    }

    #[test]
    fn a_harness_that_moved_its_folder_leaves_the_deployment_moved() {
        let w = world();
        let a = w.lib("alpha");
        let r = w.deploy(&a, "claude-code", LinkMode::Junction);
        let mut settings = Settings { shared_dir: "S".into(), ..Settings::default() };
        settings.harness_overrides.insert("claude-code".into(), s(&w.home.path().join("elsewhere")));
        let moved = apply_settings(w.defs.clone(), &settings);
        let items = check(&[r], &moved);
        assert_eq!(items[0].kind, DriftKind::Moved);
        assert!(items[0].repairable);
    }

    #[test]
    fn records_for_unknown_harnesses_are_skipped() {
        let w = world();
        let a = w.lib("alpha");
        let mut r = w.deploy(&a, "claude-code", LinkMode::Junction);
        r.harness_id = "ghost".into();
        assert_eq!(check(&[r], &w.defs), vec![]);
    }

    #[test]
    fn serializes_camel_case_with_kebab_kind() {
        let w = world();
        let a = w.lib("alpha");
        let r = w.deploy(&a, "claude-code", LinkMode::Junction);
        linker::unlink(Path::new(&r.dest)).unwrap();
        let v = serde_json::to_value(&check(&[r], &w.defs)[0]).unwrap();
        assert_eq!(v["kind"], "missing");
        assert!(v["skillName"].is_string() && v["harnessName"].is_string());
        assert_eq!(v["repairable"], true);
    }

    // ---- repair ----

    #[test]
    fn repair_recreates_a_missing_deployment() {
        let w = world();
        let a = w.lib("alpha");
        let r = w.deploy(&a, "claude-code", LinkMode::Junction);
        linker::unlink(Path::new(&r.dest)).unwrap();
        let mut records = vec![r.clone()];
        repair(&r.dest, &mut records, &w.defs).unwrap();
        assert_eq!(kind_of(Path::new(&r.dest)).unwrap(), LinkKind::Junction);
        assert_eq!(check(&records, &w.defs), vec![]);
    }

    #[test]
    fn repair_fixes_a_broken_link() {
        let w = world();
        let a = w.lib("alpha");
        let gone = w.lib("gone");
        let mut r = w.deploy(&gone, "claude-code", LinkMode::Junction);
        r.skill_id = s(&a);
        fs::remove_dir_all(&gone).unwrap();
        let mut records = vec![r.clone()];
        repair(&r.dest, &mut records, &w.defs).unwrap();
        assert_eq!(check(&records, &w.defs), vec![]);
        assert!(Path::new(&r.dest).join("tools/run.py").is_file());
    }

    #[test]
    fn repair_points_a_wrong_link_back_at_the_source() {
        let w = world();
        let a = w.lib("alpha");
        let b = w.lib("beta");
        let mut r = w.deploy(&b, "claude-code", LinkMode::Junction);
        r.skill_id = s(&a);
        let mut records = vec![r.clone()];
        repair(&r.dest, &mut records, &w.defs).unwrap();
        assert_eq!(check(&records, &w.defs), vec![]);
        assert!(b.join("SKILL.md").is_file(), "the wrong target itself must be untouched");
    }

    #[test]
    fn repair_refreshes_a_stale_copy() {
        let w = world();
        let a = w.lib("alpha");
        let r = w.deploy(&a, "antigravity", LinkMode::Copy);
        fs::write(a.join("tools/run.py"), "v2\n").unwrap();
        let mut records = vec![r.clone()];
        repair(&r.dest, &mut records, &w.defs).unwrap();
        assert_eq!(fs::read_to_string(Path::new(&r.dest).join("tools/run.py")).unwrap(), "v2\n");
        assert_eq!(check(&records, &w.defs), vec![]);
    }

    #[test]
    fn repair_relinks_into_the_harnesses_new_folder_and_updates_the_record() {
        let w = world();
        let a = w.lib("alpha");
        let r = w.deploy(&a, "claude-code", LinkMode::Junction);
        let new_dir = w.home.path().join("elsewhere");
        let mut settings = Settings { shared_dir: "S".into(), ..Settings::default() };
        settings.harness_overrides.insert("claude-code".into(), s(&new_dir));
        let moved = apply_settings(w.defs.clone(), &settings);
        let mut records = vec![r.clone()];
        repair(&r.dest, &mut records, &moved).unwrap();
        assert_eq!(kind_of(&new_dir.join("alpha")).unwrap(), LinkKind::Junction);
        assert!(!Path::new(&r.dest).exists(), "the old, invisible link should be gone");
        assert!(same_path(&records[0].dest, &s(&new_dir.join("alpha"))));
        assert_eq!(check(&records, &moved), vec![]);
    }

    #[test]
    fn repair_of_a_moved_copy_with_local_edits_leaves_the_old_copy_alone() {
        let w = world();
        let a = w.lib("alpha");
        let r = w.deploy(&a, "antigravity", LinkMode::Copy);
        fs::write(Path::new(&r.dest).join("tools/run.py"), "my edit\n").unwrap();
        let new_dir = w.home.path().join("elsewhere");
        let mut settings = Settings { shared_dir: "S".into(), ..Settings::default() };
        settings.harness_overrides.insert("antigravity".into(), s(&new_dir));
        let moved = apply_settings(w.defs.clone(), &settings);
        let mut records = vec![r.clone()];
        repair(&r.dest, &mut records, &moved).unwrap();
        assert!(new_dir.join("alpha/SKILL.md").is_file());
        assert_eq!(fs::read_to_string(Path::new(&r.dest).join("tools/run.py")).unwrap(), "my edit\n");
    }

    #[test]
    fn repair_refuses_what_it_cannot_prove_is_its_own() {
        let w = world();
        let a = w.lib("alpha");
        let r = w.deploy(&a, "claude-code", LinkMode::Junction);
        linker::unlink(Path::new(&r.dest)).unwrap();
        let theirs = make_skill(Path::new(&r.dest).parent().unwrap(), "alpha", "theirs");
        let mut records = vec![r.clone()];
        assert!(repair(&r.dest, &mut records, &w.defs).is_err());
        assert!(fs::read_to_string(theirs.join("SKILL.md")).unwrap().contains("theirs"));

        fs::remove_dir_all(&a).unwrap();
        let mut records = vec![w.deploy(&w.lib("beta"), "codex", LinkMode::Junction)];
        let dest = records[0].dest.clone();
        records[0].skill_id = s(&a);
        assert!(repair(&dest, &mut records, &w.defs).is_err());
    }

    #[test]
    fn repair_of_a_healthy_deployment_is_a_no_op_and_an_unknown_one_is_an_error() {
        let w = world();
        let a = w.lib("alpha");
        let r = w.deploy(&a, "claude-code", LinkMode::Junction);
        let mut records = vec![r.clone()];
        assert!(repair(&r.dest, &mut records, &w.defs).is_ok());
        assert!(repair(&s(&w.home.path().join("nowhere")), &mut records, &w.defs).is_err());
    }

    #[test]
    fn repair_leaves_neighbours_alone() {
        let w = world();
        let a = w.lib("alpha");
        let b = w.lib("beta");
        let ra = w.deploy(&a, "claude-code", LinkMode::Junction);
        let rb = w.deploy(&b, "claude-code", LinkMode::Junction);
        linker::unlink(Path::new(&ra.dest)).unwrap();
        let mut records = vec![ra.clone(), rb.clone()];
        repair(&ra.dest, &mut records, &w.defs).unwrap();
        assert_eq!(kind_of(Path::new(&rb.dest)).unwrap(), LinkKind::Junction);
        assert_eq!(records.len(), 2);
    }
}
