//! One small JSON settings file. No database. Corrupt or invalid settings are reported,
//! never silently replaced, and a failed save leaves the old file untouched.

use crate::harness::LinkMode;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// Where the single shared copy of every installed skill lives.
    pub shared_dir: String,
    /// Harness id -> custom skills folder, replacing the registry default.
    pub harness_overrides: BTreeMap<String, String>,
    /// Harness id -> link mode, replacing the registry default.
    pub link_mode_overrides: BTreeMap<String, LinkMode>,
}

/// Where the settings file lives: `%APPDATA%\Ferrule\settings.json`.
pub fn default_path(home: &Path) -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join("AppData").join("Roaming"));
    base.join("Ferrule").join("settings.json")
}

/// Reads settings. A missing file gives defaults and writes nothing.
pub fn load(path: &Path, home: &Path) -> Result<Settings, String> {
    let mut settings = match fs::read_to_string(path) {
        Ok(text) => serde_json::from_str::<Settings>(&text)
            .map_err(|e| format!("{} is not valid settings JSON: {e}", path.display()))?,
        Err(e) if e.kind() == io::ErrorKind::NotFound => Settings::default(),
        Err(e) => return Err(format!("cannot read {}: {e}", path.display())),
    };
    if settings.shared_dir.trim().is_empty() {
        settings.shared_dir = home.join(".skills").to_string_lossy().into_owned();
    }
    Ok(settings)
}

fn check_absolute(what: &str, value: &str) -> Result<(), String> {
    if value.trim().is_empty() || !Path::new(value).is_absolute() {
        return Err(format!("{what} must be a full path, got {value:?}"));
    }
    Ok(())
}

fn validate(settings: &Settings, known_harnesses: &[&str]) -> Result<(), String> {
    check_absolute("The shared skills folder", &settings.shared_dir)?;
    for (id, dir) in &settings.harness_overrides {
        if !known_harnesses.contains(&id.as_str()) {
            return Err(format!("unknown harness {id:?}"));
        }
        check_absolute(&format!("The skills folder for {id}"), dir)?;
    }
    for id in settings.link_mode_overrides.keys() {
        if !known_harnesses.contains(&id.as_str()) {
            return Err(format!("unknown harness {id:?}"));
        }
    }
    let dirs: Vec<(&String, &String)> = settings.harness_overrides.iter().collect();
    for (i, (id_a, dir_a)) in dirs.iter().enumerate() {
        for (id_b, dir_b) in &dirs[i + 1..] {
            if crate::ledger::same_path(dir_a, dir_b) {
                return Err(format!("{id_a} and {id_b} cannot use the same skills folder ({dir_a})"));
            }
        }
    }
    Ok(())
}

/// One harness as the settings screen needs it: the built-in defaults, so the screen can tell
/// an override from the default and offer to reset it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HarnessSetting {
    pub id: String,
    pub display_name: String,
    pub default_skills_dir: Option<String>,
    pub default_link_mode: LinkMode,
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsView {
    pub settings: Settings,
    pub default_shared_dir: String,
    pub harnesses: Vec<HarnessSetting>,
}

/// The saved settings next to the built-in defaults they replace.
pub fn view(settings: Settings, home: &Path) -> SettingsView {
    let harnesses = crate::harness::registry(home)
        .into_iter()
        .map(|d| HarnessSetting {
            id: d.id,
            display_name: d.display_name,
            default_skills_dir: d.skills_dir.map(|p| p.to_string_lossy().into_owned()),
            default_link_mode: d.link_mode,
            note: d.note,
        })
        .collect();
    SettingsView { settings, default_shared_dir: home.join(".skills").to_string_lossy().into_owned(), harnesses }
}

