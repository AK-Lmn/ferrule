//! Installs and removes Ferrule's auto-trigger plugin for OpenCode 2.
//!
//! OpenCode loads every folder under `<config>/plugins/` on its own, so switching on is two small
//! files in `<config>/plugins/ferrule/` and nothing else: `opencode.json` is never read or changed.
//! The plugin asks `ferrule-hook.exe` which skills fit a prompt, so there is one matcher, not two.

use std::fs;
use std::path::{Path, PathBuf};

#[cfg(test)]
#[path = "opencode_tests.rs"]
mod tests;

const TEMPLATE: &str = include_str!("../plugins/opencode-server.js");
const MARKER: &str = "ferrule-managed";
const PACKAGE_NAME: &str = "ferrule-opencode-plugin";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PluginStatus {
    /// Ferrule's plugin is in OpenCode's plugins folder.
    pub installed: bool,
    /// It names the hook program where it is now.
    pub current: bool,
}

fn plugin_dir(config: &Path) -> PathBuf {
    config.join("plugins").join("ferrule")
}

fn json_string(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".to_string())
}

/// The plugin file, with the hook program's path written in.
pub fn render_server(hook_exe: &Path) -> String {
    TEMPLATE
        .replacen("__FERRULE_COMMAND__", &json_string(&hook_exe.to_string_lossy()), 1)
        .replacen("__FERRULE_ARGS__", "[\"opencode\"]", 1)
}

fn package_json() -> String {
    let v = serde_json::json!({
        "name": PACKAGE_NAME,
        "version": "0.0.0",
        "description": "Ferrule auto-trigger for OpenCode. Written by Ferrule; turn off auto-trigger there to remove it.",
        "type": "module",
        "private": true
    });
    let mut s = serde_json::to_string_pretty(&v).unwrap_or_default();
    s.push('\n');
    s
}

fn is_ours(server_js: &str) -> bool {
    server_js.lines().next().is_some_and(|l| l.contains(MARKER))
}

fn is_empty_dir(p: &Path) -> bool {
    fs::read_dir(p).map(|mut d| d.next().is_none()).unwrap_or(false)
}

fn foreign(d: &Path) -> String {
    format!("{} holds a plugin that was not made by Ferrule, so it was left alone.", d.display())
}

/// What is in the plugin folder. `Err` when something is there that is not Ferrule's.
pub fn status(config: &Path, hook_exe: &Path) -> Result<PluginStatus, String> {
    let d = plugin_dir(config);
    let off = PluginStatus { installed: false, current: false };
    if !d.exists() {
        return Ok(off);
    }
    if !d.is_dir() {
        return Err(foreign(&d));
    }
    match fs::read_to_string(d.join("server.js")) {
        Ok(s) if is_ours(&s) => Ok(PluginStatus { installed: true, current: s == render_server(hook_exe) }),
        Ok(_) => Err(foreign(&d)),
        Err(_) if is_empty_dir(&d) => Ok(off),
        Err(_) => Err(foreign(&d)),
    }
}

fn write_atomic(path: &Path, text: &str) -> Result<(), String> {
    let tmp = path.with_extension("tmp");
    let done = fs::write(&tmp, text).and_then(|_| fs::rename(&tmp, path));
    if let Err(e) = done {
        let _ = fs::remove_file(&tmp);
        return Err(format!("cannot write {}: {e}", path.display()));
    }
    Ok(())
}

/// Puts the plugin in place, or brings it up to date. Never creates OpenCode's own folder.
pub fn enable(config: &Path, hook_exe: &Path) -> Result<(), String> {
    if !config.is_dir() {
        return Err(format!("OpenCode's folder {} does not exist.", config.display()));
    }
    status(config, hook_exe)?;
    let d = plugin_dir(config);
    fs::create_dir_all(&d).map_err(|e| format!("cannot create {}: {e}", d.display()))?;
    let server = render_server(hook_exe);
    if fs::read_to_string(d.join("server.js")).ok().as_deref() != Some(server.as_str()) {
        write_atomic(&d.join("server.js"), &server)?;
    }
    let pkg = package_json();
    if fs::read_to_string(d.join("package.json")).ok().as_deref() != Some(pkg.as_str()) {
        write_atomic(&d.join("package.json"), &pkg)?;
    }
    Ok(())
}

/// Removes the two files Ferrule wrote, then the folder if nothing else is in it.
pub fn disable(config: &Path) -> Result<(), String> {
    let d = plugin_dir(config);
    if !d.exists() {
        return Ok(());
    }
    if !d.is_dir() {
        return Err(foreign(&d));
    }
    match fs::read_to_string(d.join("server.js")) {
        Ok(s) if is_ours(&s) => {}
        Ok(_) => return Err(foreign(&d)),
        Err(_) if is_empty_dir(&d) => return Ok(()),
        Err(_) => return Err(foreign(&d)),
    }
    fs::remove_file(d.join("server.js")).map_err(|e| format!("cannot remove {}: {e}", d.join("server.js").display()))?;
    let pkg = d.join("package.json");
    let ours = fs::read_to_string(&pkg)
        .ok()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .is_some_and(|v| v.get("name").and_then(|n| n.as_str()) == Some(PACKAGE_NAME));
    if ours {
        let _ = fs::remove_file(&pkg);
    }
    if is_empty_dir(&d) {
        let _ = fs::remove_dir(&d);
    }
    Ok(())
}
