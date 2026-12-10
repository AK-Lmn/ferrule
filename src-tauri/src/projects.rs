//! Project skills: the `.claude/skills`, `.agents/skills` and `.opencode/skills` folders inside
//! project folders the user adds. The list lives in `%APPDATA%\Ferrule\projects.json`, apart
//! from the settings file. Scanning only reads.

use crate::ledger::same_path;
use crate::scanner::scan_dir;
use serde::Serialize;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectSkill {
    pub name: String,
    pub description: String,
    pub path: String,
    pub place: String,
    pub harnesses: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectScan {
    pub dir: String,
    pub name: String,
    pub skills: Vec<ProjectSkill>,
    pub error: Option<String>,
}

/// Each project folder a harness reads, and the harnesses that read it.
const PLACES: &[(&str, &[&str])] = &[
    (".claude/skills", &["Claude Code"]),
    (".agents/skills", &["Codex", "Paseo"]),
    (".opencode/skills", &["OpenCode"]),
];

#[derive(Serialize, serde::Deserialize, Default)]
#[serde(default)]
struct File {
    version: u32,
    projects: Vec<String>,
}

pub fn default_path(home: &Path) -> std::path::PathBuf {
    crate::ledger::default_path(home).with_file_name("projects.json")
}

/// A missing file is an empty list. A corrupt one is an error and is left alone.
pub fn load(path: &Path) -> Result<Vec<String>, String> {
    match fs::read_to_string(path) {
        Ok(text) => serde_json::from_str::<File>(&text)
            .map(|f| f.projects)
            .map_err(|e| format!("{} is not valid JSON: {e}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(format!("cannot read {}: {e}", path.display())),
    }
}

fn save(path: &Path, projects: &[String]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
    }
    let json = serde_json::to_string_pretty(&File { version: 1, projects: projects.to_vec() }).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, json).and_then(|_| fs::rename(&tmp, path)).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("cannot write {}: {e}", path.display())
    })
}

pub fn add(path: &Path, dir: &str) -> Result<Vec<String>, String> {
    let d = Path::new(dir.trim());
    if !d.is_absolute() {
        return Err(format!("A project folder must be a full path, got {dir:?}"));
    }
    if !d.is_dir() {
        return Err(format!("{} is not a folder on this PC", d.display()));
    }
    let mut list = load(path)?;
    if !list.iter().any(|p| same_path(p, dir.trim())) {
        list.push(dir.trim().to_string());
        save(path, &list)?;
    }
    Ok(list)
}

pub fn remove(path: &Path, dir: &str) -> Result<Vec<String>, String> {
    let mut list = load(path)?;
    let before = list.len();
    list.retain(|p| !same_path(p, dir));
    if list.len() != before {
        save(path, &list)?;
    }
    Ok(list)
}

pub fn scan(dirs: &[String]) -> Vec<ProjectScan> {
    dirs.iter()
        .map(|dir| {
            let root = Path::new(dir);
            let name = root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| dir.clone());
            if !root.is_dir() {
                return ProjectScan { dir: dir.clone(), name, skills: Vec::new(), error: Some("Folder not found. Was it moved or deleted?".into()) };
            }
            let mut skills = Vec::new();
            let mut problems = Vec::new();
            for (place, harnesses) in PLACES {
                match scan_dir(&root.join(place)) {
                    Ok(found) => skills.extend(found.entries.into_iter().map(|e| ProjectSkill {
                        name: e.name,
                        description: e.description,
                        path: e.path.to_string_lossy().into_owned(),
                        place: place.to_string(),
                        harnesses: harnesses.iter().map(|h| h.to_string()).collect(),
                    })),
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                    Err(e) => problems.push(format!("{place}: {e}")),
                }
            }
            ProjectScan { dir: dir.clone(), name, skills, error: (!problems.is_empty()).then(|| problems.join("; ")) }
        })
        .collect()
}

#[cfg(test)]
#[path = "projects_tests.rs"]
mod tests;
