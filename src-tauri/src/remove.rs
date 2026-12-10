//! Removing a skill for good: every link and identical copy in the harness folders, then the
//! skill's own folder. The whole folder is copied to `%APPDATA%\Ferrule\backups\removed\<id>`
//! first, with a manifest of its deployments and records, so `undo` can put everything back.
//! Copies with local edits are not the same skill any more and are left alone.

use crate::harness::{HarnessDef, LinkMode};
use crate::scanner::{scan_dir, strip_verbatim, LinkKind};
use crate::{ledger, linker, manage, sources};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub struct Paths {
    /// `%APPDATA%\Ferrule`.
    pub store: PathBuf,
    pub ledger: PathBuf,
    pub sources: PathBuf,
    /// The shared skills folder from settings.
    pub shared: PathBuf,
}

impl Paths {
    pub fn for_home(home: &Path, shared_dir: &str) -> Paths {
        let ledger = ledger::default_path(home);
        let store = ledger.parent().map(Path::to_path_buf).unwrap_or_default();
        Paths { store, sources: sources::default_path(home), ledger, shared: PathBuf::from(shared_dir) }
    }
    fn backups(&self) -> PathBuf {
        self.store.join("backups").join("removed")
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Removed {
    pub name: String,
    pub backup_id: String,
    /// Links and copies that were removed from harness folders.
    pub removed: Vec<String>,
    /// Copies that differ from the skill, so they stay.
    pub left_alone: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Restored {
    pub skill_id: String,
    pub restored: Vec<String>,
    /// Deployments whose place is now taken by something else.
    pub skipped: Vec<String>,
}

/// One entry of the removed list, read from a backup's manifest.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemovedSkill {
    pub backup_id: String,
    pub name: String,
    pub skill_id: String,
    pub removed_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Deployment {
    harness_id: String,
    dest: String,
    mode: LinkMode,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Manifest {
    version: u32,
    name: String,
    skill_id: String,
    removed_at: String,
    deployments: Vec<Deployment>,
    ledger: Vec<ledger::Record>,
    source: Option<sources::Record>,
}

const MANIFEST: &str = "manifest.json";

/// Every live and legacy skills folder of every harness.
fn harness_dirs(defs: &[HarnessDef]) -> impl Iterator<Item = (&HarnessDef, &PathBuf)> {
    defs.iter().flat_map(|d| d.skills_dir.iter().chain(d.legacy_dirs.iter()).map(move |dir| (d, dir)))
}

pub fn remove(defs: &[HarnessDef], skill_id: &Path, paths: &Paths) -> Result<Removed, String> {
    remove_keeping(defs, skill_id, paths, None)
}

/// `remove`, but never touches the folder at `protect`, even when its files are identical.
pub(crate) fn remove_keeping(defs: &[HarnessDef], skill_id: &Path, paths: &Paths, protect: Option<&Path>) -> Result<Removed, String> {
    if !skill_id.join("SKILL.md").is_file() {
        return Err(format!("{} is not a skill folder (no SKILL.md)", skill_id.display()));
    }
    let real = fs::canonicalize(skill_id)
        .map(strip_verbatim)
        .map_err(|e| format!("cannot find the skill at {}: {e}", skill_id.display()))?;
    let name = real.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let tree = linker::tree_hash(&real).map_err(|e| format!("cannot read {}: {e}", real.display()))?;
    let md_hash = manage::skill_md_hash(&real)?;
    // Only valid while the folder exists: a record in another spelling is matched by resolving it.
    let is_this = |s: &str| ledger::same_path(s, &skill_id.to_string_lossy()) || ledger::same_skill(s, &real);

    // Load both record files first, so a corrupt one stops the removal before anything changes.
    let ledger_records = ledger::load(&paths.ledger)?;
    let source_records = sources::load(&paths.sources)?;

    let in_shared = fs::canonicalize(&paths.shared).map(strip_verbatim).is_ok_and(|s| real.parent() == Some(s.as_path()));
    let mut known = in_shared;
    let mut deployments = Vec::new();
    let mut left_alone = Vec::new();
    for (def, dir) in harness_dirs(defs) {
        let Ok(scan) = scan_dir(dir) else { continue };
        for e in scan.entries {
            if e.real_path == real {
                known = true;
                if e.kind != LinkKind::Folder {
                    deployments.push(Deployment {
                        harness_id: def.id.to_string(),
                        dest: e.path.to_string_lossy().into_owned(),
                        mode: linker::mode_of(e.kind),
                    });
                }
            } else if protect.is_some_and(|p| e.real_path == p) {
                continue;
            } else if e.kind == LinkKind::Folder && e.content_hash == md_hash {
                // A copy the ledger made from another skill belongs to that skill, however alike they are.
                let path = e.path.to_string_lossy();
                let owned_by_other = ledger_records
                    .iter()
                    .any(|r| ledger::same_path(&r.dest, &path) && !is_this(&r.skill_id) && Path::new(&r.skill_id).exists());
                if owned_by_other {
                    continue;
                }
                if matches!(linker::tree_hash(&e.real_path), Ok(t) if t == tree) {
                    deployments.push(Deployment {
                        harness_id: def.id.to_string(),
                        dest: e.path.to_string_lossy().into_owned(),
                        mode: LinkMode::Copy,
                    });
                } else {
                    left_alone.push(e.path.to_string_lossy().into_owned());
                }
            }
        }
    }

    // The UI names skills from a scan; never delete a folder Ferrule does not manage.
    if !known {
        return Err(format!(
            "{} is not in the shared folder or any harness folder, so Ferrule will not delete it.",
            real.display()
        ));
    }

    // Back up before touching anything.
    let backup_id = new_id(&name);
    let backup = paths.backups().join(&backup_id);
    fs::create_dir_all(&backup).map_err(|e| format!("cannot create {}: {e}", backup.display()))?;
    if let Err(e) = linker::copy_tree(&real, &backup.join("skill"), 0) {
        let _ = fs::remove_dir_all(&backup);
        return Err(format!("cannot back up {}: {e}. Nothing was removed.", real.display()));
    }
    // Sort the records now: once the folder is gone, other spellings of it can no longer be resolved.
    let (mine_ledger, other_ledger): (Vec<_>, Vec<_>) = ledger_records.into_iter().partition(|r| is_this(&r.skill_id));
    let (mine_sources, other_sources): (Vec<_>, Vec<_>) = source_records.into_iter().partition(|r| is_this(&r.skill_id));
    let manifest = Manifest {
        version: 1,
        name: name.clone(),
        skill_id: skill_id.to_string_lossy().into_owned(),
        removed_at: sources::now_iso(),
        deployments: deployments.clone(),
        ledger: mine_ledger,
        source: mine_sources.into_iter().next(),
    };
    let json = serde_json::to_string_pretty(&manifest).map_err(|e| format!("cannot write the backup manifest: {e}"))?;
    if let Err(e) = fs::write(backup.join(MANIFEST), json) {
        let _ = fs::remove_dir_all(&backup);
        return Err(format!("cannot write the backup manifest: {e}. Nothing was removed."));
    }

    let mut removed = Vec::new();
    for d in &deployments {
        linker::unlink(Path::new(&d.dest))
            .map_err(|e| format!("{e}. The backup is kept as {backup_id}; undo puts back what was removed."))?;
        removed.push(d.dest.clone());
    }
    fs::remove_dir_all(&real)
        .map_err(|e| format!("cannot delete {}: {e}. The backup is kept as {backup_id}.", real.display()))?;

    ledger::save(&paths.ledger, &other_ledger)?;
    sources::save(&paths.sources, &other_sources)?;

    Ok(Removed { name, backup_id, removed, left_alone })
}

/// Zero-padded nanoseconds, so ids sort by time as plain strings.
fn new_id(name: &str) -> String {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let safe: String = name.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect();
    format!("{nanos:020}-{safe}")
}

fn backup_dir(backup_id: &str, paths: &Paths) -> Result<PathBuf, String> {
    let ok = !backup_id.is_empty()
        && backup_id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if !ok {
        return Err(format!("{backup_id:?} is not a backup id"));
    }
    let dir = paths.backups().join(backup_id);
    if !dir.join(MANIFEST).is_file() {
        return Err(format!("there is no backup called {backup_id}"));
    }
    Ok(dir)
}

fn read_manifest(dir: &Path) -> Result<Manifest, String> {
    let text = fs::read_to_string(dir.join(MANIFEST)).map_err(|e| format!("cannot read {}: {e}", dir.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("{} has a broken manifest: {e}", dir.display()))
}

/// Puts a removed skill back where it was, with the deployments whose place is still free.
pub fn undo(backup_id: &str, paths: &Paths) -> Result<Restored, String> {
    let dir = backup_dir(backup_id, paths)?;
    let m = read_manifest(&dir)?;
    let skill = PathBuf::from(&m.skill_id);
    if fs::symlink_metadata(&skill).is_ok() {
        return Err(format!("something already sits at {}. Move it away first, then undo again.", skill.display()));
    }
    let mut ledger_records = ledger::load(&paths.ledger)?;
    let mut source_records = sources::load(&paths.sources)?;

    if let Some(parent) = skill.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
    }
    if let Err(e) = linker::copy_tree(&dir.join("skill"), &skill, 0) {
        let _ = fs::remove_dir_all(&skill);
        return Err(format!("cannot restore {}: {e}", skill.display()));
    }

    let (mut restored, mut skipped) = (Vec::new(), Vec::new());
    for d in &m.deployments {
        match linker::link(&skill, Path::new(&d.dest), d.mode) {
            Ok(_) => restored.push(d.dest.clone()),
            Err(_) => skipped.push(d.dest.clone()),
        }
    }
    for r in m.ledger.iter().filter(|r| restored.iter().any(|d| ledger::same_path(d, &r.dest))) {
        ledger::upsert(&mut ledger_records, r.clone());
    }
    if let Some(s) = m.source {
        sources::upsert(&mut source_records, s);
    }
    ledger::save(&paths.ledger, &ledger_records)?;
    sources::save(&paths.sources, &source_records)?;
    let _ = fs::remove_dir_all(&dir);
    Ok(Restored { skill_id: m.skill_id, restored, skipped })
}

/// Backups of removed skills, newest first. Broken backups are skipped.
pub fn list(paths: &Paths) -> Result<Vec<RemovedSkill>, String> {
    let root = paths.backups();
    let entries = match fs::read_dir(&root) {
        Ok(e) => e,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("cannot read {}: {e}", root.display())),
    };
    let mut out: Vec<RemovedSkill> = entries
        .flatten()
        .filter_map(|e| {
            let id = e.file_name().to_string_lossy().into_owned();
            let m = read_manifest(&e.path()).ok()?;
            Some(RemovedSkill { backup_id: id, name: m.name, skill_id: m.skill_id, removed_at: m.removed_at })
        })
        .collect();
    out.sort_by(|a, b| b.backup_id.cmp(&a.backup_id));
    Ok(out)
}

#[cfg(test)]
#[path = "remove_tests.rs"]
mod tests;