/// Checks `settings` and writes it atomically.
pub fn save(path: &Path, settings: &Settings, known_harnesses: &[&str]) -> Result<(), String> {
    validate(settings, known_harnesses)?;
    let json = serde_json::to_string_pretty(settings).map_err(|e| format!("cannot serialize settings: {e}"))?;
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    const IDS: &[&str] = &["claude-code", "codex", "opencode", "antigravity", "paseo", "agents"];

    fn abs(t: &TempDir, name: &str) -> String {
        t.path().join(name).to_string_lossy().into_owned()
    }

    fn valid(t: &TempDir) -> Settings {
        Settings { shared_dir: abs(t, "shared"), ..Settings::default() }
    }

    #[test]
    fn missing_file_gives_defaults_and_writes_nothing() {
        let t = TempDir::new().unwrap();
        let path = t.path().join("cfg").join("settings.json");
        let s = load(&path, Path::new("H")).unwrap();
        assert_eq!(s.shared_dir, Path::new("H").join(".skills").to_string_lossy());
        assert!(s.harness_overrides.is_empty() && s.link_mode_overrides.is_empty());
        assert!(!path.exists());
        assert!(!path.parent().unwrap().exists());
    }

    #[test]
    fn save_then_load_round_trips() {
        let t = TempDir::new().unwrap();
        let path = t.path().join("settings.json");
        let mut s = valid(&t);
        s.harness_overrides.insert("codex".into(), abs(&t, "my-codex"));
        s.link_mode_overrides.insert("opencode".into(), LinkMode::Copy);
        save(&path, &s, IDS).unwrap();
        assert_eq!(load(&path, Path::new("H")).unwrap(), s);
    }

    #[test]
    fn partial_files_and_unknown_fields_still_load() {
        let t = TempDir::new().unwrap();
        let path = t.path().join("settings.json");
        fs::write(&path, r#"{ "sharedDir": "C:\\store", "futureThing": 42 }"#).unwrap();
        let s = load(&path, Path::new("H")).unwrap();
        assert_eq!(s.shared_dir, "C:\\store");
        assert!(s.harness_overrides.is_empty());
    }

    #[test]
    fn empty_shared_dir_in_the_file_falls_back_to_the_default() {
        let t = TempDir::new().unwrap();
        let path = t.path().join("settings.json");
        fs::write(&path, r#"{ "sharedDir": "" }"#).unwrap();
        let s = load(&path, Path::new("H")).unwrap();
        assert_eq!(s.shared_dir, Path::new("H").join(".skills").to_string_lossy());
    }

    #[test]
    fn corrupt_json_is_an_error_naming_the_file_and_is_left_alone() {
        let t = TempDir::new().unwrap();
        let path = t.path().join("settings.json");
        fs::write(&path, "{ not json").unwrap();
        let err = load(&path, Path::new("H")).unwrap_err();
        assert!(err.contains("settings.json"), "got: {err}");
        assert_eq!(fs::read_to_string(&path).unwrap(), "{ not json");
    }

    #[test]
    fn save_creates_the_parent_folder_and_leaves_no_temp_file() {
        let t = TempDir::new().unwrap();
        let path = t.path().join("deep").join("er").join("settings.json");
        save(&path, &valid(&t), IDS).unwrap();
        let names: Vec<_> = fs::read_dir(path.parent().unwrap()).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(names.len(), 1, "found {names:?}");
    }

    #[test]
    fn relative_or_empty_shared_dir_is_rejected() {
        let t = TempDir::new().unwrap();
        let path = t.path().join("settings.json");
        for bad in ["", "   ", "skills", "..\\skills"] {
            let s = Settings { shared_dir: bad.into(), ..Settings::default() };
            assert!(save(&path, &s, IDS).is_err(), "accepted {bad:?}");
        }
        assert!(!path.exists());
    }

    #[test]
    fn relative_override_path_is_rejected() {
        let t = TempDir::new().unwrap();
        let mut s = valid(&t);
        s.harness_overrides.insert("codex".into(), "relative/path".into());
        assert!(save(&t.path().join("settings.json"), &s, IDS).is_err());
    }

    #[test]
    fn unknown_harness_ids_are_rejected() {
        let t = TempDir::new().unwrap();
        let mut s = valid(&t);
        s.harness_overrides.insert("nope".into(), abs(&t, "x"));
        assert!(save(&t.path().join("a.json"), &s, IDS).is_err());
        let mut s = valid(&t);
        s.link_mode_overrides.insert("nope".into(), LinkMode::Copy);
        assert!(save(&t.path().join("b.json"), &s, IDS).is_err());
    }

    #[test]
    fn a_rejected_save_leaves_the_old_file_untouched() {
        let t = TempDir::new().unwrap();
        let path = t.path().join("settings.json");
        save(&path, &valid(&t), IDS).unwrap();
        let before = fs::read_to_string(&path).unwrap();
        let bad = Settings { shared_dir: "relative".into(), ..Settings::default() };
        assert!(save(&path, &bad, IDS).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), before);
    }

    #[test]
    fn json_uses_camel_case_and_lowercase_modes() {
        let t = TempDir::new().unwrap();
        let path = t.path().join("settings.json");
        let mut s = valid(&t);
        s.link_mode_overrides.insert("codex".into(), LinkMode::Copy);
        save(&path, &s, IDS).unwrap();
        let v: serde_json::Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert!(v["sharedDir"].is_string());
        assert_eq!(v["linkModeOverrides"]["codex"], "copy");
        assert!(v["harnessOverrides"].is_object());
    }

    // ---- settings view ----

    #[test]
    fn the_view_lists_every_harness_with_its_built_in_defaults() {
        let home = TempDir::new().unwrap();
        let v = view(Settings::default(), home.path());
        let ids: Vec<&str> = v.harnesses.iter().map(|h| h.id.as_str()).collect();
        let all: Vec<String> = crate::harness::registry(home.path()).into_iter().map(|d| d.id).collect();
        assert_eq!(ids, all);
        let claude = v.harnesses.iter().find(|h| h.id == "claude-code").unwrap();
        assert_eq!(claude.default_skills_dir.as_deref(), Some(home.path().join(".claude").join("skills").to_str().unwrap()));
        assert_eq!(claude.default_link_mode, LinkMode::Junction);
        let agy = v.harnesses.iter().find(|h| h.id == "antigravity").unwrap();
        assert_eq!(agy.default_link_mode, LinkMode::Copy);
        let paseo = v.harnesses.iter().find(|h| h.id == "paseo").unwrap();
        assert_eq!(paseo.default_skills_dir, None);
        assert_eq!(v.default_shared_dir, home.path().join(".skills").to_string_lossy());
    }

    #[test]
    fn overrides_do_not_change_the_defaults_the_view_reports() {
        let home = TempDir::new().unwrap();
        let mut s = Settings::default();
        s.harness_overrides.insert("codex".into(), abs(&home, "my-codex"));
        s.link_mode_overrides.insert("codex".into(), LinkMode::Copy);
        let v = view(s.clone(), home.path());
        assert_eq!(v.settings, s);
        let codex = v.harnesses.iter().find(|h| h.id == "codex").unwrap();
        assert_eq!(codex.default_skills_dir.as_deref(), Some(home.path().join(".codex").join("skills").to_str().unwrap()));
        assert_eq!(codex.default_link_mode, LinkMode::Junction);
    }

    #[test]
    fn the_view_serializes_in_camel_case() {
        let home = TempDir::new().unwrap();
        let v = serde_json::to_value(view(Settings::default(), home.path())).unwrap();
        assert!(v["defaultSharedDir"].is_string());
        assert!(v["settings"]["sharedDir"].is_string());
        let first = &v["harnesses"][0];
        assert!(first["displayName"].is_string());
        assert!(first["defaultSkillsDir"].is_string());
        assert_eq!(first["defaultLinkMode"], "junction");
    }

    #[test]
    fn two_harnesses_cannot_share_one_folder() {
        let t = TempDir::new().unwrap();
        let mut s = valid(&t);
        s.harness_overrides.insert("codex".into(), abs(&t, "same"));
        s.harness_overrides.insert("opencode".into(), abs(&t, "same").to_uppercase() + "/");
        let err = save(&t.path().join("settings.json"), &s, IDS).unwrap_err();
        assert!(err.contains("codex") && err.contains("opencode"), "got: {err}");
        assert!(!t.path().join("settings.json").exists());
    }

    #[test]
    fn default_path_is_under_appdata_ferrule() {
        let p = default_path(Path::new("H"));
        assert!(p.ends_with(Path::new("Ferrule").join("settings.json")), "got {}", p.display());
    }
}
