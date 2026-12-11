//! Turning a skill on or off in one harness. The frontend only names a skill and a harness;
//! every path is worked out here, so the UI can never ask for an arbitrary delete.

use crate::harness::{HarnessDef, LinkMode};
use crate::ledger;
use crate::linker;
use crate::scanner::{kind_of, scan_dir, strip_verbatim, LinkKind};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

fn find<'a>(defs: &'a [HarnessDef], id: &str) -> Result<&'a HarnessDef, String> {
    defs.iter().find(|d| d.id == id).ok_or_else(|| format!("unknown harness {id:?}"))
}

fn skills_dir<'a>(def: &'a HarnessDef) -> Result<&'a PathBuf, String> {
    def.skills_dir.as_ref().ok_or_else(|| {
        format!("{} has no global skills folder. Set a folder for it in settings first.", def.display_name)
    })
}

/// sha256 of SKILL.md as lowercase hex, the same value the scanner records.
pub(crate) fn skill_md_hash(skill: &Path) -> Result<String, String> {
    let bytes = fs::read(skill.join("SKILL.md")).map_err(|e| format!("cannot read {}: {e}", skill.display()))?;
    Ok(Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect())
}

/// What `enable` would do, worked out with the same checks and no writes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnablePlan {
    pub dest: PathBuf,
    pub mode: LinkMode,
    /// The same skill is already deployed there, so `enable` would change nothing.
    pub already_on: bool,
}

/// Whether `harness_id` can take a skill at all: it has a skills folder and its tool is installed.
pub fn check_harness<'a>(defs: &'a [HarnessDef], harness_id: &str) -> Result<(&'a HarnessDef, &'a PathBuf), String> {
    let def = find(defs, harness_id)?;
    let dir = skills_dir(def)?;
    // Only fill in the skills folder of a harness that is really there. Never create its config folder.
    if let Some(marker) = &def.install_marker
        && !marker.is_dir()
    {
        return Err(format!("{} does not look installed: {} is missing", def.display_name, marker.display()));
    }
    Ok((def, dir))
}

/// Every check `enable` makes, without touching the disk.
pub fn plan_enable(defs: &[HarnessDef], skill_id: &Path, harness_id: &str) -> Result<EnablePlan, String> {
    let (def, dir) = check_harness(defs, harness_id)?;
    if !skill_id.join("SKILL.md").is_file() {
        return Err(format!("{} is not a skill folder (no SKILL.md)", skill_id.display()));
    }
    let name = skill_id
        .file_name()
        .ok_or_else(|| format!("{} is not a skill folder", skill_id.display()))?;
    let dest = dir.join(name);

    if let Ok(kind) = kind_of(&dest) {
        let same = match kind {
            LinkKind::Folder => matches!((linker::tree_hash(skill_id), linker::tree_hash(&dest)), (Ok(a), Ok(b)) if a == b),
            _ => matches!((fs::canonicalize(&dest), fs::canonicalize(skill_id)), (Ok(a), Ok(b)) if a == b),
        };
        return if same {
            Ok(EnablePlan { dest, mode: linker::mode_of(kind), already_on: true })
        } else {
            Err(format!(
                "a different skill named {} already sits in {}. Rename or remove it first.",
                name.to_string_lossy(),
                dir.display()
            ))
        };
    }
    Ok(EnablePlan { dest, mode: def.link_mode, already_on: false })
}

/// Deploys the skill at `skill_id` (its real folder) into `harness_id`, in that harness's
/// link mode. Safe to repeat: an existing deployment of the same skill is left alone.
pub fn enable(defs: &[HarnessDef], skill_id: &Path, harness_id: &str) -> Result<LinkMode, String> {
    let plan = plan_enable(defs, skill_id, harness_id)?;
    if plan.already_on {
        return Ok(plan.mode);
    }
    linker::link(skill_id, &plan.dest, plan.mode)
}

