//! Switching Claude Code's auto-trigger hook on and off in `~/.claude/settings.json`.
//!
//! That file is the person's own. Ferrule edits it in one narrow way: it adds, updates or removes
//! the single `UserPromptSubmit` command that runs `ferrule-hook`, and nothing else. Their other
//! hooks and settings keep their values and their order. A file Ferrule cannot read as JSON is left
//! exactly as it is. The first change keeps a copy of the original beside it.

use serde::Serialize;
use serde_json::{Map, Value};
use std::fs;
use std::path::Path;

#[cfg(test)]
#[path = "hooks_tests.rs"]
mod tests;

const EVENT: &str = "UserPromptSubmit";
/// Seconds the harness waits for the hook before moving on without it.
const HOOK_TIMEOUT_SECS: u64 = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    Changed,
    Unchanged,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HookStatus {
    /// A Ferrule hook is in the file.
    pub enabled: bool,
    /// It points at the hook program Ferrule would use now.
    pub current: bool,
    /// Claude Code has `disableAllHooks` on, so no hook runs whatever this says.
    pub hooks_disabled: bool,
}

/// `"C:/path with spaces/ferrule-hook.exe" claude-code`. Forward slashes work in every shell Claude Code uses.
pub fn command_for(exe: &Path, harness: &str) -> String {
    format!("\"{}\" {harness}", exe.to_string_lossy().replace('\\', "/"))
}

/// True for a command whose program is `ferrule-hook`, however the path is written.
pub fn is_ours(command: &str) -> bool {
    let c = command.trim();
    let first = match c.strip_prefix('"') {
        Some(rest) => rest.split('"').next().unwrap_or(""),
        None => c.split_whitespace().next().unwrap_or(""),
    };
    let norm = first.replace('\\', "/");
    let base = norm.rsplit('/').next().unwrap_or("").to_lowercase();
    base == "ferrule-hook" || base == "ferrule-hook.exe"
}

struct Loaded {
    value: Value,
    original: String,
    bom: bool,
    crlf: bool,
}

fn read(path: &Path) -> Result<Option<Loaded>, String> {
    let original = match fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("cannot read {}: {e}", path.display())),
    };
    let bom = original.starts_with('\u{feff}');
    let body = original.trim_start_matches('\u{feff}');
    let value: Value = serde_json::from_str(body).map_err(|e| format!("{} is not valid JSON ({e}). Ferrule left it alone.", path.display()))?;
    if !value.is_object() {
        return Err(format!("{} is not a settings object. Ferrule left it alone.", path.display()));
    }
    let crlf = body.contains("\r\n");
    Ok(Some(Loaded { value, original, bom, crlf }))
}

fn odd(path: &Path, what: &str) -> String {
    format!("{} has {what}, which Ferrule does not know how to edit. It left the file alone.", path.display())
}

/// The `UserPromptSubmit` groups, checked for shape. `None` when there are none.
fn groups<'a>(root: &'a mut Map<String, Value>, path: &Path) -> Result<Option<&'a mut Vec<Value>>, String> {
    let Some(hooks) = root.get_mut("hooks") else { return Ok(None) };
    let hooks = hooks.as_object_mut().ok_or_else(|| odd(path, "\"hooks\" that is not an object"))?;
    let Some(list) = hooks.get_mut(EVENT) else { return Ok(None) };
    let list = list.as_array_mut().ok_or_else(|| odd(path, &format!("\"{EVENT}\" that is not a list")))?;
    if list.iter().any(|g| !g.is_object()) {
        return Err(odd(path, &format!("an entry in \"{EVENT}\" that is not an object")));
    }
    Ok(Some(list))
}

fn commands_of(group: &Value) -> impl Iterator<Item = &Value> {
    group.get("hooks").and_then(Value::as_array).into_iter().flatten()
}

fn write(path: &Path, loaded: Option<&Loaded>, value: &Value) -> Result<(), String> {
    if let Some(l) = loaded {
        let backup = path.with_file_name(format!("{}.ferrule-backup", path.file_name().map(|n| n.to_string_lossy()).unwrap_or_default()));
        if !backup.exists() {
            fs::write(&backup, &l.original).map_err(|e| format!("cannot back up {}: {e}", path.display()))?;
        }
    }
    let mut text = serde_json::to_string_pretty(value).map_err(|e| format!("cannot serialize settings: {e}"))?;
    text.push('\n');
    if loaded.is_some_and(|l| l.crlf) {
        text = text.replace('\n', "\r\n");
    }
    if loaded.is_some_and(|l| l.bom) {
        text.insert(0, '\u{feff}');
    }
    let tmp = path.with_extension("json.ferrule-tmp");
    let written = fs::write(&tmp, text).and_then(|_| fs::rename(&tmp, path));
    if let Err(e) = written {
        let _ = fs::remove_file(&tmp);
        return Err(format!("cannot write {}: {e}", path.display()));
    }
    Ok(())
}

