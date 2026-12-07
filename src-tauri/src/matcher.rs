//! Decides which skills a prompt calls for. Pure functions: no files, no network, no clock.
//! Used by the `ferrule-hook` binary (so it stays free of the app's GUI dependencies) and by the app,
//! which shows and edits the same rules.
//!
//! Matching is meant to be quiet. A skill fires strongly only on something the user wrote down
//! (a keyword, a regex, a file glob), on its own name, or on a prompt that overlaps most of its
//! description. A loose overlap is only a suggestion, and one shared word is nothing.

use regex::RegexBuilder;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

#[cfg(test)]
#[path = "matcher_tests.rs"]
mod tests;

/// Skills loaded into the conversation at once. More would crowd out the prompt.
pub const MAX_STRONG: usize = 2;
/// Suggestions listed beside them.
pub const MAX_WEAK: usize = 3;

/// Only this much of a prompt is read, so a pasted log cannot make matching slow.
const MAX_PROMPT_CHARS: usize = 20_000;

const STRONG_TERMS: usize = 3;
const STRONG_SCORE: f32 = 2.5;
const WEAK_TERMS: usize = 2;
const WEAK_SCORE: f32 = 1.6;

/// The rules a person wrote for one skill. Kept in Ferrule's own file, never inside the skill folder.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Triggers {
    /// Words or phrases, matched on whole words.
    pub keywords: Vec<String>,
    pub regex: Vec<String>,
    /// File patterns such as `**/*.py`, matched against paths written in the prompt.
    pub globs: Vec<String>,
    /// Never trigger this skill automatically.
    pub muted: bool,
}

impl Triggers {
    fn has_rules(&self) -> bool {
        !(self.keywords.is_empty() && self.regex.is_empty() && self.globs.is_empty())
    }
}