/// `enable`, then writes the deployment to the ledger. A corrupt ledger stops it before anything changes.
pub fn enable_recorded(
    defs: &[HarnessDef],
    skill_id: &Path,
    harness_id: &str,
    ledger_path: &Path,
) -> Result<LinkMode, String> {
    let mut records = ledger::load(ledger_path)?;
    let mode = enable(defs, skill_id, harness_id)?;
    let dir = skills_dir(find(defs, harness_id)?)?;
    let name = skill_id.file_name().ok_or_else(|| format!("{} is not a skill folder", skill_id.display()))?;
    ledger::upsert(
        &mut records,
        ledger::Record {
            skill_id: skill_id.to_string_lossy().into_owned(),
            harness_id: harness_id.to_string(),
            dest: dir.join(name).to_string_lossy().into_owned(),
            mode,
        },
    );
    ledger::save(ledger_path, &records).map_err(|e| format!("turned the skill on but could not record it: {e}"))?;
    Ok(mode)
}

/// `disable`, then drops the matching ledger records. A refused disable leaves the ledger alone.
pub fn disable_recorded(
    defs: &[HarnessDef],
    skill_id: &Path,
    harness_id: &str,
    ledger_path: &Path,
) -> Result<usize, String> {
    let mut records = ledger::load(ledger_path)?;
    let removed = disable(defs, skill_id, harness_id)?;
    ledger::remove_skill_in_harness(&mut records, &skill_id.to_string_lossy(), harness_id);
    ledger::save(ledger_path, &records).map_err(|e| format!("turned the skill off but could not update the record: {e}"))?;
    Ok(removed)
}

/// Every deployment of the skill in `harness_id`, plus the skill's real folder: links that
/// resolve to it and identical copies. Refuses when the harness folder holds the skill's only
/// copy or a copy that differs from the shared skill.
fn locate(def: &HarnessDef, skill_id: &Path) -> Result<(PathBuf, Vec<PathBuf>), String> {
    let dir = skills_dir(def)?;
    let not_deployed = || format!("that skill is not deployed in {}", def.display_name);

    let scan = match scan_dir(dir) {
        Ok(s) => s,
        Err(e) if e.kind() == ErrorKind::NotFound => return Err(not_deployed()),
        Err(e) => return Err(format!("cannot read {}: {e}", dir.display())),
    };
    let real = fs::canonicalize(skill_id)
        .map(strip_verbatim)
        .map_err(|e| format!("cannot find the skill at {}: {e}", skill_id.display()))?;
    let tree = linker::tree_hash(&real).map_err(|e| format!("cannot read {}: {e}", real.display()))?;
    let md_hash = skill_md_hash(&real)?;

    let mut victims = Vec::new();
    for e in &scan.entries {
        if e.real_path == real {
            if e.kind == LinkKind::Folder {
                return Err(format!(
                    "{} is the only copy of this skill. Move it into the shared folder before turning it off.",
                    e.path.display()
                ));
            }
            victims.push(e.path.clone());
        } else if e.kind == LinkKind::Folder && e.content_hash == md_hash {
            match linker::tree_hash(&e.real_path) {
                Ok(t) if t == tree => victims.push(e.path.clone()),
                _ => {
    return Err(format!(
                        "the copy at {} differs from the shared skill (local edits?). Leaving it alone.",
                        e.path.display()
                    ))
                }
            }
        }
    }
    if victims.is_empty() {
        return Err(not_deployed());
    }
    Ok((real, victims))
}

/// The deployments `disable` would remove, with the same checks and no writes.
pub fn plan_disable(defs: &[HarnessDef], skill_id: &Path, harness_id: &str) -> Result<Vec<PathBuf>, String> {
    locate(find(defs, harness_id)?, skill_id).map(|(_, victims)| victims)
}