/// Adds the hook, or points an existing Ferrule hook at `command`. Nothing is written when the file
/// already says that.
pub fn enable(path: &Path, command: &str) -> Result<Change, String> {
    match path.parent() {
        Some(parent) if parent.is_dir() => {}
        other => {
            let shown = other.map(|p| p.display().to_string()).unwrap_or_default();
            return Err(format!("Claude Code does not look installed: {shown} is missing."));
        }
    }
    let loaded = read(path)?;
    let mut value = loaded.as_ref().map(|l| l.value.clone()).unwrap_or_else(|| Value::Object(Map::new()));
    let before = value.clone();
    let root = value.as_object_mut().expect("checked to be an object");

    if groups(root, path)?.is_none() {
        let hooks = root.entry("hooks").or_insert_with(|| Value::Object(Map::new())).as_object_mut().expect("checked above");
        hooks.entry(EVENT).or_insert_with(|| Value::Array(Vec::new()));
    }
    let list = groups(root, path)?.expect("just created");

    // Keep the first Ferrule hook (updated in place) and drop any repeats. A group only Ferrule's
    // repeats were in goes too; a group that was already empty is theirs and stays.
    let mut kept = false;
    let mut emptied: Vec<usize> = Vec::new();
    for (i, group) in list.iter_mut().enumerate() {
        let Some(hooks) = group.get_mut("hooks").and_then(Value::as_array_mut) else { continue };
        let before = hooks.len();
        hooks.retain_mut(|h| {
            if !is_ours(h.get("command").and_then(Value::as_str).unwrap_or("")) {
                return true;
            }
            if kept {
                return false;
            }
            kept = true;
            h["command"] = Value::String(command.to_string());
            true
        });
        if before > 0 && hooks.is_empty() {
            emptied.push(i);
        }
    }
    for i in emptied.into_iter().rev() {
        list.remove(i);
    }
    if !kept {
        list.push(serde_json::json!({
            "hooks": [{ "type": "command", "command": command, "timeout": HOOK_TIMEOUT_SECS }]
        }));
    }

    if value == before {
        return Ok(Change::Unchanged);
    }
    write(path, loaded.as_ref(), &value)?;
    Ok(Change::Changed)
}

/// Removes every Ferrule hook and any container that removal left empty. Their own hooks stay.
pub fn disable(path: &Path) -> Result<Change, String> {
    let Some(loaded) = read(path)? else { return Ok(Change::Unchanged) };
    let mut value = loaded.value.clone();
    let root = value.as_object_mut().expect("checked to be an object");

    let mut removed = false;
    if let Some(list) = groups(root, path)? {
        for group in list.iter_mut() {
            let Some(hooks) = group.get_mut("hooks").and_then(Value::as_array_mut) else { continue };
            let before = hooks.len();
            hooks.retain(|h| !is_ours(h.get("command").and_then(Value::as_str).unwrap_or("")));
            if hooks.len() != before {
                removed = true;
            }
        }
        if removed {
            list.retain(|g| !g.get("hooks").and_then(Value::as_array).is_some_and(Vec::is_empty));
        }
    }
    if !removed {
        return Ok(Change::Unchanged);
    }
    // Tidy only what removal emptied.
    let hooks = root.get_mut("hooks").and_then(Value::as_object_mut).expect("had a list");
    if hooks.get(EVENT).and_then(Value::as_array).is_some_and(Vec::is_empty) {
        hooks.remove(EVENT);
    }
    if hooks.is_empty() {
        root.remove("hooks");
    }
    write(path, Some(&loaded), &value)?;
    Ok(Change::Changed)
}

/// Reads the file and says where things stand. Writes nothing.
pub fn status(path: &Path, expected_command: &str) -> Result<HookStatus, String> {
    let Some(loaded) = read(path)? else { return Ok(HookStatus { enabled: false, current: false, hooks_disabled: false }) };
    let hooks_disabled = loaded.value.get("disableAllHooks").and_then(Value::as_bool).unwrap_or(false);
    let mut value = loaded.value;
    let root = value.as_object_mut().expect("checked to be an object");
    let (mut enabled, mut current) = (false, false);
    if let Some(list) = groups(root, path)? {
        for group in list.iter() {
            for h in commands_of(group) {
                let c = h.get("command").and_then(Value::as_str).unwrap_or("");
                if is_ours(c) {
                    enabled = true;
                    current |= c == expected_command;
                }
            }
        }
    }
    Ok(HookStatus { enabled, current, hooks_disabled })
}
