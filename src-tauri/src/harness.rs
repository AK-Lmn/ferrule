//! Where each agent harness keeps its skills, and how Ferrule should deploy into it.
//! The list itself lives in harnesses.json. Its folders and quirks were checked against real
//! installs on Windows 11.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum HookSupport {
    Yes,
    BestEffort,
    No,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LinkMode {
    Symlink,
    Junction,
    Copy,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HarnessDef {
    pub id: String,
    pub display_name: String,
    /// Global skills folder. `None` when the harness has no global folder.
    pub skills_dir: Option<PathBuf>,
    /// Old folders the harness no longer reads. Skills found here are flagged stale.
    pub legacy_dirs: Vec<PathBuf>,
    pub supports_hooks: HookSupport,
    pub link_mode: LinkMode,
    pub note: Option<String>,
    /// Folder whose existence means the harness is installed. Ferrule never creates it.
    #[serde(skip)]
    pub install_marker: Option<PathBuf>,
}

/// The harness list that ships with Ferrule. Paths in it are relative to the home folder.
pub const BUNDLED: &str = include_str!("harnesses.json");

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Entry {
    id: String,
    display_name: String,
    skills_dir: Option<String>,
    #[serde(default)]
    legacy_dirs: Vec<String>,
    supports_hooks: HookSupport,
    link_mode: LinkMode,
    #[serde(default)]
    note: Option<String>,
    install_marker: Option<String>,
    /// Where the folders were checked: a link to the agent's docs, or a note that they were
    /// checked on a real install.
    #[serde(default)]
    #[allow(dead_code)]
    source: Option<String>,
}

/// Joins a `/`-separated path from the registry onto home. Refuses anything that could point
/// outside home: absolute paths, drive letters, `..` and `.`. An empty path means home itself.
fn under(home: &Path, rel: &str, id: &str) -> Result<PathBuf, String> {
    let mut p = home.to_path_buf();
    if rel.is_empty() {
        return Ok(p);
    }
    for part in rel.split('/') {
        if part.is_empty() || part == "." || part == ".." || part.contains([':', '\\']) {
            return Err(format!("Harness {id}: the path {rel} must stay inside the home folder."));
        }
        p.push(part);
    }
    Ok(p)
}

/// Reads a harness list from JSON. Ids must be unique.
pub fn parse(json: &str, home: &Path) -> Result<Vec<HarnessDef>, String> {
    let entries: Vec<Entry> = serde_json::from_str(json).map_err(|e| format!("The harness list is not valid: {e}"))?;
    let mut seen = std::collections::HashSet::new();
    let mut defs = Vec::with_capacity(entries.len());
    for e in entries {
        if !seen.insert(e.id.clone()) {
            return Err(format!("The harness id {} appears twice.", e.id));
        }
        let skills_dir = e.skills_dir.as_deref().map(|r| under(home, r, &e.id)).transpose()?;
        let legacy_dirs = e.legacy_dirs.iter().map(|r| under(home, r, &e.id)).collect::<Result<_, _>>()?;
        let install_marker = e.install_marker.as_deref().map(|r| under(home, r, &e.id)).transpose()?;
        defs.push(HarnessDef {
            id: e.id,
            display_name: e.display_name,
            skills_dir,
            legacy_dirs,
            supports_hooks: e.supports_hooks,
            link_mode: e.link_mode,
            note: e.note,
            install_marker,
        });
    }
    Ok(defs)
}

pub fn registry(home: &Path) -> Vec<HarnessDef> {
    // The bundled file is checked by a test, so this cannot fail in a release build.
    parse(BUNDLED, home).expect("the bundled harnesses.json is valid")
}

/// Applies the user's settings: custom skills folders and link modes replace registry defaults.
pub fn apply_settings(mut defs: Vec<HarnessDef>, settings: &crate::settings::Settings) -> Vec<HarnessDef> {
    for def in &mut defs {
        if let Some(dir) = settings.harness_overrides.get(&def.id) {
            let dir = PathBuf::from(dir);
            def.install_marker = dir.parent().map(Path::to_path_buf);
            def.skills_dir = Some(dir);
        }
        if let Some(mode) = settings.link_mode_overrides.get(&def.id) {
            def.link_mode = *mode;
        }
    }
    for c in &settings.custom_harnesses {
        let dir = PathBuf::from(&c.skills_dir);
        defs.push(HarnessDef {
            id: c.id.clone(),
            display_name: c.display_name.trim().to_string(),
            // The folder is its own install marker: the harness shows as found only once the folder exists.
            install_marker: Some(dir.clone()),
            skills_dir: Some(dir),
            legacy_dirs: vec![],
            supports_hooks: HookSupport::No,
            link_mode: c.link_mode,
            note: Some("Added by you in Settings.".into()),
        });
    }
    defs
}

pub fn home_dir() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn defs() -> Vec<HarnessDef> {
        registry(Path::new("H"))
    }

    fn get(id: &str) -> HarnessDef {
        defs().into_iter().find(|d| d.id == id).unwrap_or_else(|| panic!("no harness {id}"))
    }

    #[test]
    fn lists_the_supported_harnesses_in_order() {
        let ids: Vec<_> = defs().into_iter().map(|d| d.id).collect();
        assert_eq!(
            ids,
            [
                "claude-code", "codex", "opencode", "antigravity", "cursor", "gemini-cli", "github-copilot", "amp",
                "roo", "kilo", "paseo", "agents"
            ]
        );
    }

    #[test]
    fn ids_are_unique() {
        let mut ids: Vec<_> = defs().into_iter().map(|d| d.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), 12);
    }

    #[test]
    fn global_dirs_sit_under_home() {
        assert_eq!(get("claude-code").skills_dir, Some(Path::new("H").join(".claude").join("skills")));
        assert_eq!(get("codex").skills_dir, Some(Path::new("H").join(".codex").join("skills")));
        assert_eq!(
            get("opencode").skills_dir,
            Some(Path::new("H").join(".config").join("opencode").join("skills"))
        );
        assert_eq!(
            get("antigravity").skills_dir,
            Some(Path::new("H").join(".gemini").join("config").join("skills"))
        );
        assert_eq!(get("agents").skills_dir, Some(Path::new("H").join(".agents").join("skills")));
    }

    /// Each new agent's global skills folder and the folder that shows it is installed,
    /// as written in that agent's own docs. Each entry in harnesses.json names its source.
    #[test]
    fn added_agents_use_their_documented_folders() {
        let h = |p: &str| Some(p.split('/').fold(PathBuf::from("H"), |acc, part| acc.join(part)));
        let cases = [
            ("cursor", "Cursor", ".cursor/skills", ".cursor"),
            ("gemini-cli", "Gemini CLI", ".gemini/skills", ".gemini"),
            ("github-copilot", "GitHub Copilot", ".copilot/skills", ".copilot"),
            ("amp", "Amp", ".config/agents/skills", ".config/amp"),
            ("roo", "Roo Code", ".roo/skills", ".roo"),
            ("kilo", "Kilo Code", ".kilo/skills", ".kilo"),
        ];
        for (id, name, dir, marker) in cases {
            let d = get(id);
            assert_eq!(d.display_name, name);
            assert_eq!(d.skills_dir, h(dir), "{id} skills folder");
            assert_eq!(d.install_marker, h(marker), "{id} install marker");
            assert_eq!(d.supports_hooks, HookSupport::No, "{id} has no Ferrule hook yet");
        }
    }

    #[test]
    fn no_two_harnesses_share_a_skills_folder() {
        let mut dirs: Vec<_> = defs().into_iter().filter_map(|d| d.skills_dir).collect();
        let n = dirs.len();
        dirs.sort();
        dirs.dedup();
        assert_eq!(dirs.len(), n);
    }

    #[test]
    fn every_bundled_harness_says_where_its_folders_were_checked() {
        let v: serde_json::Value = serde_json::from_str(BUNDLED).unwrap();
        for e in v.as_array().unwrap() {
            let src = e["source"].as_str().unwrap_or("");
            let checked = src.starts_with("https://") || src == "Checked on a real Windows 11 install.";
            assert!(checked, "{} does not say where its folders were checked", e["id"]);
        }
    }

    #[test]
    fn antigravity_needs_copies_and_has_an_invisible_legacy_dir() {
        let a = get("antigravity");
        assert_eq!(a.link_mode, LinkMode::Copy);
        assert_eq!(
            a.legacy_dirs,
            vec![Path::new("H").join(".gemini").join("antigravity").join("skills")]
        );
    }

    #[test]
    fn paseo_has_no_global_folder() {
        let p = get("paseo");
        assert_eq!(p.skills_dir, None);
        assert!(p.note.is_some(), "paseo should explain why it has no folder");
    }

    #[test]
    fn paseo_is_found_by_its_data_folder() {
        assert_eq!(get("paseo").install_marker, Some(Path::new("H").join(".paseo")));
    }

    #[test]
    fn shared_agents_folder_is_its_own_entry_not_a_codex_alias() {
        assert!(get("codex").legacy_dirs.is_empty());
        assert_ne!(get("codex").skills_dir, get("agents").skills_dir);
    }

    #[test]
    fn only_antigravity_is_copy_mode() {
        for d in defs() {
            if d.id == "antigravity" {
                assert_eq!(d.link_mode, LinkMode::Copy);
            } else {
                assert_ne!(d.link_mode, LinkMode::Copy, "{} should link", d.id);
            }
        }
    }

    #[test]
    fn serializes_camel_case_with_kebab_hooks() {
        let v = serde_json::to_value(get("claude-code")).unwrap();
        assert_eq!(v["displayName"], "Claude Code");
        assert_eq!(v["supportsHooks"], "yes");
        assert!(v["linkMode"].is_string());
        assert!(v.get("skillsDir").is_some());
        let codex = serde_json::to_value(get("codex")).unwrap();
        assert_eq!(codex["supportsHooks"], "best-effort");
    }

    // ---- registry file ----

    pub(crate) const FAKE: &str = r#"[{
        "id": "fake", "displayName": "Fake Agent",
        "skillsDir": ".fake/skills", "legacyDirs": [".fake/old/skills"],
        "supportsHooks": "no", "linkMode": "junction",
        "note": "Only for tests.", "installMarker": ".fake"
    }]"#;

    #[test]
    fn a_registry_file_is_read_with_paths_under_home() {
        let d = parse(FAKE, Path::new("H")).unwrap();
        assert_eq!(d.len(), 1);
        assert_eq!(d[0].id, "fake");
        assert_eq!(d[0].display_name, "Fake Agent");
        assert_eq!(d[0].skills_dir, Some(Path::new("H").join(".fake").join("skills")));
        assert_eq!(d[0].legacy_dirs, vec![Path::new("H").join(".fake").join("old").join("skills")]);
        assert_eq!(d[0].install_marker, Some(Path::new("H").join(".fake")));
        assert_eq!(d[0].supports_hooks, HookSupport::No);
        assert_eq!(d[0].note.as_deref(), Some("Only for tests."));
    }

    #[test]
    fn a_missing_folder_and_an_empty_marker_mean_none_and_home() {
        let json = r#"[{"id":"x","displayName":"X","skillsDir":null,"legacyDirs":[],
            "supportsHooks":"yes","linkMode":"copy","note":null,"installMarker":""}]"#;
        let d = parse(json, Path::new("H")).unwrap();
        assert_eq!(d[0].skills_dir, None);
        assert_eq!(d[0].install_marker, Some(PathBuf::from("H")));
    }

    #[test]
    fn duplicate_ids_are_refused() {
        let one = FAKE.trim().trim_start_matches('[').trim_end_matches(']');
        let err = parse(&format!("[{one},{one}]"), Path::new("H")).unwrap_err();
        assert!(err.contains("fake"), "{err}");
    }

    #[test]
    fn paths_that_leave_home_are_refused() {
        for bad in ["../outside/skills", "C:/Windows/skills", "/etc/skills", "a/../../b"] {
            let json = FAKE.replace(".fake/skills", bad);
            assert!(parse(&json, Path::new("H")).is_err(), "{bad} should be refused");
        }
    }

    #[test]
    fn an_unknown_link_mode_is_refused() {
        assert!(parse(&FAKE.replace("junction", "teleport"), Path::new("H")).is_err());
    }

    #[test]
    fn the_bundled_file_parses() {
        assert!(parse(BUNDLED, Path::new("H")).is_ok());
    }

    #[test]
    fn home_dir_reads_userprofile_or_home() {
        // The test machine always has one of the two set.
        assert!(home_dir().is_some());
    }

    // ---- apply_settings ----

    use crate::settings::Settings;

    fn settings_with(f: impl FnOnce(&mut Settings)) -> Settings {
        let mut s = Settings { shared_dir: "S".into(), ..Settings::default() };
        f(&mut s);
        s
    }

    #[test]
    fn default_settings_change_nothing() {
        let before = defs();
        assert_eq!(apply_settings(defs(), &settings_with(|_| {})), before);
    }

    #[test]
    fn a_custom_folder_replaces_the_default() {
        let out = apply_settings(
            defs(),
            &settings_with(|s| {
                s.harness_overrides.insert("codex".into(), "D:/my-codex".into());
            }),
        );
        let codex = out.iter().find(|d| d.id == "codex").unwrap();
        assert_eq!(codex.skills_dir, Some(PathBuf::from("D:/my-codex")));
        assert_eq!(out.iter().find(|d| d.id == "claude-code").unwrap().skills_dir, get("claude-code").skills_dir);
    }

    #[test]
    fn a_custom_folder_makes_its_parent_the_install_marker() {
        let out = apply_settings(
            defs(),
            &settings_with(|s| {
                s.harness_overrides.insert("codex".into(), "D:/tools/codex-skills".into());
            }),
        );
        let codex = out.iter().find(|d| d.id == "codex").unwrap();
        assert_eq!(codex.install_marker, Some(PathBuf::from("D:/tools")));
    }

    #[test]
    fn every_harness_with_a_folder_has_an_install_marker_under_home() {
        for d in defs() {
            if d.skills_dir.is_some() {
                assert!(d.install_marker.is_some(), "{} has no install marker", d.id);
            }
        }
        assert_eq!(get("antigravity").install_marker, Some(Path::new("H").join(".gemini")));
        assert_eq!(get("agents").install_marker, Some(PathBuf::from("H")));
    }

    #[test]
    fn paseo_can_be_given_a_folder() {
        let out = apply_settings(
            defs(),
            &settings_with(|s| {
                s.harness_overrides.insert("paseo".into(), "D:/proj/.agents/skills".into());
            }),
        );
        assert!(out.iter().find(|d| d.id == "paseo").unwrap().skills_dir.is_some());
    }

    #[test]
    fn a_custom_harness_is_added_after_the_built_in_ones() {
        let out = apply_settings(
            defs(),
            &settings_with(|s| {
                s.custom_harnesses.push(crate::settings::CustomHarness {
                    id: "custom-zed".into(),
                    display_name: "Zed".into(),
                    skills_dir: "D:/zed/skills".into(),
                    link_mode: LinkMode::Copy,
                });
            }),
        );
        assert_eq!(out.len(), defs().len() + 1);
        let z = out.last().unwrap();
        assert_eq!(z.id, "custom-zed");
        assert_eq!(z.display_name, "Zed");
        assert_eq!(z.skills_dir, Some(PathBuf::from("D:/zed/skills")));
        assert_eq!(z.install_marker, Some(PathBuf::from("D:/zed/skills")), "found only when its own folder exists");
        assert!(z.legacy_dirs.is_empty());
        assert_eq!(z.link_mode, LinkMode::Copy);
        assert_eq!(z.supports_hooks, HookSupport::No);
        assert!(z.note.is_some());
    }

    #[test]
    fn a_link_mode_override_replaces_the_default() {
        let out = apply_settings(
            defs(),
            &settings_with(|s| {
                s.link_mode_overrides.insert("antigravity".into(), LinkMode::Junction);
                s.link_mode_overrides.insert("codex".into(), LinkMode::Copy);
            }),
        );
        assert_eq!(out.iter().find(|d| d.id == "antigravity").unwrap().link_mode, LinkMode::Junction);
        assert_eq!(out.iter().find(|d| d.id == "codex").unwrap().link_mode, LinkMode::Copy);
    }

    #[test]
    fn unknown_ids_are_ignored_and_order_is_kept() {
        let out = apply_settings(
            defs(),
            &settings_with(|s| {
                s.harness_overrides.insert("ghost".into(), "D:/x".into());
            }),
        );
        let ids: Vec<_> = out.iter().map(|d| d.id.clone()).collect();
        let before: Vec<_> = defs().into_iter().map(|d| d.id).collect();
        assert_eq!(ids, before);
    }
}
