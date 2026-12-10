//! The deployments ledger: which skill each link or copy came from, written when Ferrule
//! makes it. Drift checks compare each deployment with its recorded source.
//! A corrupt ledger is reported and left alone, never silently replaced.

use crate::harness::LinkMode;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Record {
    /// Real folder of the skill the deployment was made from.
    pub skill_id: String,
    pub harness_id: String,
    /// Where the deployment sits inside the harness folder.
    pub dest: String,
    pub mode: LinkMode,
}

/// `%APPDATA%\Ferrule\deployments.json`, next to the settings file.
pub fn default_path(home: &Path) -> PathBuf {
    crate::settings::default_path(home).with_file_name("deployments.json")
}

fn normalize(p: &str) -> String {
    p.replace('\\', "/").trim_end_matches('/').to_lowercase()
}

/// True when two paths name the same place, ignoring case, slash style and a trailing slash.
pub fn same_path(a: &str, b: &str) -> bool {
    normalize(a) == normalize(b)
}

/// True when a recorded skill id names the folder `real` (a canonical path). Also matches a
/// record written with another spelling of an existing folder, such as an 8.3 short name.
pub fn same_skill(record: &str, real: &Path) -> bool {
    same_path(record, &real.to_string_lossy())
        || fs::canonicalize(record).map(crate::scanner::strip_verbatim).is_ok_and(|p| p == real)
}

#[derive(Serialize, Deserialize)]
#[serde(default)]
struct File {
    version: u32,
    records: Vec<Record>,
}

impl Default for File {
    fn default() -> Self {
        File { version: 1, records: Vec::new() }
    }
}

/// Reads the ledger. A missing file is an empty ledger and writes nothing.
pub fn load(path: &Path) -> Result<Vec<Record>, String> {
    match fs::read_to_string(path) {
        Ok(text) => serde_json::from_str::<File>(&text)
            .map(|f| f.records)
            .map_err(|e| format!("{} is not a valid deployments file: {e}", path.display())),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(format!("cannot read {}: {e}", path.display())),
    }
}

/// Writes the ledger atomically.
pub fn save(path: &Path, records: &[Record]) -> Result<(), String> {
    let json = serde_json::to_string_pretty(&File { version: 1, records: records.to_vec() })
        .map_err(|e| format!("cannot serialize deployments: {e}"))?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
    }
    let tmp = path.with_extension("json.tmp");
    if let Err(e) = fs::write(&tmp, json).and_then(|_| fs::rename(&tmp, path)) {
        let _ = fs::remove_file(&tmp);
        return Err(format!("cannot write {}: {e}", path.display()));
    }
    Ok(())
}

/// Adds the record, replacing any earlier one for the same destination.
pub fn upsert(records: &mut Vec<Record>, record: Record) {
    records.retain(|r| !same_path(&r.dest, &record.dest));
    records.push(record);
}

/// Drops the record for `dest`. Returns whether there was one.
pub fn remove_dest(records: &mut Vec<Record>, dest: &str) -> bool {
    let before = records.len();
    records.retain(|r| !same_path(&r.dest, dest));
    records.len() != before
}

