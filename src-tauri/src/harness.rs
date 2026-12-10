//! Where each agent harness keeps its skills, and how Ferrule should deploy into it.
//! The folders and quirks were checked against real installs on Windows 11.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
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
    pub id: &'static str,
    pub display_name: &'static str,
    /// Global skills folder. `None` when the harness has no global folder.
    pub skills_dir: Option<PathBuf>,
    /// Old folders the harness no longer reads. Skills found here are flagged stale.
    pub legacy_dirs: Vec<PathBuf>,
    pub supports_hooks: HookSupport,
    pub link_mode: LinkMode,
    pub note: Option<&'static str>,
    /// Folder whose existence means the harness is installed. Ferrule never creates it.
    #[serde(skip)]
    pub install_marker: Option<PathBuf>,
}

pub fn registry(home: &Path) -> Vec<HarnessDef> {
    let skills = |parts: &[&str]| {
        let mut p = home.to_path_buf();
        p.extend(parts);
        p.push("skills");
        p
    };
    let at = |parts: &[&str]| {
        let mut p = home.to_path_buf();
        p.extend(parts);
        Some(p)
    };
    vec![
        HarnessDef {
            id: "claude-code",
            display_name: "Claude Code",
            skills_dir: Some(skills(&[".claude"])),
            legacy_dirs: vec![],
            supports_hooks: HookSupport::Yes,
            link_mode: LinkMode::Junction,
            note: None,
            install_marker: at(&[".claude"]),
        },
        HarnessDef {
            id: "codex",
            display_name: "Codex",
            skills_dir: Some(skills(&[".codex"])),
            legacy_dirs: vec![],
            supports_hooks: HookSupport::BestEffort,
            link_mode: LinkMode::Junction,
            note: Some("Also reads the shared .agents folder."),
            install_marker: at(&[".codex"]),
        },
        HarnessDef {
            id: "opencode",
            display_name: "OpenCode",
            skills_dir: Some(skills(&[".config", "opencode"])),
            legacy_dirs: vec![],
            supports_hooks: HookSupport::BestEffort,
            link_mode: LinkMode::Junction,
            note: None,
            install_marker: at(&[".config", "opencode"]),
        },
        HarnessDef {
            id: "antigravity",
            display_name: "Antigravity",
            skills_dir: Some(skills(&[".gemini", "config"])),
            legacy_dirs: vec![skills(&[".gemini", "antigravity"])],
            supports_hooks: HookSupport::No,
            link_mode: LinkMode::Copy,
            note: Some("Ignores junctions, so skills must be real copies."),
            install_marker: at(&[".gemini"]),
        },
        HarnessDef {
            id: "paseo",
            display_name: "Paseo",
            skills_dir: None,
            legacy_dirs: vec![],
            supports_hooks: HookSupport::No,
            link_mode: LinkMode::Junction,
            note: Some("No global skills folder. It reads .agents/skills inside each project."),
            install_marker: at(&[".paseo"]),
        },
        HarnessDef {
            id: "agents",
            display_name: "Shared (.agents)",
            skills_dir: Some(skills(&[".agents"])),
            legacy_dirs: vec![],
            supports_hooks: HookSupport::No,
            link_mode: LinkMode::Junction,
            note: Some("Open convention read by Codex and Paseo."),
            install_marker: Some(home.to_path_buf()),
        },
    ]
}

/// Applies the user's settings: custom skills folders and link modes replace registry defaults.
pub fn apply_settings(mut defs: Vec<HarnessDef>, settings: &crate::settings::Settings) -> Vec<HarnessDef> {
    for def in &mut defs {
        if let Some(dir) = settings.harness_overrides.get(def.id) {
            let dir = PathBuf::from(dir);
            def.install_marker = dir.parent().map(Path::to_path_buf);
            def.skills_dir = Some(dir);
        }
        if let Some(mode) = settings.link_mode_overrides.get(def.id) {
            def.link_mode = *mode;
        }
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
mod tests {
    use super::*;

    fn defs() -> Vec<HarnessDef> {
        registry(Path::new("H"))
    }

    fn get(id: &str) -> HarnessDef {
        defs().into_iter().find(|d| d.id == id).unwrap_or_else(|| panic!("no harness {id}"))
    }

    #[test]
    fn lists_the_supported_harnesses_in_order() {
        let ids: Vec<_> = defs().iter().map(|d| d.id).collect();
        assert_eq!(ids, ["claude-code", "codex", "opencode", "antigravity", "paseo", "agents"]);
    }

    #[test]
    fn ids_are_unique() {
        let mut ids: Vec<_> = defs().iter().map(|d| d.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), 6);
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
        let ids: Vec<_> = out.iter().map(|d| d.id).collect();
        assert_eq!(ids, ["claude-code", "codex", "opencode", "antigravity", "paseo", "agents"]);
    }
}
