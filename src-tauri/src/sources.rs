//! Where each installed skill came from: `%APPDATA%\Ferrule\sources.json`. Written only by
//! install. Nothing is stored inside the skill folder, so its content hash never changes.

use serde::{Deserialize, Serialize};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Record {
    /// Real path of the skill in the shared folder.
    pub skill_id: String,
    /// The link it was installed from.
    pub source: String,
    /// UTC, like `2026-12-08T10:15:00Z`.
    pub installed_at: String,
    /// sha256 of SKILL.md when it was installed.
    pub content_hash: String,
    /// `linker::tree_hash` of the whole folder as it came from the source. Missing in records
    /// written before update checks existed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tree_hash: Option<String>,
    /// UTC time of the last update from the source.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<String>,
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

pub fn default_path(home: &Path) -> PathBuf {
    crate::ledger::default_path(home).with_file_name("sources.json")
}

/// A missing file is an empty list. A corrupt one is an error and is left alone.
pub fn load(path: &Path) -> Result<Vec<Record>, String> {
    match fs::read_to_string(path) {
        Ok(text) => serde_json::from_str::<File>(&text)
            .map(|f| f.records)
            .map_err(|e| format!("{} is not valid JSON: {e}", path.display())),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(format!("cannot read {}: {e}", path.display())),
    }
}

pub fn save(path: &Path, records: &[Record]) -> Result<(), String> {
    let file = File { version: 1, records: records.to_vec() };
    let json = serde_json::to_string_pretty(&file).map_err(|e| format!("cannot serialize sources: {e}"))?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
    }
    let tmp = path.with_extension("json.tmp");
    let written = fs::write(&tmp, json).and_then(|_| fs::rename(&tmp, path));
    if let Err(e) = written {
        let _ = fs::remove_file(&tmp);
        return Err(format!("cannot write {}: {e}", path.display()));
    }
    Ok(())
}

/// Replaces the record for the same skill, or appends a new one.
pub fn upsert(records: &mut Vec<Record>, record: Record) {
    match records.iter_mut().find(|r| crate::ledger::same_path(&r.skill_id, &record.skill_id)) {
        Some(existing) => *existing = record,
        None => records.push(record),
    }
}

/// `2026-12-08T10:15:00Z` for a Unix time in seconds.
pub fn iso_utc(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    // Civil-from-days (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", rem / 3_600, rem % 3_600 / 60, rem % 60)
}

pub fn now_iso() -> String {
    iso_utc(SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn rec(id: &str, source: &str) -> Record {
        Record {
            skill_id: id.into(),
            source: source.into(),
            installed_at: "2026-12-08T00:00:00Z".into(),
            content_hash: "h".into(),
            tree_hash: None,
            updated_at: None,
        }
    }

    #[test]
    fn iso_dates_are_right_across_edge_cases() {
        assert_eq!(iso_utc(0), "1970-01-01T00:00:00Z");
        assert_eq!(iso_utc(951_782_400), "2000-02-29T00:00:00Z"); // leap day
        assert_eq!(iso_utc(1_700_000_000), "2023-11-14T22:13:20Z");
        assert_eq!(iso_utc(1_796_724_900), "2026-12-08T10:15:00Z");
    }

    #[test]
    fn a_missing_file_is_empty_and_writes_nothing() {
        let t = TempDir::new().unwrap();
        let p = t.path().join("sub").join("sources.json");
        assert!(load(&p).unwrap().is_empty());
        assert!(!p.parent().unwrap().exists());
    }

    #[test]
    fn save_then_load_round_trips_in_camel_case() {
        let t = TempDir::new().unwrap();
        let p = t.path().join("sources.json");
        save(&p, &[rec("C:/s/a", "https://github.com/o/r")]).unwrap();
        assert_eq!(load(&p).unwrap(), vec![rec("C:/s/a", "https://github.com/o/r")]);
        let text = fs::read_to_string(&p).unwrap();
        assert!(text.contains("\"skillId\"") && text.contains("\"installedAt\"") && text.contains("\"contentHash\""));
    }

    #[test]
    fn a_corrupt_file_is_an_error_and_left_alone() {
        let t = TempDir::new().unwrap();
        let p = t.path().join("sources.json");
        fs::write(&p, "{ nope").unwrap();
        assert!(load(&p).is_err());
        assert_eq!(fs::read_to_string(&p).unwrap(), "{ nope");
    }

    #[test]
    fn upsert_replaces_the_same_skill_whatever_the_path_spelling() {
        let mut records = vec![rec("C:\\Shared\\A\\", "old")];
        upsert(&mut records, rec("c:/shared/a", "new"));
        upsert(&mut records, rec("C:/shared/b", "other"));
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].source, "new");
    }

    #[test]
    fn a_file_from_before_folder_hashes_still_loads() {
        let t = TempDir::new().unwrap();
        let p = t.path().join("sources.json");
        let old = r#"{"version":1,"records":[{"skillId":"C:/s/a","source":"https://github.com/o/r","installedAt":"2026-12-08T00:00:00Z","contentHash":"h"}]}"#;
        fs::write(&p, old).unwrap();
        let records = load(&p).unwrap();
        assert_eq!(records[0].tree_hash, None);
        assert_eq!(records[0].updated_at, None);
    }

    #[test]
    fn folder_hash_and_update_time_are_saved_when_set_and_left_out_when_not() {
        let t = TempDir::new().unwrap();
        let p = t.path().join("sources.json");
        let mut with = rec("C:/s/a", "https://github.com/o/r");
        with.tree_hash = Some("t".into());
        with.updated_at = Some("2026-12-10T00:00:00Z".into());
        save(&p, &[with.clone(), rec("C:/s/b", "x")]).unwrap();
        assert_eq!(load(&p).unwrap()[0], with);
        let text = fs::read_to_string(&p).unwrap();
        assert_eq!(text.matches("\"treeHash\"").count(), 1, "{text}");
        assert_eq!(text.matches("\"updatedAt\"").count(), 1, "{text}");
    }

    #[test]
    fn default_path_sits_next_to_the_ledger() {
        let p = default_path(Path::new("H"));
        assert!(p.ends_with(Path::new("Ferrule").join("sources.json")), "got {}", p.display());
    }
}
