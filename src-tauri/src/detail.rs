//! What the skill detail row shows: SKILL.md, the files next to it and where it came from.
//! Read-only, apart from asking Explorer to open the folder.

use crate::{ledger, sources};
use serde::Serialize;
use std::fs;
use std::path::Path;

const MAX_DEPTH: usize = 32;

pub const MAX_TEXT: usize = 64 * 1024;
pub const MAX_FILES: usize = 200;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileEntry {
    pub path: String,
    pub size: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Detail {
    pub skill_md: String,
    pub truncated: bool,
    pub files: Vec<FileEntry>,
    pub file_count: usize,
    pub source: Option<crate::sources::Record>,
}

fn require_skill(skill: &Path) -> Result<(), String> {
    if skill.join("SKILL.md").is_file() {
        Ok(())
    } else {
        Err(format!("{} is not a skill folder (no SKILL.md)", skill.display()))
    }
}

pub fn detail(skill: &Path, sources_path: &Path) -> Result<Detail, String> {
    require_skill(skill)?;
    let bytes = fs::read(skill.join("SKILL.md")).map_err(|e| format!("cannot read SKILL.md: {e}"))?;
    let text = String::from_utf8_lossy(&bytes);
    let truncated = text.len() > MAX_TEXT;
    let mut cut = text.len().min(MAX_TEXT);
    while !text.is_char_boundary(cut) {
        cut -= 1;
    }
    let mut files = Vec::new();
    walk(skill, skill, 0, &mut files);
    files.sort_by(|a, b| a.path.cmp(&b.path));
    let file_count = files.len();
    files.truncate(MAX_FILES);
    let key = skill.to_string_lossy();
    let source = sources::load(sources_path)?.into_iter().find(|r| ledger::same_path(&r.skill_id, &key));
    Ok(Detail { skill_md: text[..cut].to_string(), truncated, files, file_count, source })
}

/// Files under `dir`, with paths relative to `root` in forward slashes. Links inside a skill are
/// listed by name but not followed.
fn walk(root: &Path, dir: &Path, depth: usize, out: &mut Vec<FileEntry>) {
    if depth > MAX_DEPTH {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(meta) = fs::symlink_metadata(&path) else { continue };
        let rel = path.strip_prefix(root).map(|p| p.to_string_lossy().replace('\\', "/")).unwrap_or_default();
        if meta.is_dir() {
            walk(root, &path, depth + 1, out);
        } else {
            out.push(FileEntry { path: rel, size: meta.len() });
        }
    }
}

/// Opens the skill's folder in Explorer.
pub fn open_folder(skill: &Path) -> Result<(), String> {
    require_skill(skill)?;
    #[cfg(windows)]
    let program = "explorer";
    #[cfg(target_os = "macos")]
    let program = "open";
    #[cfg(all(unix, not(target_os = "macos")))]
    let program = "xdg-open";
    std::process::Command::new(program)
        .arg(skill)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("cannot open {}: {e}", skill.display()))
}

#[cfg(test)]
#[path = "detail_tests.rs"]
mod tests;
