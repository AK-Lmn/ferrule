//! Moving a library to another PC: export which skills you have, where each came from and
//! which harnesses use it, plus your trigger rules. Import fetches what it can.

use crate::harness::HarnessDef;
use crate::installer::{self, Fetch, InstallRequest};
use crate::{ledger, manage, sources};
use crate::library::Skill;
use crate::matcher::Triggers;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportSkill {
    pub name: String,
    pub folder: String,
    pub source: Option<String>,
    pub harnesses: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportFile {
    pub version: u32,
    pub exported_at: String,
    pub skills: Vec<ExportSkill>,
    pub triggers: BTreeMap<String, Triggers>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Action {
    Present,
    Link,
    Install,
    Missing,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanItem {
    pub name: String,
    pub folder: String,
    pub source: Option<String>,
    pub action: Action,
    pub harnesses: Vec<String>,
    pub not_here: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Outcome {
    pub folder: String,
    pub ok: bool,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Imported {
    pub items: Vec<Outcome>,
    pub rules_added: usize,
}

pub struct Paths {
    pub shared: PathBuf,
    pub ledger: PathBuf,
    pub sources: PathBuf,
    pub ferrule_dir: PathBuf,
}

const MAX_FILE: u64 = 5 * 1024 * 1024;

fn folder_of(skill_id: &str) -> String {
    skill_id.rsplit(['/', '\\']).find(|p| !p.is_empty()).unwrap_or(skill_id).to_string()
}

/// The harness can take skills on this PC: it has a skills folder and is installed.
fn available(def: &HarnessDef) -> bool {
    def.skills_dir.is_some() && def.install_marker.as_ref().is_none_or(|m| m.is_dir())
}

fn live_harnesses(skill: &Skill) -> Vec<String> {
    let mut ids: Vec<String> = skill.deployments.iter().filter(|d| !d.legacy).map(|d| d.harness_id.clone()).collect();
    ids.sort();
    ids.dedup();
    ids
}

/// No paths from this PC go in the file: only folder names, sources and harness ids.
pub fn export(skills: &[Skill], sources: &[sources::Record], triggers: &crate::autoconf::TriggerFile) -> ExportFile {
    let skills = skills
        .iter()
        .map(|s| ExportSkill {
            name: s.name.clone(),
            folder: folder_of(&s.id),
            source: sources.iter().find(|r| ledger::same_path(&r.skill_id, &s.id)).map(|r| r.source.clone()),
            harnesses: live_harnesses(s),
        })
        .collect();
    ExportFile { version: 1, exported_at: sources::now_iso(), skills, triggers: triggers.skills.clone() }
}

/// The skill on this PC with that folder name: in the shared folder first, else anywhere in the library.
fn local_skill(folder: &str, skills: &[Skill], shared: &Path) -> Option<PathBuf> {
    let in_shared = shared.join(folder);
    if in_shared.join("SKILL.md").is_file() {
        return Some(in_shared);
    }
    skills.iter().find(|s| folder_of(&s.id).eq_ignore_ascii_case(folder)).map(|s| PathBuf::from(&s.id))
}

pub fn plan(defs: &[HarnessDef], file: &ExportFile, skills: &[Skill], shared: &Path) -> Vec<PlanItem> {
    file.skills
        .iter()
        .map(|e| {
            let (here, not_here): (Vec<String>, Vec<String>) = e
                .harnesses
                .iter()
                .cloned()
                .partition(|h| defs.iter().any(|d| d.id == *h && available(d)));
            let (action, harnesses) = match local_skill(&e.folder, skills, shared) {
                Some(path) => {
                    let real = std::fs::canonicalize(&path).map(crate::scanner::strip_verbatim).unwrap_or(path);
                    let has: Vec<String> = skills
                        .iter()
                        .find(|s| ledger::same_path(&s.id, &real.to_string_lossy()))
                        .map(live_harnesses)
                        .unwrap_or_default();
                    let missing: Vec<String> = here.into_iter().filter(|h| !has.contains(h)).collect();
                    if missing.is_empty() { (Action::Present, missing) } else { (Action::Link, missing) }
                }
                None if e.source.is_some() => (Action::Install, here),
                None => (Action::Missing, here),
            };
            PlanItem { name: e.name.clone(), folder: e.folder.clone(), source: e.source.clone(), action, harnesses, not_here }
        })
        .collect()
}

pub fn apply(fetch: &Fetch, defs: &[HarnessDef], file: &ExportFile, skills: &[Skill], paths: &Paths) -> Imported {
    let mut items = Vec::new();
    for p in plan(defs, file, skills, &paths.shared) {
        let (ok, mut message) = match p.action {
            Action::Present => (true, "Already set up here.".to_string()),
            Action::Missing => (false, "It came from a local folder on the other PC, so it is not on this PC. Copy it over by hand.".to_string()),
            Action::Link => {
                let local = local_skill(&p.folder, skills, &paths.shared).expect("planned as present");
                let errors: Vec<String> = p
                    .harnesses
                    .iter()
                    .filter_map(|h| manage::enable_recorded(defs, &local, h, &paths.ledger).err().map(|e| format!("{h}: {e}")))
                    .collect();
                if errors.is_empty() { (true, format!("Linked into {}.", p.harnesses.join(", "))) } else { (false, errors.join("; ")) }
            }
            Action::Install => {
                let req = InstallRequest {
                    input: p.source.clone().unwrap_or_default(),
                    subpath: None,
                    folder_name: Some(p.folder.clone()),
                    harness_ids: p.harnesses.clone(),
                };
                let ip = installer::Paths { shared_dir: &paths.shared, ledger: &paths.ledger, sources: &paths.sources };
                match installer::install(fetch, defs, &req, &ip) {
                    Ok(r) => {
                        let failed: Vec<String> =
                            r.harnesses.iter().filter(|h| !h.ok).map(|h| format!("{}: {}", h.harness_id, h.error.clone().unwrap_or_default())).collect();
                        if failed.is_empty() { (true, "Installed from its source.".to_string()) } else { (false, format!("Installed, but not linked into {}", failed.join("; "))) }
                    }
                    Err(e) => (false, e),
                }
            }
        };
        if !p.not_here.is_empty() {
            message.push_str(&format!(" Skipped {}, which is not set up on this PC.", p.not_here.join(", ")));
        }
        items.push(Outcome { folder: p.folder, ok, message });
    }

    let mut rules_added = 0;
    if let Ok(mut local) = crate::autoconf::load_triggers(&paths.ferrule_dir) {
        for (name, t) in &file.triggers {
            if !local.skills.contains_key(name) {
                local.skills.insert(name.clone(), t.clone());
                rules_added += 1;
            }
        }
        if rules_added > 0 && crate::autoconf::save_triggers(&paths.ferrule_dir, &local).is_err() {
            rules_added = 0;
        }
    }
    Imported { items, rules_added }
}

fn plain_folder(name: &str) -> bool {
    !name.is_empty() && !name.starts_with('.') && name.chars().all(|c| c.is_alphanumeric() || matches!(c, '.' | '-' | '_' | ' '))
}

pub fn read_file(path: &Path) -> Result<ExportFile, String> {
    let meta = std::fs::metadata(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    if meta.len() > MAX_FILE {
        return Err(format!("{} is too big to be a Ferrule library file", path.display()));
    }
    let text = std::fs::read_to_string(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    let version = serde_json::from_str::<serde_json::Value>(&text)
        .map_err(|e| format!("{} is not a Ferrule library file: {e}", path.display()))?
        .get("version")
        .and_then(|v| v.as_u64());
    match version {
        Some(1) => {}
        Some(v) if v > 1 => return Err("This file was made by a newer version of Ferrule. Update Ferrule, then import it again.".into()),
        _ => return Err(format!("{} is not a Ferrule library file", path.display())),
    }
    let file: ExportFile = serde_json::from_str(&text).map_err(|e| format!("{} is not a Ferrule library file: {e}", path.display()))?;
    if let Some(bad) = file.skills.iter().find(|s| !plain_folder(&s.folder)) {
        return Err(format!("{:?} is not a usable folder name, so the file was not imported", bad.folder));
    }
    Ok(file)
}

pub fn write_file(path: &Path, file: &ExportFile) -> Result<(), String> {
    let json = serde_json::to_string_pretty(file).map_err(|e| format!("cannot write the library file: {e}"))?;
    std::fs::write(path, json).map_err(|e| format!("cannot write {}: {e}", path.display()))
}

#[cfg(test)]
#[path = "portable_tests.rs"]
mod tests;
