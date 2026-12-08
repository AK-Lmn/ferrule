//! Ferrule's own files for auto-trigger, under `%APPDATA%\Ferrule`: which harnesses have it on,
//! and the trigger rules a person wrote per skill. Nothing here is stored in a skill folder.
//! Standalone on purpose: the small `ferrule-hook` binary reads these without the app's GUI parts.

use crate::matcher::Triggers;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// The Ferrule data folder, `%APPDATA%\Ferrule`.
pub fn ferrule_dir(home: &Path) -> PathBuf {
    let base = std::env::var_os("APPDATA").filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or_else(|| home.join("AppData").join("Roaming"));
    base.join("Ferrule")
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HarnessAuto {
    pub enabled: bool,
    /// Where the hook looks for this harness's skills, as Ferrule resolved it when switching on.
    pub skills_dir: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AutoConfig {
    pub version: u32,
    pub harnesses: BTreeMap<String, HarnessAuto>,
}

impl Default for AutoConfig {
    fn default() -> Self {
        AutoConfig { version: 1, harnesses: BTreeMap::new() }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TriggerFile {
    pub version: u32,
    /// Keyed by the skill's lowercase name, so every copy of a skill shares one set of rules.
    pub skills: BTreeMap<String, Triggers>,
}

impl Default for TriggerFile {
    fn default() -> Self {
        TriggerFile { version: 1, skills: BTreeMap::new() }
    }
}

pub fn config_path(dir: &Path) -> PathBuf {
    dir.join("auto.json")
}

pub fn triggers_path(dir: &Path) -> PathBuf {
    dir.join("triggers.json")
}

pub fn state_path(dir: &Path) -> PathBuf {
    dir.join("hook-state.json")
}

/// A missing file is the default. A corrupt one is an error and is left alone.
pub(crate) fn load<T: for<'de> Deserialize<'de> + Default>(path: &Path) -> Result<T, String> {
    match fs::read_to_string(path) {
        Ok(text) => serde_json::from_str(&text).map_err(|e| format!("{} is not valid JSON: {e}", path.display())),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(T::default()),
        Err(e) => Err(format!("cannot read {}: {e}", path.display())),
    }
}

/// Writes next to the target and renames, so a reader never sees half a file.
pub fn save_json<T: Serialize>(path: &Path, value: &T) -> Result<(), String> {
    let json = serde_json::to_string_pretty(value).map_err(|e| format!("cannot serialize {}: {e}", path.display()))?;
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

pub fn load_config(dir: &Path) -> Result<AutoConfig, String> {
    load(&config_path(dir))
}

pub fn save_config(dir: &Path, cfg: &AutoConfig) -> Result<(), String> {
    save_json(&config_path(dir), cfg)
}

pub fn load_triggers(dir: &Path) -> Result<TriggerFile, String> {
    load(&triggers_path(dir))
}

pub fn save_triggers(dir: &Path, file: &TriggerFile) -> Result<(), String> {
    save_json(&triggers_path(dir), file)
}