/// Removes every deployment of the skill from `harness_id`. Returns how many were removed.
/// Refuses when the harness folder holds the skill's only copy.
pub fn disable(defs: &[HarnessDef], skill_id: &Path, harness_id: &str) -> Result<usize, String> {
    let (_, victims) = locate(find(defs, harness_id)?, skill_id)?;
    for v in &victims {
        linker::unlink(v)?;
    }
    Ok(victims.len())
}

/// Switches the skill's deployment in `harness_id` between a link and a real copy. Returns the
/// mode in use afterwards. A harness set to real copies refuses a link; change its mode first.
pub fn convert(defs: &[HarnessDef], skill_id: &Path, harness_id: &str, to: LinkMode) -> Result<LinkMode, String> {
    let def = find(defs, harness_id)?;
    if to != LinkMode::Copy && def.link_mode == LinkMode::Copy {
        return Err(format!(
            "{} needs real copies, so its skills cannot be links. Change its sync mode first.",
            def.display_name
        ));
    }
    let (real, victims) = locate(def, skill_id)?;
    match victims.as_slice() {
        [dest] => linker::convert(&real, dest, to),
        _ => Err(format!(
            "{} holds {} deployments of that skill. Remove the extras first.",
            def.display_name,
            victims.len()
        )),
    }
}

