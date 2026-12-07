//! What the `ferrule-hook` binary does for one prompt: read the hook input, rank the skills that are
//! on in the harness, and answer with the text to add to the conversation. It fails open: on any
//! problem it adds nothing and the prompt goes through untouched. It never writes into a skill folder.

use crate::autoconf;
use crate::matcher::{self, Match, SkillEntry, Strength};
use crate::scanner::parse_frontmatter;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::io::Read;
use std::path::Path;

#[cfg(test)]
#[path = "hookrun_tests.rs"]
mod tests;

/// Characters of one skill that are loaded. The rest stays on disk and the model is told where.
const MAX_SKILL_CHARS: usize = 24_000;
/// A skill loaded in a session is not loaded again until this many prompts later.
const REINJECT_AFTER: u32 = 8;
const MAX_SKILLS_SCANNED: usize = 500;
const SESSION_KEEP_SECS: u64 = 3 * 86_400;
const MAX_SESSIONS: usize = 200;
/// Enough of a SKILL.md to read its header from.
const HEADER_BYTES: u64 = 64 * 1024;

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Session {
    last_seen: u64,
    prompts: u32,
    /// Lowercase skill name -> the prompt number it was loaded at.
    injected: BTreeMap<String, u32>,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct State {
    sessions: BTreeMap<String, Session>,
}

fn read_capped(path: &Path, max: u64) -> Option<String> {
    let mut bytes = Vec::new();
    fs::File::open(path).ok()?.take(max).read_to_end(&mut bytes).ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

/// Every skill folder under `dir` that has a readable SKILL.md. Links are followed, as the harness does.
pub fn scan(dir: &Path, triggers: &autoconf::TriggerFile) -> Vec<SkillEntry> {
    let Ok(entries) = fs::read_dir(dir) else { return Vec::new() };
    let mut out = Vec::new();
    for entry in entries.flatten().take(MAX_SKILLS_SCANNED) {
        let folder = entry.path();
        if !folder.is_dir() {
            continue;
        }
        let path = folder.join("SKILL.md");
        let Some(text) = read_capped(&path, HEADER_BYTES) else { continue };
        let fm = parse_frontmatter(&text);
        let folder_name = entry.file_name().to_string_lossy().into_owned();
        let name = fm.name.filter(|n| !n.trim().is_empty()).unwrap_or(folder_name);
        let rules = triggers.skills.get(&name.to_lowercase()).cloned().unwrap_or_default();
        out.push(SkillEntry { name, description: fm.description.unwrap_or_default(), path, triggers: rules });
    }
    out.sort_by_key(|s| s.name.to_lowercase());
    out
}

fn load_state(dir: &Path) -> State {
    read_capped(&autoconf::state_path(dir), 1 << 20).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn prune(state: &mut State, now: u64) {
    state.sessions.retain(|_, s| now.saturating_sub(s.last_seen) <= SESSION_KEEP_SECS);
    while state.sessions.len() > MAX_SESSIONS {
        let oldest = state.sessions.iter().min_by_key(|(_, s)| s.last_seen).map(|(k, _)| k.clone());
        match oldest {
            Some(k) => state.sessions.remove(&k),
            None => break,
        };
    }
}

fn skill_text(entry: &SkillEntry) -> Option<String> {
    let text = read_capped(&entry.path, (MAX_SKILL_CHARS as u64) * 4 + 4)?;
    if text.chars().count() <= MAX_SKILL_CHARS {
        return Some(text);
    }
    let cut: String = text.chars().take(MAX_SKILL_CHARS).collect();
    Some(format!("{cut}\n[Ferrule cut this skill after {MAX_SKILL_CHARS} characters. Read the rest at {}]", entry.path.display()))
}

fn render(skills: &[SkillEntry], loaded: &[&Match], suggested: &[&Match]) -> String {
    let mut out = String::new();
    if !loaded.is_empty() {
        out.push_str("[Ferrule] These skills match this prompt. Follow their instructions where they apply.\n");
        for m in loaded {
            let s = &skills[m.index];
            let Some(text) = skill_text(s) else { continue };
            out.push_str(&format!("\n<skill name=\"{}\" path=\"{}\" matched=\"{}\">\n{}\n</skill>\n", s.name, s.path.display(), m.reason, text.trim_end()));
        }
    }
    if !suggested.is_empty() {
        out.push_str("\n[Ferrule] These skills may also apply. Read a SKILL.md only if it is relevant.\n");
        for m in suggested {
            let s = &skills[m.index];
            out.push_str(&format!("- {}: {} ({})\n", s.name, s.description.trim(), s.path.display()));
        }
    }
    out
}

/// The hook's answer for one prompt, or `None` to add nothing. `now` is Unix seconds.
pub fn run(stdin: &str, dir: &Path, harness: &str, now: u64) -> Option<String> {
    let input: serde_json::Value = serde_json::from_str(stdin).ok()?;
    let prompt = input.get("prompt")?.as_str()?;
    if prompt.trim().is_empty() {
        return None;
    }
    let cfg = autoconf::load_config(dir).ok()?;
    let auto = cfg.harnesses.get(harness).filter(|h| h.enabled)?;
    let triggers = autoconf::load_triggers(dir).unwrap_or_default();
    let skills = scan(Path::new(&auto.skills_dir), &triggers);

    // Count this prompt even when nothing matches, so "eight prompts later" means eight prompts.
    let session_id = input.get("session_id").and_then(|s| s.as_str()).filter(|s| !s.is_empty());
    let mut state = session_id.map(|_| load_state(dir));
    let number = match (&mut state, session_id) {
        (Some(st), Some(id)) => {
            let s = st.sessions.entry(id.to_string()).or_default();
            s.prompts += 1;
            s.last_seen = now;
            s.prompts
        }
        _ => 0,
    };

    let matches = matcher::rank(prompt, &skills);
    let already = |name: &str| -> bool {
        let (Some(st), Some(id)) = (&state, session_id) else { return false };
        st.sessions.get(id).and_then(|s| s.injected.get(&name.to_lowercase())).is_some_and(|at| number.saturating_sub(*at) < REINJECT_AFTER)
    };
    let loaded: Vec<&Match> = matches.iter().filter(|m| m.strength == Strength::Strong && !already(&skills[m.index].name)).collect();
    let suggested: Vec<&Match> = matches.iter().filter(|m| m.strength == Strength::Weak).collect();

    if let (Some(st), Some(id)) = (&mut state, session_id) {
        if let Some(s) = st.sessions.get_mut(id) {
            for m in &loaded {
                s.injected.insert(skills[m.index].name.to_lowercase(), number);
            }
        }
        prune(st, now);
        let _ = autoconf::save_json(&autoconf::state_path(dir), st); // best effort
    }

    let text = render(&skills, &loaded, &suggested);
    if text.trim().is_empty() {
        return None;
    }
    Some(serde_json::json!({ "hookSpecificOutput": { "hookEventName": "UserPromptSubmit", "additionalContext": text } }).to_string())
}
