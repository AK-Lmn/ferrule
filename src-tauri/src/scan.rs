//! Full scan: walk every harness folder, merge into one library, report problems.

use crate::harness::{registry, HarnessDef, HookSupport, LinkMode};
use crate::library::{find_duplicates, merge, DuplicateGroup, FolderEntries, Skill};
use crate::scanner::scan_dir;
use serde::Serialize;
use std::io::ErrorKind;
use std::path::Path;
use std::time::Instant;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HarnessInfo {
    pub id: String,
    pub display_name: String,
    pub skills_dir: Option<String>,
    pub legacy_dirs: Vec<String>,
    /// The harness's skills folder exists.
    pub detected: bool,
    pub supports_hooks: HookSupport,
    pub link_mode: LinkMode,
    /// Skills deployed in the live folder (stale legacy copies are not counted).
    pub skill_count: usize,
    /// Set when a folder could not be read. The rest of the scan still ran.
    pub error: Option<String>,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanResult {
    pub harnesses: Vec<HarnessInfo>,
    pub skills: Vec<Skill>,
    pub duplicates: Vec<DuplicateGroup>,
    pub problems: Vec<String>,
    pub scan_ms: u64,
}

pub fn scan_all(home: &Path) -> ScanResult {
    scan_defs(registry(home))
}

/// Scans the given harness definitions, so callers can apply user settings first.
pub fn scan_defs(defs: Vec<HarnessDef>) -> ScanResult {
    let start = Instant::now();
    let mut folders = Vec::new();
    let mut harnesses = Vec::new();
    let mut problems = Vec::new();

    for def in defs {
        let mut errors: Vec<String> = Vec::new();
        let mut detected = false;
        let mut skill_count = 0;

        let live = def.skills_dir.iter().map(|d| (d, false));
        let legacy = def.legacy_dirs.iter().map(|d| (d, true));
        for (dir, is_legacy) in live.chain(legacy) {
            match scan_dir(dir) {
                Ok(scan) => {
                    if !is_legacy {
                        detected = true;
                        skill_count = scan.entries.len();
                    }
                    problems.extend(scan.problems.into_iter().map(|p| format!("{}: {p}", def.display_name)));
                    folders.push(FolderEntries {
                        harness_id: def.id.to_string(),
                        legacy: is_legacy,
                        entries: scan.entries,
                    });
                }
                Err(e) if e.kind() == ErrorKind::NotFound => {}
                Err(e) => errors.push(format!("{}: {e}", dir.display())),
            }
        }

        // A harness with no global skills folder, like Paseo, is installed if its data folder is there.
        if def.skills_dir.is_none() && def.install_marker.as_deref().is_some_and(Path::is_dir) {
            detected = true;
        }
        harnesses.push(info_for(&def, detected, skill_count, errors));
    }

    let skills = merge(folders);
    let duplicates = find_duplicates(&skills);
    ScanResult { harnesses, skills, duplicates, problems, scan_ms: start.elapsed().as_millis() as u64 }
}

fn info_for(def: &HarnessDef, detected: bool, skill_count: usize, errors: Vec<String>) -> HarnessInfo {
    HarnessInfo {
        id: def.id.to_string(),
        display_name: def.display_name.to_string(),
        skills_dir: def.skills_dir.as_ref().map(|p| p.to_string_lossy().into_owned()),
        legacy_dirs: def.legacy_dirs.iter().map(|p| p.to_string_lossy().into_owned()).collect(),
        detected,
        supports_hooks: def.supports_hooks,
        link_mode: def.link_mode,
        skill_count,
        error: (!errors.is_empty()).then(|| errors.join("; ")),
        note: def.note.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scanner::LinkKind;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::process::Command;
    use tempfile::TempDir;

    fn write_skill(dir: &Path, folder: &str, name: &str, body: &str) -> PathBuf {
        let p = dir.join(folder);
        fs::create_dir_all(&p).unwrap();
        fs::write(p.join("SKILL.md"), format!("---\nname: {name}\ndescription: about {name}\n---\n{body}\n")).unwrap();
        p
    }

    fn make_junction(link: &Path, target: &Path) {
        fs::create_dir_all(link.parent().unwrap()).unwrap();
        // cmd reads '/' as a switch, so hand it backslash paths only.
        let win = |p: &Path| p.to_string_lossy().replace('/', "\\");
        let out = Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(win(link))
            .arg(win(target))
            .output()
            .unwrap();
        assert!(out.status.success(), "mklink failed: {}", String::from_utf8_lossy(&out.stdout));
    }

    fn info<'a>(r: &'a ScanResult, id: &str) -> &'a HarnessInfo {
        r.harnesses.iter().find(|h| h.id == id).unwrap()
    }

    #[test]
    fn empty_home_reports_every_harness_undetected() {
        let home = TempDir::new().unwrap();
        let r = scan_all(home.path());
        assert_eq!(r.harnesses.len(), registry(home.path()).len());
        assert!(r.harnesses.iter().all(|h| !h.detected && h.skill_count == 0 && h.error.is_none()));
        assert!(r.skills.is_empty());
        assert!(r.duplicates.is_empty());
        assert!(r.problems.is_empty());
    }

    #[test]
    fn finds_skills_per_harness_and_counts_them() {
        let home = TempDir::new().unwrap();
        write_skill(&home.path().join(".claude/skills"), "alpha", "alpha", "a");
        write_skill(&home.path().join(".claude/skills"), "beta", "beta", "b");
        write_skill(&home.path().join(".codex/skills"), "gamma", "gamma", "g");
        let r = scan_all(home.path());
        assert_eq!(r.skills.len(), 3);
        assert!(info(&r, "claude-code").detected);
        assert_eq!(info(&r, "claude-code").skill_count, 2);
        assert_eq!(info(&r, "codex").skill_count, 1);
        assert_eq!(info(&r, "opencode").skill_count, 0);
    }

    #[test]
    fn one_folder_linked_into_two_harnesses_is_one_skill_with_two_deployments() {
        let home = TempDir::new().unwrap();
        let real = write_skill(&home.path().join("library"), "shared", "shared", "x");
        make_junction(&home.path().join(".claude/skills/shared"), &real);
        make_junction(&home.path().join(".codex/skills/shared"), &real);
        let r = scan_all(home.path());
        assert_eq!(r.skills.len(), 1);
        let s = &r.skills[0];
        assert_eq!(s.deployments.len(), 2);
        assert!(s.deployments.iter().all(|d| d.kind == LinkKind::Junction && !d.legacy));
        assert!(r.duplicates.is_empty(), "one skill is not a duplicate of itself");
    }

    #[test]
    fn identical_copies_in_two_harnesses_are_reported_as_duplicates() {
        let home = TempDir::new().unwrap();
        write_skill(&home.path().join(".claude/skills"), "same", "same", "body");
        write_skill(&home.path().join(".codex/skills"), "same", "same", "body");
        let r = scan_all(home.path());
        assert_eq!(r.skills.len(), 2);
        assert_eq!(r.duplicates.len(), 1);
    }

    #[test]
    fn legacy_antigravity_entries_are_flagged_and_not_counted() {
        let home = TempDir::new().unwrap();
        write_skill(&home.path().join(".gemini/antigravity/skills"), "old", "old", "o");
        write_skill(&home.path().join(".gemini/config/skills"), "new", "new", "n");
        let r = scan_all(home.path());
        let ag = info(&r, "antigravity");
        assert_eq!(ag.skill_count, 1);
        let old = r.skills.iter().find(|s| s.name == "old").unwrap();
        assert!(old.deployments[0].legacy);
        let new = r.skills.iter().find(|s| s.name == "new").unwrap();
        assert!(!new.deployments[0].legacy);
    }

    #[test]
    fn paseo_without_its_data_folder_is_not_detected() {
        let home = TempDir::new().unwrap();
        let r = scan_all(home.path());
        let p = info(&r, "paseo");
        assert_eq!(p.skills_dir, None);
        assert!(!p.detected);
    }

    #[test]
    fn paseo_is_detected_from_its_data_folder_though_it_has_no_skills_folder() {
        let home = TempDir::new().unwrap();
        fs::create_dir_all(home.path().join(".paseo")).unwrap();
        let r = scan_all(home.path());
        let p = info(&r, "paseo");
        assert_eq!(p.skills_dir, None);
        assert!(p.detected);
        assert_eq!(p.skill_count, 0);
        assert!(p.error.is_none());
    }

    #[test]
    fn a_harness_from_a_registry_file_is_scanned() {
        let home = TempDir::new().unwrap();
        write_skill(&home.path().join(".fake/skills"), "pdf", "pdf", "body");
        let defs = crate::harness::parse(crate::harness::tests::FAKE, home.path()).unwrap();
        let r = scan_defs(defs);
        let f = info(&r, "fake");
        assert!(f.detected);
        assert_eq!(f.skill_count, 1);
        assert!(r.skills.iter().any(|s| s.name == "pdf"));
    }

    #[test]
    fn a_harness_with_a_folder_still_needs_that_folder_to_be_detected() {
        let home = TempDir::new().unwrap();
        fs::create_dir_all(home.path().join(".claude")).unwrap();
        assert!(!info(&scan_all(home.path()), "claude-code").detected);
    }

    #[test]
    fn an_unreadable_folder_sets_error_and_the_rest_still_scans() {
        let home = TempDir::new().unwrap();
        fs::create_dir_all(home.path().join(".claude")).unwrap();
        fs::write(home.path().join(".claude/skills"), "i am a file, not a folder").unwrap();
        write_skill(&home.path().join(".codex/skills"), "fine", "fine", "f");
        let r = scan_all(home.path());
        assert!(info(&r, "claude-code").error.is_some());
        assert!(!info(&r, "codex").error.is_some());
        assert_eq!(r.skills.len(), 1);
    }

    #[test]
    fn broken_links_surface_as_problems_with_the_harness_named() {
        let home = TempDir::new().unwrap();
        let gone = home.path().join("gone");
        fs::create_dir_all(&gone).unwrap();
        make_junction(&home.path().join(".claude/skills/dead"), &gone);
        fs::remove_dir(&gone).unwrap();
        let r = scan_all(home.path());
        assert_eq!(r.problems.len(), 1);
        assert!(r.problems[0].contains("Claude Code"), "got: {}", r.problems[0]);
        assert!(r.problems[0].contains("dead"));
    }

    #[test]
    fn a_custom_folder_from_settings_is_scanned_instead_of_the_default() {
        use crate::harness::{apply_settings, registry};
        use crate::settings::Settings;
        let home = TempDir::new().unwrap();
        let custom = home.path().join("elsewhere");
        write_skill(&custom, "moved", "moved", "m");
        write_skill(&home.path().join(".codex/skills"), "ignored", "ignored", "i");
        let mut s = Settings { shared_dir: "S".into(), ..Settings::default() };
        s.harness_overrides.insert("codex".into(), custom.to_string_lossy().into_owned());
        let r = scan_defs(apply_settings(registry(home.path()), &s));
        assert_eq!(info(&r, "codex").skill_count, 1);
        assert_eq!(info(&r, "codex").skills_dir.as_deref(), Some(custom.to_string_lossy().as_ref()));
        assert!(r.skills.iter().any(|k| k.name == "moved"));
        assert!(!r.skills.iter().any(|k| k.name == "ignored"));
    }

    #[test]
    fn a_harness_the_user_added_is_scanned_only_once_its_folder_exists() {
        use crate::harness::{apply_settings, registry};
        use crate::settings::Settings;
        let home = TempDir::new().unwrap();
        let dir = home.path().join("zed-skills");
        let mut s = Settings { shared_dir: "S".into(), ..Settings::default() };
        s.custom_harnesses.push(crate::settings::CustomHarness {
            id: "custom-zed".into(),
            display_name: "Zed".into(),
            skills_dir: dir.to_string_lossy().into_owned(),
            link_mode: LinkMode::Junction,
        });
        let before = scan_defs(apply_settings(registry(home.path()), &s));
        assert!(!info(&before, "custom-zed").detected);
        assert!(!dir.exists(), "scanning must not create the folder");

        write_skill(&dir, "notes", "notes", "n");
        let after = scan_defs(apply_settings(registry(home.path()), &s));
        assert!(info(&after, "custom-zed").detected);
        assert_eq!(info(&after, "custom-zed").skill_count, 1);
        assert!(after.skills.iter().any(|k| k.name == "notes"));
    }

    #[test]
    fn result_serializes_camel_case() {
        let home = TempDir::new().unwrap();
        write_skill(&home.path().join(".claude/skills"), "a", "a", "a");
        let v = serde_json::to_value(scan_all(home.path())).unwrap();
        assert!(v["scanMs"].is_number());
        assert_eq!(v["harnesses"][0]["skillCount"], 1);
        assert_eq!(v["skills"][0]["deployments"][0]["harnessId"], "claude-code");
        assert_eq!(v["skills"][0]["deployments"][0]["kind"], "folder");
    }
}