/// `convert`, then records the new mode. A corrupt ledger stops it before anything changes.
pub fn convert_recorded(
    defs: &[HarnessDef],
    skill_id: &Path,
    harness_id: &str,
    to: LinkMode,
    ledger_path: &Path,
) -> Result<LinkMode, String> {
    let mut records = ledger::load(ledger_path)?;
    let def = find(defs, harness_id)?;
    let (real, victims) = locate(def, skill_id)?;
    let mode = convert(defs, skill_id, harness_id, to)?;
    ledger::upsert(
        &mut records,
        ledger::Record {
            skill_id: real.to_string_lossy().into_owned(),
            harness_id: harness_id.to_string(),
            dest: victims[0].to_string_lossy().into_owned(),
            mode,
        },
    );
    ledger::save(ledger_path, &records).map_err(|e| format!("changed the mode but could not record it: {e}"))?;
    Ok(mode)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::harness::registry;
    use crate::linker;
    use crate::scanner::{kind_of, LinkKind};
    use std::fs;
    use std::path::PathBuf;
    use tempfile::TempDir;

    fn make_skill(dir: &Path, name: &str, body: &str) -> PathBuf {
        let p = dir.join(name);
        fs::create_dir_all(p.join("tools")).unwrap();
        fs::write(p.join("SKILL.md"), format!("---\nname: {name}\ndescription: d\n---\n{body}\n")).unwrap();
        fs::write(p.join("tools/run.py"), "x\n").unwrap();
        p
    }

    /// A fake home with the harness config folders present, like an installed machine.
    fn home_with(harness_dirs: &[&str]) -> TempDir {
        let h = TempDir::new().unwrap();
        for d in harness_dirs {
            fs::create_dir_all(h.path().join(d)).unwrap();
        }
        h
    }

    fn dir_of(defs: &[HarnessDef], id: &str) -> PathBuf {
        defs.iter().find(|d| d.id == id).unwrap().skills_dir.clone().unwrap()
    }

    // ---- enable ----

    #[test]
    fn enabling_links_the_skill_into_the_harness_with_its_default_mode() {
        let home = home_with(&[".claude"]);
        let defs = registry(home.path());
        let skill = make_skill(&home.path().join(".skills"), "alpha", "a");
        let used = enable(&defs, &skill, "claude-code").unwrap();
        assert_eq!(used, LinkMode::Junction);
        let dest = dir_of(&defs, "claude-code").join("alpha");
        assert_eq!(kind_of(&dest).unwrap(), LinkKind::Junction);
        assert!(dest.join("tools/run.py").is_file());
    }

    #[test]
    fn antigravity_gets_a_real_copy() {
        let home = home_with(&[".gemini"]);
        let defs = registry(home.path());
        let skill = make_skill(&home.path().join(".skills"), "alpha", "a");
        assert_eq!(enable(&defs, &skill, "antigravity"), Ok(LinkMode::Copy));
        let dest = dir_of(&defs, "antigravity").join("alpha");
        assert_eq!(kind_of(&dest).unwrap(), LinkKind::Folder);
        assert!(dest.join("tools/run.py").is_file());
    }

    #[test]
    fn enabling_twice_is_a_no_op() {
        let home = home_with(&[".claude"]);
        let defs = registry(home.path());
        let skill = make_skill(&home.path().join(".skills"), "alpha", "a");
        enable(&defs, &skill, "claude-code").unwrap();
        assert!(enable(&defs, &skill, "claude-code").is_ok());
    }

    #[test]
    fn a_different_skill_with_the_same_folder_name_is_never_overwritten() {
        let home = home_with(&[".claude"]);
        let defs = registry(home.path());
        let mine = make_skill(&dir_of(&defs, "claude-code"), "alpha", "my own version");
        let other = make_skill(&home.path().join(".skills"), "alpha", "someone else's");
        let err = enable(&defs, &other, "claude-code").unwrap_err();
        assert!(err.contains("alpha"), "got: {err}");
        assert!(fs::read_to_string(mine.join("SKILL.md")).unwrap().contains("my own version"));
    }

    #[test]
    fn harness_without_a_global_folder_is_refused() {
        let home = home_with(&[]);
        let defs = registry(home.path());
        let skill = make_skill(&home.path().join(".skills"), "alpha", "a");
        let err = enable(&defs, &skill, "paseo").unwrap_err();
        assert!(err.to_lowercase().contains("paseo"), "got: {err}");
    }

    #[test]
    fn a_harness_that_is_not_installed_gets_no_folders_created() {
        let home = home_with(&[]); // no .codex at all
        let defs = registry(home.path());
        let skill = make_skill(&home.path().join(".skills"), "alpha", "a");
        assert!(enable(&defs, &skill, "codex").is_err());
        assert!(!home.path().join(".codex").exists(), "must not create the harness's config folder");
    }

    #[test]
    fn the_skills_folder_itself_is_created_when_the_harness_is_installed() {
        let home = home_with(&[".codex"]); // installed, but no skills folder yet
        let defs = registry(home.path());
        let skill = make_skill(&home.path().join(".skills"), "alpha", "a");
        assert!(enable(&defs, &skill, "codex").is_ok());
        assert!(home.path().join(".codex/skills/alpha/SKILL.md").is_file());
    }

    #[test]
    fn unknown_harness_and_non_skill_source_are_errors() {
        let home = home_with(&[".claude"]);
        let defs = registry(home.path());
        let skill = make_skill(&home.path().join(".skills"), "alpha", "a");
        assert!(enable(&defs, &skill, "ghost").is_err());
        let not_a_skill = home.path().join("plain");
        fs::create_dir_all(&not_a_skill).unwrap();
        assert!(enable(&defs, &not_a_skill, "claude-code").is_err());
        assert!(!dir_of(&defs, "claude-code").join("plain").exists());
    }

    // ---- recorded variants ----

    use crate::ledger;

    fn ledger_in(home: &TempDir) -> PathBuf {
        home.path().join("appdata").join("deployments.json")
    }

    #[test]
    fn enabling_records_where_the_deployment_came_from() {
        let home = home_with(&[".claude"]);
        let defs = registry(home.path());
        let skill = make_skill(&home.path().join(".skills"), "alpha", "a");
        let lp = ledger_in(&home);
        let used = enable_recorded(&defs, &skill, "claude-code", &lp).unwrap();
        let records = ledger::load(&lp).unwrap();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].harness_id, "claude-code");
        assert_eq!(records[0].mode, used);
        assert!(ledger::same_path(&records[0].skill_id, &skill.to_string_lossy()));
        assert!(ledger::same_path(&records[0].dest, &dir_of(&defs, "claude-code").join("alpha").to_string_lossy()));
    }

    #[test]
    fn enabling_twice_keeps_one_record() {
        let home = home_with(&[".claude"]);
        let defs = registry(home.path());
        let skill = make_skill(&home.path().join(".skills"), "alpha", "a");
        let lp = ledger_in(&home);
        enable_recorded(&defs, &skill, "claude-code", &lp).unwrap();
        enable_recorded(&defs, &skill, "claude-code", &lp).unwrap();
        assert_eq!(ledger::load(&lp).unwrap().len(), 1);
    }

    #[test]
    fn a_deployment_made_outside_ferrule_is_adopted_when_enabled() {
        let home = home_with(&[".claude"]);
        let defs = registry(home.path());
        let skill = make_skill(&home.path().join(".skills"), "alpha", "a");
        linker::link(&skill, &dir_of(&defs, "claude-code").join("alpha"), LinkMode::Junction).unwrap();
        let lp = ledger_in(&home);
        enable_recorded(&defs, &skill, "claude-code", &lp).unwrap();
        assert_eq!(ledger::load(&lp).unwrap().len(), 1);
    }

    #[test]
    fn a_failed_enable_records_nothing() {
        let home = home_with(&[]); // codex not installed
        let defs = registry(home.path());
        let skill = make_skill(&home.path().join(".skills"), "alpha", "a");
        let lp = ledger_in(&home);
        assert!(enable_recorded(&defs, &skill, "codex", &lp).is_err());
        assert!(!lp.exists());
    }

    #[test]
    fn a_corrupt_ledger_stops_enable_before_anything_is_created() {
        let home = home_with(&[".claude"]);
        let defs = registry(home.path());
        let skill = make_skill(&home.path().join(".skills"), "alpha", "a");
        let lp = ledger_in(&home);
        fs::create_dir_all(lp.parent().unwrap()).unwrap();
        fs::write(&lp, "{ broken").unwrap();
        assert!(enable_recorded(&defs, &skill, "claude-code", &lp).is_err());
        assert!(!dir_of(&defs, "claude-code").join("alpha").exists());
        assert_eq!(fs::read_to_string(&lp).unwrap(), "{ broken");
    }

    #[test]
    fn disabling_forgets_the_record_for_that_harness_only() {
        let home = home_with(&[".claude", ".codex"]);
        let defs = registry(home.path());
        let skill = make_skill(&home.path().join(".skills"), "alpha", "a");
        let lp = ledger_in(&home);
        enable_recorded(&defs, &skill, "claude-code", &lp).unwrap();
        enable_recorded(&defs, &skill, "codex", &lp).unwrap();
        disable_recorded(&defs, &skill, "claude-code", &lp).unwrap();
        let records = ledger::load(&lp).unwrap();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].harness_id, "codex");
    }

    #[test]
    fn a_refused_disable_leaves_the_ledger_alone() {
        let home = home_with(&[".claude"]);
        let defs = registry(home.path());
        let only = make_skill(&dir_of(&defs, "claude-code"), "alpha", "unique");
        let lp = ledger_in(&home);
        ledger::save(
            &lp,
            &[ledger::Record {
                skill_id: only.to_string_lossy().into_owned(),
                harness_id: "claude-code".into(),
                dest: only.to_string_lossy().into_owned(),
                mode: LinkMode::Copy,
            }],
        )
        .unwrap();
        assert!(disable_recorded(&defs, &only, "claude-code", &lp).is_err());
        assert_eq!(ledger::load(&lp).unwrap().len(), 1);
    }

    // ---- convert ----

    #[test]
    fn a_link_becomes_a_real_copy_and_the_source_is_untouched() {
        let home = home_with(&[".claude"]);
        let defs = registry(home.path());
        let skill = make_skill(&home.path().join(".skills"), "alpha", "a");
        enable(&defs, &skill, "claude-code").unwrap();
        assert_eq!(convert(&defs, &skill, "claude-code", LinkMode::Copy), Ok(LinkMode::Copy));
        let dest = dir_of(&defs, "claude-code").join("alpha");
        assert_eq!(kind_of(&dest).unwrap(), LinkKind::Folder);
        assert_eq!(linker::tree_hash(&dest).unwrap(), linker::tree_hash(&skill).unwrap());
        assert!(skill.join("tools/run.py").is_file());
    }

    #[test]
    fn a_copy_becomes_a_junction() {
        let home = home_with(&[".claude"]);
        let defs = registry(home.path());
        let skill = make_skill(&home.path().join(".skills"), "alpha", "a");
        linker::link(&skill, &dir_of(&defs, "claude-code").join("alpha"), LinkMode::Copy).unwrap();
        assert_eq!(convert(&defs, &skill, "claude-code", LinkMode::Junction), Ok(LinkMode::Junction));
        assert_eq!(kind_of(&dir_of(&defs, "claude-code").join("alpha")).unwrap(), LinkKind::Junction);
    }

    #[test]
    fn converting_to_the_mode_it_already_has_changes_nothing() {
        let home = home_with(&[".claude"]);
        let defs = registry(home.path());
        let skill = make_skill(&home.path().join(".skills"), "alpha", "a");
        enable(&defs, &skill, "claude-code").unwrap();
        assert_eq!(convert(&defs, &skill, "claude-code", LinkMode::Junction), Ok(LinkMode::Junction));
        assert_eq!(kind_of(&dir_of(&defs, "claude-code").join("alpha")).unwrap(), LinkKind::Junction);
    }

    #[test]
    fn a_harness_that_needs_copies_refuses_a_link_and_keeps_the_copy() {
        let home = home_with(&[".gemini"]);
        let defs = registry(home.path());
        let skill = make_skill(&home.path().join(".skills"), "alpha", "a");
        enable(&defs, &skill, "antigravity").unwrap();
        let err = convert(&defs, &skill, "antigravity", LinkMode::Junction).unwrap_err();
        assert!(err.to_lowercase().contains("copies"), "got: {err}");
        let dest = dir_of(&defs, "antigravity").join("alpha");
        assert_eq!(kind_of(&dest).unwrap(), LinkKind::Folder);
        assert!(dest.join("SKILL.md").is_file());
    }

    #[test]
    fn a_locally_edited_copy_is_not_replaced_by_a_link() {
        let home = home_with(&[".claude"]);
        let defs = registry(home.path());
        let skill = make_skill(&home.path().join(".skills"), "alpha", "a");
        let dest = dir_of(&defs, "claude-code").join("alpha");
        linker::link(&skill, &dest, LinkMode::Copy).unwrap();
        fs::write(dest.join("tools/run.py"), "my edit\n").unwrap();
        assert!(convert(&defs, &skill, "claude-code", LinkMode::Junction).is_err());
        assert_eq!(fs::read_to_string(dest.join("tools/run.py")).unwrap(), "my edit\n");
        assert_eq!(kind_of(&dest).unwrap(), LinkKind::Folder);
    }

    #[test]
    fn the_only_copy_is_never_converted() {
        let home = home_with(&[".claude"]);
        let defs = registry(home.path());
        let only = make_skill(&dir_of(&defs, "claude-code"), "alpha", "unique work");
        let err = convert(&defs, &only, "claude-code", LinkMode::Junction).unwrap_err();
        assert!(err.contains("only copy"), "got: {err}");
        assert!(only.join("SKILL.md").is_file());
    }

    #[test]
    fn converting_something_that_is_not_deployed_is_an_error() {
        let home = home_with(&[".claude"]);
        let defs = registry(home.path());
        let skill = make_skill(&home.path().join(".skills"), "alpha", "a");
        assert!(convert(&defs, &skill, "claude-code", LinkMode::Copy).is_err());
        assert!(!dir_of(&defs, "claude-code").join("alpha").exists());
    }

    #[test]
    fn converting_finds_a_link_even_when_its_folder_name_differs() {
        let home = home_with(&[".claude"]);
        let defs = registry(home.path());
        let skill = make_skill(&home.path().join(".skills"), "alpha", "a");
        let odd = dir_of(&defs, "claude-code").join("renamed-by-hand");
        linker::link(&skill, &odd, LinkMode::Junction).unwrap();
        assert_eq!(convert(&defs, &skill, "claude-code", LinkMode::Copy), Ok(LinkMode::Copy));
        assert_eq!(kind_of(&odd).unwrap(), LinkKind::Folder);
    }

    #[test]
    fn converting_leaves_neighbouring_skills_alone() {
        let home = home_with(&[".claude"]);
        let defs = registry(home.path());
        let a = make_skill(&home.path().join(".skills"), "alpha", "a");
        let b = make_skill(&home.path().join(".skills"), "beta", "b");
        enable(&defs, &a, "claude-code").unwrap();
        enable(&defs, &b, "claude-code").unwrap();
        convert(&defs, &a, "claude-code", LinkMode::Copy).unwrap();
        assert_eq!(kind_of(&dir_of(&defs, "claude-code").join("beta")).unwrap(), LinkKind::Junction);
    }

    #[test]
    fn converting_updates_the_recorded_mode() {
        let home = home_with(&[".claude"]);
        let defs = registry(home.path());
        let skill = make_skill(&home.path().join(".skills"), "alpha", "a");
        let lp = ledger_in(&home);
        enable_recorded(&defs, &skill, "claude-code", &lp).unwrap();
        convert_recorded(&defs, &skill, "claude-code", LinkMode::Copy, &lp).unwrap();
        let records = ledger::load(&lp).unwrap();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].mode, LinkMode::Copy);
    }

    #[test]
    fn converting_a_deployment_made_outside_ferrule_records_it() {
        let home = home_with(&[".claude"]);
        let defs = registry(home.path());
        let skill = make_skill(&home.path().join(".skills"), "alpha", "a");
        linker::link(&skill, &dir_of(&defs, "claude-code").join("alpha"), LinkMode::Junction).unwrap();
        let lp = ledger_in(&home);
        convert_recorded(&defs, &skill, "claude-code", LinkMode::Copy, &lp).unwrap();
        let records = ledger::load(&lp).unwrap();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].mode, LinkMode::Copy);
    }

    #[test]
    fn a_refused_conversion_leaves_the_ledger_alone() {
        let home = home_with(&[".gemini"]);
        let defs = registry(home.path());
        let skill = make_skill(&home.path().join(".skills"), "alpha", "a");
        let lp = ledger_in(&home);
        enable_recorded(&defs, &skill, "antigravity", &lp).unwrap();
        let before = fs::read_to_string(&lp).unwrap();
        assert!(convert_recorded(&defs, &skill, "antigravity", LinkMode::Junction, &lp).is_err());
        assert_eq!(fs::read_to_string(&lp).unwrap(), before);
    }

    #[test]
    fn a_corrupt_ledger_stops_conversion_before_anything_changes() {
        let home = home_with(&[".claude"]);
        let defs = registry(home.path());
        let skill = make_skill(&home.path().join(".skills"), "alpha", "a");
        enable(&defs, &skill, "claude-code").unwrap();
        let lp = ledger_in(&home);
        fs::create_dir_all(lp.parent().unwrap()).unwrap();
        fs::write(&lp, "{ broken").unwrap();
        assert!(convert_recorded(&defs, &skill, "claude-code", LinkMode::Copy, &lp).is_err());
        assert_eq!(kind_of(&dir_of(&defs, "claude-code").join("alpha")).unwrap(), LinkKind::Junction);
        assert_eq!(fs::read_to_string(&lp).unwrap(), "{ broken");
    }

    // ---- disable ----

    #[test]
    fn disabling_removes_the_link_and_keeps_the_skill_and_other_harnesses() {
        let home = home_with(&[".claude", ".codex"]);
        let defs = registry(home.path());
        let skill = make_skill(&home.path().join(".skills"), "alpha", "a");
        enable(&defs, &skill, "claude-code").unwrap();
        enable(&defs, &skill, "codex").unwrap();
        assert_eq!(disable(&defs, &skill, "claude-code"), Ok(1));
        assert!(!dir_of(&defs, "claude-code").join("alpha").exists());
        assert!(dir_of(&defs, "codex").join("alpha/SKILL.md").is_file());
        assert!(skill.join("tools/run.py").is_file());
    }

    #[test]
    fn disabling_removes_an_identical_copy() {
        let home = home_with(&[".gemini"]);
        let defs = registry(home.path());
        let skill = make_skill(&home.path().join(".skills"), "alpha", "a");
        enable(&defs, &skill, "antigravity").unwrap();
        assert_eq!(disable(&defs, &skill, "antigravity"), Ok(1));
        assert!(!dir_of(&defs, "antigravity").join("alpha").exists());
        assert!(skill.join("SKILL.md").is_file());
    }

    #[test]
    fn disabling_refuses_to_delete_the_only_copy() {
        let home = home_with(&[".claude"]);
        let defs = registry(home.path());
        // The skill lives only inside the harness folder: its real path IS the deployment.
        let only = make_skill(&dir_of(&defs, "claude-code"), "alpha", "unique work");
        let err = disable(&defs, &only, "claude-code").unwrap_err();
        assert!(err.contains("only copy"), "got: {err}");
        assert!(only.join("SKILL.md").is_file());
    }

    #[test]
    fn a_locally_edited_copy_is_not_removed() {
        let home = home_with(&[".gemini"]);
        let defs = registry(home.path());
        let skill = make_skill(&home.path().join(".skills"), "alpha", "a");
        enable(&defs, &skill, "antigravity").unwrap();
        let copy = dir_of(&defs, "antigravity").join("alpha");
        fs::write(copy.join("tools/run.py"), "my edit\n").unwrap();
        assert!(disable(&defs, &skill, "antigravity").is_err());
        assert_eq!(fs::read_to_string(copy.join("tools/run.py")).unwrap(), "my edit\n");
    }

    #[test]
    fn disabling_something_that_is_not_deployed_is_an_error() {
        let home = home_with(&[".claude"]);
        let defs = registry(home.path());
        let skill = make_skill(&home.path().join(".skills"), "alpha", "a");
        assert!(disable(&defs, &skill, "claude-code").is_err());
    }

    #[test]
    fn disabling_finds_a_link_even_when_its_folder_name_differs() {
        let home = home_with(&[".claude"]);
        let defs = registry(home.path());
        let skill = make_skill(&home.path().join(".skills"), "alpha", "a");
        let odd = dir_of(&defs, "claude-code").join("renamed-by-hand");
        linker::link(&skill, &odd, LinkMode::Junction).unwrap();
        assert_eq!(disable(&defs, &skill, "claude-code"), Ok(1));
        assert!(!odd.exists());
    }

    #[test]
    fn disabling_one_skill_leaves_its_neighbours_alone() {
        let home = home_with(&[".claude"]);
        let defs = registry(home.path());
        let a = make_skill(&home.path().join(".skills"), "alpha", "a");
        let b = make_skill(&home.path().join(".skills"), "beta", "b");
        enable(&defs, &a, "claude-code").unwrap();
        enable(&defs, &b, "claude-code").unwrap();
        disable(&defs, &a, "claude-code").unwrap();
        assert!(dir_of(&defs, "claude-code").join("beta/SKILL.md").is_file());
    }
}
