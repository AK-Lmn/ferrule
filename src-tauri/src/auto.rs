//! The Auto screen's logic: which harnesses can have auto-trigger, switching it on and off, testing a
//! prompt, and saving per-skill rules. Everything it writes is either Ferrule's own file or the one
//! hook entry in Claude Code's settings (see `hooks`).

use crate::harness::{HarnessDef, HookSupport};
use crate::matcher::{self, Strength, Triggers};
use crate::{autoconf, hookrun, hooks, opencode};
use serde::Serialize;
use std::path::{Path, PathBuf};

#[cfg(test)]
#[path = "auto_tests.rs"]
mod tests;

const MAX_RULES: usize = 50;
const MAX_RULE_CHARS: usize = 200;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HarnessAutoView {
    pub id: String,
    pub display_name: String,
    pub support: HookSupport,
    /// Ferrule can switch auto-trigger on for this harness. False means it uses its own matching.
    pub switchable: bool,
    /// Ferrule's hook is in place and switched on.
    pub enabled: bool,
    pub can_enable: bool,
    /// Why it cannot be switched on right now.
    pub blocker: Option<String>,
    /// What auto-trigger means for this harness, in plain words.
    pub explain: String,
    /// The hook is there but points at an older location of the app.
    pub out_of_date: bool,
    /// Claude Code has all hooks switched off, so nothing runs whatever Ferrule does.
    pub hooks_disabled: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoView {
    pub harnesses: Vec<HarnessAutoView>,
    pub hook_exe: String,
    pub hook_exe_found: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TestMatch {
    pub name: String,
    /// `load` or `suggest`.
    pub action: String,
    pub reason: String,
    pub score: f32,
}

fn claude_settings(home: &Path) -> PathBuf {
    home.join(".claude").join("settings.json")
}

fn explain(def: &HarnessDef) -> String {
    match def.id.as_str() {
        "claude-code" => "Claude Code runs a Ferrule hook on every prompt. A strong match loads the skill; a weaker one is only suggested.".into(),
        "opencode" => "Ferrule adds a small plugin to OpenCode's plugins folder. On each prompt it adds the text of a strongly matching skill for that prompt. Works with OpenCode 2; OpenCode 1 does not load it.".into(),
        "agents" => "This is a shared folder, not a program, so nothing runs prompts here. The harnesses that read it use their own matching of each skill's description.".into(),
        _ => format!("{} has no prompt hook Ferrule can use. It relies on its own matching of each skill's description.", def.display_name),
    }
}

/// Where each harness stands. Reads files, writes nothing.
pub fn view(defs: &[HarnessDef], home: &Path, dir: &Path, hook_exe: &Path) -> AutoView {
    let found = hook_exe.is_file();
    let cfg = autoconf::load_config(dir).unwrap_or_default();
    let command = hooks::command_for(hook_exe, "claude-code");
    let harnesses = defs
        .iter()
        .map(|def| {
            let mut v = HarnessAutoView {
                id: def.id.to_string(),
                display_name: def.display_name.to_string(),
                support: def.supports_hooks,
                switchable: is_switchable(&def.id),
                enabled: false,
                can_enable: false,
                blocker: None,
                explain: explain(def),
                out_of_date: false,
                hooks_disabled: false,
                error: None,
            };
            if !v.switchable {
                return v;
            }
            if !def.install_marker.as_deref().is_some_and(Path::is_dir) {
                let place = def.install_marker.as_deref().map(|p| p.display().to_string()).unwrap_or_default();
                v.blocker = Some(format!("{} does not look installed ({place} is missing).", def.display_name));
            } else if def.skills_dir.is_none() {
                v.blocker = Some(format!("{} has no skills folder set.", def.display_name));
            } else if !found {
                v.blocker = Some(format!("ferrule-hook.exe is missing next to Ferrule ({}). Reinstall Ferrule.", hook_exe.display()));
            }
            v.can_enable = v.blocker.is_none();
            let flagged = cfg.harnesses.get(&def.id).is_some_and(|h| h.enabled);
            if def.id == "opencode" {
                let config = def.install_marker.as_deref().unwrap_or(Path::new(""));
                match opencode::status(config, hook_exe) {
                    Ok(s) => {
                        v.enabled = s.installed && flagged;
                        v.out_of_date = s.installed && !s.current;
                    }
                    Err(e) => v.error = Some(e),
                }
            } else {
                match hooks::status(&claude_settings(home), &command) {
                    Ok(s) => {
                        v.enabled = s.enabled && flagged;
                        v.out_of_date = s.enabled && !s.current;
                        v.hooks_disabled = s.hooks_disabled;
                    }
                    Err(e) => v.error = Some(e),
                }
            }
            v
        })
        .collect();
    AutoView { harnesses, hook_exe: hook_exe.display().to_string(), hook_exe_found: found }
}

fn is_switchable(id: &str) -> bool {
    matches!(id, "claude-code" | "opencode")
}

/// Puts the harness's hook or plugin in place.
fn install(def: &HarnessDef, home: &Path, hook_exe: &Path) -> Result<(), String> {
    match def.id.as_str() {
        "opencode" => {
            let config = def.install_marker.as_deref().ok_or_else(|| format!("{} has no config folder.", def.display_name))?;
            opencode::enable(config, hook_exe)
        }
        _ => hooks::enable(&claude_settings(home), &hooks::command_for(hook_exe, &def.id)).map(|_| ()),
    }
}

/// Takes the harness's hook or plugin out, leaving everything else as it was.
fn uninstall(def: &HarnessDef, home: &Path) -> Result<(), String> {
    match def.id.as_str() {
        "opencode" => match def.install_marker.as_deref() {
            Some(config) => opencode::disable(config),
            None => Ok(()),
        },
        _ => hooks::disable(&claude_settings(home)).map(|_| ()),
    }
}

/// Switches auto-trigger on or off for a harness. Switching on again repairs an out-of-date hook.
pub fn set_enabled(defs: &[HarnessDef], home: &Path, dir: &Path, hook_exe: &Path, id: &str, on: bool) -> Result<(), String> {
    let def = defs.iter().find(|d| d.id == *id).ok_or_else(|| format!("unknown harness {id:?}"))?;
    if !is_switchable(id) {
        return Err(format!("Auto-trigger cannot be switched on for {}. {}", def.display_name, explain(def)));
    }
    let mut cfg = autoconf::load_config(dir)?;
    let previous = cfg.clone();

    if on {
        let skills_dir = def.skills_dir.as_ref().ok_or_else(|| format!("{} has no skills folder set.", def.display_name))?;
        if !hook_exe.is_file() {
            return Err(format!("ferrule-hook.exe is missing next to Ferrule ({}). Reinstall Ferrule.", hook_exe.display()));
        }
        cfg.harnesses.insert(id.to_string(), autoconf::HarnessAuto { enabled: true, skills_dir: skills_dir.to_string_lossy().into_owned() });
        autoconf::save_config(dir, &cfg)?;
        if let Err(e) = install(def, home, hook_exe) {
            // The config must not claim it is on when the hook could not be written.
            let _ = autoconf::save_config(dir, &previous);
            return Err(e);
        }
        Ok(())
    } else {
        uninstall(def, home)?;
        if let Some(h) = cfg.harnesses.get_mut(id) {
            h.enabled = false;
            autoconf::save_config(dir, &cfg)?;
        }
        Ok(())
    }
}

/// Keeps the hook's skills folder in step with the settings screen. Writes only when it changed.
pub fn sync(defs: &[HarnessDef], dir: &Path) -> Result<(), String> {
    let mut cfg = autoconf::load_config(dir)?;
    let mut changed = false;
    for (id, h) in cfg.harnesses.iter_mut() {
        let Some(dir_now) = defs.iter().find(|d| d.id == *id).and_then(|d| d.skills_dir.as_ref()) else { continue };
        let now = dir_now.to_string_lossy().into_owned();
        if h.skills_dir != now {
            h.skills_dir = now;
            changed = true;
        }
    }
    if changed {
        autoconf::save_config(dir, &cfg)?;
    }
    Ok(())
}

/// What a prompt would do in a harness right now, with the saved rules. Works before auto-trigger is on.
pub fn test_prompt(defs: &[HarnessDef], dir: &Path, id: &str, prompt: &str) -> Result<Vec<TestMatch>, String> {
    let def = defs.iter().find(|d| d.id == *id).ok_or_else(|| format!("unknown harness {id:?}"))?;
    let Some(skills_dir) = &def.skills_dir else { return Ok(Vec::new()) };
    let triggers = autoconf::load_triggers(dir)?;
    let skills = hookrun::scan(skills_dir, &triggers);
    Ok(matcher::rank(prompt, &skills)
        .into_iter()
        .map(|m| TestMatch {
            name: skills[m.index].name.clone(),
            action: if m.strength == Strength::Strong { "load" } else { "suggest" }.to_string(),
            reason: m.reason,
            score: m.score,
        })
        .collect())
}

fn clean(list: &[String], what: &str) -> Result<Vec<String>, String> {
    let mut out: Vec<String> = Vec::new();
    for item in list {
        let t = item.trim();
        if t.is_empty() || out.iter().any(|o| o.eq_ignore_ascii_case(t)) {
            continue;
        }
        if t.chars().count() > MAX_RULE_CHARS {
            return Err(format!("A {what} is longer than {MAX_RULE_CHARS} characters: {}…", t.chars().take(30).collect::<String>()));
        }
        out.push(t.to_string());
    }
    if out.len() > MAX_RULES {
        return Err(format!("Use {MAX_RULES} {what}s or fewer per skill."));
    }
    Ok(out)
}

/// Saves the rules for one skill. Empty rules and no mute remove the entry.
pub fn set_triggers(dir: &Path, name: &str, triggers: Triggers) -> Result<(), String> {
    let key = name.trim().to_lowercase();
    if key.is_empty() {
        return Err("A skill name is needed.".into());
    }
    let cleaned = Triggers {
        keywords: clean(&triggers.keywords, "keyword")?,
        regex: clean(&triggers.regex, "pattern")?,
        globs: clean(&triggers.globs, "file pattern")?,
        muted: triggers.muted,
    };
    for r in &cleaned.regex {
        matcher::check_regex(r).map_err(|e| format!("The pattern {r} is not valid: {e}"))?;
    }
    let mut file = autoconf::load_triggers(dir)?;
    if cleaned == Triggers::default() {
        file.skills.remove(&key);
    } else {
        file.skills.insert(key, cleaned);
    }
    autoconf::save_triggers(dir, &file)
}