#[derive(Debug, Clone)]
pub struct SkillEntry {
    pub name: String,
    pub description: String,
    /// The skill's SKILL.md.
    pub path: PathBuf,
    pub triggers: Triggers,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Strength {
    /// Worth mentioning to the model.
    Weak = 0,
    /// Worth loading.
    Strong = 1,
}

#[derive(Debug, Clone)]
pub struct Match {
    /// Index into the skills given to `rank`.
    pub index: usize,
    pub strength: Strength,
    pub score: f32,
    /// A short plain reason, for the hook output and the test button.
    pub reason: String,
}

// ---- words ----

/// Lowercase alphanumeric runs.
pub fn words(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for c in text.chars() {
        if c.is_alphanumeric() {
            cur.extend(c.to_lowercase());
        } else if !cur.is_empty() {
            out.push(std::mem::take(&mut cur));
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// A light stemmer, applied to both sides, so "extracts", "extracting" and "extracted" meet.
pub fn stem(word: &str) -> String {
    let w = word;
    let n = w.chars().count();
    if n > 4 && w.ends_with("ies") {
        return format!("{}y", &w[..w.len() - 3]);
    }
    if n > 5 && w.ends_with("ing") {
        return w[..w.len() - 3].to_string();
    }
    if n > 4 && w.ends_with("ed") {
        return w[..w.len() - 2].to_string();
    }
    if n > 3 && w.ends_with('s') && !w.ends_with("ss") {
        return w[..w.len() - 1].to_string();
    }
    w.to_string()
}

fn stems(text: &str) -> Vec<String> {
    words(text).iter().map(|w| stem(w)).collect()
}

const STOP: &[&str] = &[
    "the", "and", "for", "are", "but", "not", "you", "your", "can", "all", "any", "has", "have", "had", "was", "were", "will", "with",
    "this", "that", "these", "those", "from", "into", "onto", "about", "over", "than", "then", "them", "they", "their", "there", "here",
    "what", "when", "where", "which", "while", "who", "whom", "how", "why", "use", "used", "uses", "using", "user", "users", "skill",
    "skills", "also", "such", "like", "each", "other", "more", "most", "some", "only", "just", "very", "much", "many", "need", "needs",
    "before", "after", "should", "would", "could", "may", "might", "must", "its", "our", "out", "one", "two", "get", "gets", "make",
    "makes", "please", "help", "want", "wants", "does", "did", "done", "being", "been", "both", "via", "per", "etc", "includes", "include",
    "including", "whether", "either", "every", "within", "without", "across", "between", "ensure", "ensures", "provides", "provide",
    "tool", "tools", "task", "tasks", "work", "works", "working", "something", "anything", "everything", "thing", "things",
];

/// The words of a description that can tell skills apart, stemmed and unique.
fn salient_terms(text: &str) -> Vec<String> {
    let stop: HashSet<&str> = STOP.iter().copied().collect();
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for w in words(text) {
        if w.chars().count() < 3 || stop.contains(w.as_str()) || w.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        let s = stem(&w);
        if seen.insert(s.clone()) {
            out.push(s);
        }
    }
    out
}

// ---- globs and regexes ----

pub fn check_regex(pattern: &str) -> Result<(), String> {
    RegexBuilder::new(pattern).size_limit(1 << 20).build().map(|_| ()).map_err(|e| e.to_string())
}

fn glob_regex(pattern: &str) -> Option<regex::Regex> {
    let p = pattern.trim().replace('\\', "/");
    if p.is_empty() {
        return None;
    }
    let chars: Vec<char> = p.chars().collect();
    let mut re = String::from("^");
    let mut i = 0;
    while i < chars.len() {
        match chars[i] {
            '*' if chars.get(i + 1) == Some(&'*') => {
                if chars.get(i + 2) == Some(&'/') {
                    re.push_str("(?:.*/)?");
                    i += 3;
                } else {
                    re.push_str(".*");
                    i += 2;
                }
                continue;
            }
            '*' => re.push_str("[^/]*"),
            '?' => re.push_str("[^/]"),
            c => re.push_str(&regex::escape(&c.to_string())),
        }
        i += 1;
    }
    re.push('$');
    RegexBuilder::new(&re).case_insensitive(true).size_limit(1 << 20).build().ok()
}

/// `*` and `?` stay inside one folder, `**` crosses folders. Case does not matter, as on Windows.
pub fn glob_match(pattern: &str, text: &str) -> bool {
    glob_regex(pattern).is_some_and(|re| re.is_match(&text.replace('\\', "/")))
}

/// Things in the prompt that look like file paths.
fn path_like(prompt: &str) -> Vec<String> {
    prompt
        .split_whitespace()
        .map(|t| t.trim_matches(|c: char| matches!(c, '"' | '\'' | '`' | '(' | ')' | '[' | ']' | '{' | '}' | '<' | '>' | ',' | ';' | '?' | '!')))
        .map(|t| t.trim_end_matches(['.', ':']))
        .filter(|t| !t.is_empty())
        .map(|t| t.replace('\\', "/"))
        .collect()
}

// ---- ranking ----

struct Hit {
    strength: Strength,
    score: f32,
    reason: String,
}

fn contains_phrase(haystack: &[String], needle: &[String]) -> bool {
    !needle.is_empty() && haystack.windows(needle.len()).any(|w| w == needle)
}

fn explicit_hit(prompt: &str, prompt_stems: &[String], paths: &[String], t: &Triggers) -> Option<String> {
    for k in &t.keywords {
        if contains_phrase(prompt_stems, &stems(k)) {
            return Some(format!("keyword \"{}\"", k.trim()));
        }
    }
    for r in &t.regex {
        if RegexBuilder::new(r).size_limit(1 << 20).build().is_ok_and(|re| re.is_match(prompt)) {
            return Some(format!("pattern {r}"));
        }
    }
    for g in &t.globs {
        let Some(re) = glob_regex(g) else { continue };
        let by_name = !g.contains('/') && !g.contains('\\');
        let hit = paths.iter().any(|p| re.is_match(p) || (by_name && p.rsplit('/').next().is_some_and(|b| re.is_match(b))));
        if hit {
            return Some(format!("file pattern {}", g.trim()));
        }
    }
    None
}

fn name_hit(prompt_stems: &[String], name: &str) -> Option<Hit> {
    let n = stems(name);
    if !contains_phrase(prompt_stems, &n) {
        return None;
    }
    let strong = n.len() >= 2 || name.chars().count() >= 7;
    Some(Hit {
        strength: if strong { Strength::Strong } else { Strength::Weak },
        score: if strong { 8.0 } else { 1.0 },
        reason: format!("you named it ({name})"),
    })
}

/// Which skills the prompt calls for, strongest first. `skills` is everything on in the harness.
pub fn rank(prompt: &str, skills: &[SkillEntry]) -> Vec<Match> {
    let prompt: String = prompt.chars().take(MAX_PROMPT_CHARS).collect();
    if prompt.trim().is_empty() || skills.is_empty() {
        return Vec::new();
    }
    let prompt_stems = stems(&prompt);
    let prompt_set: HashSet<&str> = prompt_stems.iter().map(String::as_str).collect();
    let paths = path_like(&prompt);

    // How rare each description word is across the library.
    let terms: Vec<Vec<String>> = skills.iter().map(|s| salient_terms(&s.description)).collect();
    let mut df: HashMap<&str, usize> = HashMap::new();
    for ts in &terms {
        for t in ts {
            *df.entry(t.as_str()).or_default() += 1;
        }
    }
    let n = skills.len() as f32;
    let weight = |term: &str| -> f32 {
        let d = df.get(term).copied().unwrap_or(1) as f32;
        (1.0 + n / d).ln() / (1.0 + n).ln()
    };

    let mut found: Vec<Match> = Vec::new();
    for (index, skill) in skills.iter().enumerate() {
        if skill.triggers.muted {
            continue;
        }
        let mut best: Option<Hit> = None;
        let mut take = |h: Hit| {
            if best.as_ref().is_none_or(|b| (h.strength as u8, h.score) > (b.strength as u8, b.score)) {
                best = Some(h);
            }
        };

        if let Some(reason) = explicit_hit(&prompt, &prompt_stems, &paths, &skill.triggers) {
            take(Hit { strength: Strength::Strong, score: 10.0, reason });
        }
        if let Some(h) = name_hit(&prompt_stems, &skill.name) {
            take(h);
        }
        if !skill.triggers.has_rules() {
            let matched: Vec<&String> = terms[index].iter().filter(|t| prompt_set.contains(t.as_str())).collect();
            let score: f32 = matched.iter().map(|t| weight(t)).sum();
            let strength = if matched.len() >= STRONG_TERMS && score >= STRONG_SCORE {
                Some(Strength::Strong)
            } else if matched.len() >= WEAK_TERMS && score >= WEAK_SCORE {
                Some(Strength::Weak)
            } else {
                None
            };
            if let Some(strength) = strength {
                let shown: Vec<&str> = matched.iter().take(4).map(|s| s.as_str()).collect();
                take(Hit { strength, score, reason: format!("fits its description ({})", shown.join(", ")) });
            }
        }
        if let Some(h) = best {
            found.push(Match { index, strength: h.strength, score: h.score, reason: h.reason });
        }
    }

    found.sort_by(|a, b| (b.strength as u8).cmp(&(a.strength as u8)).then(b.score.total_cmp(&a.score)).then(a.index.cmp(&b.index)));
    let mut strong = 0;
    for m in &mut found {
        if m.strength == Strength::Strong {
            if strong < MAX_STRONG {
                strong += 1;
            } else {
                m.strength = Strength::Weak; // room for two; the rest are suggestions
            }
        }
    }
    found.truncate(MAX_STRONG + MAX_WEAK);
    found
}