/// Drops every record of this skill in this harness. Returns how many.
pub fn remove_skill_in_harness(records: &mut Vec<Record>, skill_id: &str, harness_id: &str) -> usize {
    let before = records.len();
    records.retain(|r| !(same_path(&r.skill_id, skill_id) && r.harness_id == harness_id));
    before - records.len()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    fn rec(skill: &str, harness: &str, dest: &str, mode: LinkMode) -> Record {
        Record { skill_id: skill.into(), harness_id: harness.into(), dest: dest.into(), mode }
    }

    #[test]
    fn missing_file_is_an_empty_ledger_and_writes_nothing() {
        let t = TempDir::new().unwrap();
        let path = t.path().join("sub").join("deployments.json");
        assert_eq!(load(&path), Ok(vec![]));
        assert!(!path.parent().unwrap().exists());
    }

    #[test]
    fn save_then_load_round_trips() {
        let t = TempDir::new().unwrap();
        let path = t.path().join("deployments.json");
        let records = vec![
            rec("C:/lib/a", "claude-code", "C:/h/a", LinkMode::Junction),
            rec("C:/lib/a", "antigravity", "C:/g/a", LinkMode::Copy),
        ];
        save(&path, &records).unwrap();
        assert_eq!(load(&path).unwrap(), records);
    }

    #[test]
    fn save_creates_parents_and_leaves_no_temp_file() {
        let t = TempDir::new().unwrap();
        let path = t.path().join("a").join("b").join("deployments.json");
        save(&path, &[]).unwrap();
        let names: Vec<_> = fs::read_dir(path.parent().unwrap()).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(names.len(), 1, "found {names:?}");
    }

    #[test]
    fn corrupt_ledger_is_an_error_naming_the_file_and_is_left_alone() {
        let t = TempDir::new().unwrap();
        let path = t.path().join("deployments.json");
        fs::write(&path, "{ nope").unwrap();
        let err = load(&path).unwrap_err();
        assert!(err.contains("deployments.json"), "got: {err}");
        assert_eq!(fs::read_to_string(&path).unwrap(), "{ nope");
    }

    #[test]
    fn json_is_versioned_camel_case() {
        let t = TempDir::new().unwrap();
        let path = t.path().join("deployments.json");
        save(&path, &[rec("S", "codex", "D", LinkMode::Copy)]).unwrap();
        let v: serde_json::Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(v["version"], 1);
        assert_eq!(v["records"][0]["skillId"], "S");
        assert_eq!(v["records"][0]["harnessId"], "codex");
        assert_eq!(v["records"][0]["mode"], "copy");
    }

    #[test]
    fn same_path_ignores_case_slashes_and_trailing_slash() {
        assert!(same_path("C:\\Users\\K\\.claude\\skills\\a", "c:/users/k/.claude/skills/a/"));
        assert!(!same_path("C:/a/b", "C:/a/c"));
    }

    #[test]
    fn upsert_replaces_the_record_for_the_same_destination() {
        let mut v = vec![rec("S1", "codex", "C:/h/a", LinkMode::Junction)];
        upsert(&mut v, rec("S2", "codex", "c:\\h\\a\\", LinkMode::Copy));
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].skill_id, "S2");
        upsert(&mut v, rec("S2", "codex", "C:/h/b", LinkMode::Copy));
        assert_eq!(v.len(), 2);
    }

    #[test]
    fn remove_dest_removes_only_that_destination() {
        let mut v = vec![rec("S", "codex", "C:/h/a", LinkMode::Junction), rec("S", "codex", "C:/h/b", LinkMode::Junction)];
        assert!(remove_dest(&mut v, "C:\\h\\a"));
        assert_eq!(v.len(), 1);
        assert!(!remove_dest(&mut v, "C:/nope"));
    }

    #[test]
    fn remove_skill_in_harness_leaves_other_harnesses_and_skills() {
        let mut v = vec![
            rec("S", "codex", "C:/c/s", LinkMode::Junction),
            rec("S", "claude-code", "C:/cl/s", LinkMode::Junction),
            rec("T", "codex", "C:/c/t", LinkMode::Junction),
        ];
        assert_eq!(remove_skill_in_harness(&mut v, "S", "codex"), 1);
        assert_eq!(v.len(), 2);
        assert!(v.iter().any(|r| r.dest == "C:/cl/s") && v.iter().any(|r| r.dest == "C:/c/t"));
    }

    #[test]
    fn default_path_is_under_appdata_ferrule() {
        let p = default_path(Path::new("H"));
        assert!(p.ends_with(Path::new("Ferrule").join("deployments.json")), "got {}", p.display());
    }
}
