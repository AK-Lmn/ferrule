//! Resolving a duplicate group: keep one copy, remove the others (each with a backup, so it can
//! be restored from Settings), and link the kept one into every harness that had one of them.
//! Everything that could block the result is checked before anything changes.

use crate::harness::HarnessDef;
use crate::remove::{self, Paths, Removed};
use crate::scanner::{scan_dir, strip_verbatim, LinkKind};
use crate::{ledger, linker, manage};
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Resolved {
    pub kept: String,
    pub removed: Vec<Removed>,
    /// Harnesses the kept skill was newly deployed into.
    pub linked: Vec<String>,
}

fn real(p: &Path) -> Result<PathBuf, String> {
    fs::canonicalize(p).map(strip_verbatim).map_err(|e| format!("cannot find {}: {e}", p.display()))
}

pub fn resolve(defs: &[HarnessDef], keep: &Path, drop: &[PathBuf], paths: &Paths) -> Result<Resolved, String> {
    if drop.is_empty() {
        return Err("pick at least one copy to remove".into());
    }
    if !keep.join("SKILL.md").is_file() {
        return Err(format!("{} is not a skill folder (no SKILL.md)", keep.display()));
    }
    let keep_real = real(keep)?;
    let keep_tree = linker::tree_hash(&keep_real).map_err(|e| format!("cannot read {}: {e}", keep_real.display()))?;
    let keep_name = keep_real.file_name().map(|n| n.to_os_string()).ok_or("the kept skill has no folder name")?;
    let drops: Vec<PathBuf> = drop.iter().map(|d| real(d)).collect::<Result<_, _>>()?;
    if drops.contains(&keep_real) {
        return Err("the skill to keep is also marked for removal".into());
    }
    let records = ledger::load(&paths.ledger)?;
    let recorded_for = |dest: &Path, skill: &Path| {
        records.iter().any(|r| ledger::same_path(&r.dest, &dest.to_string_lossy()) && ledger::same_skill(&r.skill_id, skill))
    };

    // Which harnesses hold a dropped copy, and which already hold the kept one.
    let mut targets: Vec<&HarnessDef> = Vec::new();
    for def in defs {
        let Some(dir) = &def.skills_dir else { continue };
        let Ok(scan) = scan_dir(dir) else { continue };
        let holds = |skill: &Path| scan.entries.iter().any(|e| e.real_path == skill || recorded_for(&e.path, skill));
        let has_keep = scan.entries.iter().any(|e| {
            e.real_path == keep_real
                || (e.kind == LinkKind::Folder && matches!(linker::tree_hash(&e.real_path), Ok(t) if t == keep_tree) && recorded_for(&e.path, &keep_real))
        });
        if has_keep || !drops.iter().any(|d| holds(d)) {
            continue;
        }
        // The kept skill's folder name must be free, or taken by a copy that is about to go.
        let dest = dir.join(&keep_name);
        if let Some(e) = scan.entries.iter().find(|e| e.path == dest) {
            let going = drops.iter().any(|d| e.real_path == *d || recorded_for(&e.path, d));
            if !going {
                return Err(format!(
                    "{} already has a different skill called {}. Rename or remove it first; nothing was changed.",
                    def.display_name,
                    keep_name.to_string_lossy()
                ));
            }
        }
        targets.push(def);
    }

    let mut removed = Vec::new();
    // Pass each copy as the caller named it, so the backup records the same id the app uses.
    for d in drop {
        removed.push(remove::remove_keeping(defs, d, paths, Some(&keep_real))?);
    }
    let mut linked = Vec::new();
    for def in targets {
        manage::enable_recorded(defs, &keep_real, &def.id, &paths.ledger).map_err(|e| {
            format!("removed the other copies but could not link the kept one into {}: {e}", def.display_name)
        })?;
        linked.push(def.id.to_string());
    }
    Ok(Resolved { kept: keep_real.to_string_lossy().into_owned(), removed, linked })
}

#[cfg(test)]
#[path = "duplicates_tests.rs"]
mod tests;
