//! Description sharpening. Codex, Antigravity and Paseo have no prompt hook Ferrule can use; they match a
//! prompt against each skill's `description`. This adds the person's own trigger keywords to that
//! description, as one closing sentence. It edits a SKILL.md, so everything here is built to be seen
//! first and undone after:
//!
//! * `preview` reads and computes; it writes nothing.
//! * `apply` needs the hash of the file the preview was made from, saves a backup, changes only the
//!   `description` entry of the header, and re-syncs copies Ferrule made of the skill.
//! * `revert` puts the original description entry back, unless the person edited it since.

use crate::autoconf;
use crate::harness::{HarnessDef, LinkMode};
use crate::ledger::{same_path, Record};
use crate::library::Skill;
use crate::linker;
use crate::matcher::Triggers;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

#[cfg(test)]
#[path = "sharpen_tests.rs"]
mod tests;

/// Harnesses read at most this much description (Codex rejects longer ones).
pub const MAX_DESCRIPTION: usize = 1024;
/// The closing sentence Ferrule adds starts with this, so it can be found and replaced later.
pub const LEAD: &str = "Use when the user mentions: ";
/// Harnesses that match prompts against descriptions themselves. Paseo reads the shared folder.
pub const NATIVE: [&str; 3] = ["codex", "antigravity", "agents"];

const MAX_FILE_BYTES: u64 = 2 * 1024 * 1024;

// ---- the description text ----

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Composed {
    pub text: String,
    /// Keywords that went into the closing sentence, in order.
    pub used: Vec<String>,
    /// Keywords left out because the description would pass the length limit.
    pub dropped: Vec<String>,
}

fn fold(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Removes a closing sentence Ferrule added earlier. Only the final sentence, only if it starts with `LEAD`.
fn strip_clause(base: &str) -> String {
    if let Some(i) = base.rfind(LEAD) {
        let before = &base[..i];
        let rest = &base[i + LEAD.len()..];
        if (before.is_empty() || before.ends_with(' ')) && rest.ends_with('.') && !rest.contains(". ") {
            return before.trim_end().to_string();
        }
    }
    base.to_string()
}

/// True when `phrase` appears in `hay` as whole words, ignoring case.
fn says(hay: &str, phrase: &str) -> bool {
    let (hay, phrase) = (hay.to_lowercase(), phrase.to_lowercase());
    hay.match_indices(&phrase).any(|(i, m)| {
        let before = hay[..i].chars().next_back();
        let after = hay[i + m.len()..].chars().next();
        !before.is_some_and(char::is_alphanumeric) && !after.is_some_and(char::is_alphanumeric)
    })
}

fn with_stop(text: &str) -> String {
    let t = text.trim_end_matches([',', ';', ':']);
    if t.ends_with(['.', '!', '?']) { t.to_string() } else { format!("{t}.") }
}

/// `base` with one closing sentence naming the keywords. Keywords the description already says are skipped,
/// and the result never passes `MAX_DESCRIPTION`: keywords that do not fit are dropped from the end.
pub fn compose(base: &str, keywords: &[String]) -> Composed {
    let stripped = strip_clause(&fold(base));
    let mut seen: Vec<String> = Vec::new();
    let mut wanted: Vec<String> = Vec::new();
    for k in keywords {
        let k = fold(k);
        if k.is_empty() || seen.contains(&k.to_lowercase()) {
            continue;
        }
        seen.push(k.to_lowercase());
        if !says(&stripped, &k) {
            wanted.push(k);
        }
    }
    let nothing = |dropped| Composed { text: stripped.clone(), used: Vec::new(), dropped };
    if wanted.is_empty() || stripped.is_empty() {
        return nothing(Vec::new());
    }
    let head = with_stop(&stripped);
    let mut used = wanted;
    let mut dropped = Vec::new();
    loop {
        if used.is_empty() {
            dropped.reverse();
            return nothing(dropped);
        }
        let text = format!("{head} {LEAD}{}.", used.join(", "));
        if text.chars().count() <= MAX_DESCRIPTION {
            dropped.reverse();
            return Composed { text, used, dropped };
        }
        dropped.push(used.pop().expect("checked non-empty"));
    }
}

// ---- finding and rewriting the description entry ----

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Style {
    Plain,
    Single,
    Double,
    Block,
}

/// Where a SKILL.md keeps its description entry.
struct Located {
    /// Byte range of the entry: the `description:` line and any lines that continue it.
    /// With no entry it is empty and sits at the start of the closing `---` line, where a new one goes.
    start: usize,
    end: usize,
    value: String,
    style: Style,
    eol: &'static str,
    /// First non-heading text after the header, borrowed when there is no description.
    body_line: String,
    found: bool,
}

fn locate(text: &str) -> Result<Located, String> {
    let bom = if text.starts_with('\u{feff}') { 3 } else { 0 };
    let mut lines: Vec<(usize, &str)> = Vec::new();
    let mut at = bom;
    for l in text[bom..].split_inclusive('\n') {
        lines.push((at, l));
        at += l.len();
    }
    const NO_HEADER: &str = "has no header (---) at the top, and Ferrule will not add one";
    if !lines.first().is_some_and(|(_, l)| l.trim() == "---") {
        return Err(NO_HEADER.into());
    }
    let eol = if lines[0].1.ends_with("\r\n") { "\r\n" } else { "\n" };
    let Some(close) = (1..lines.len()).find(|&i| lines[i].1.trim() == "---") else {
        return Err("has a header that is never closed (no second ---)".into());
    };
    let body_line = lines[close + 1..]
        .iter()
        .map(|(_, l)| l.trim())
        .find(|l| !l.is_empty() && !l.starts_with('#'))
        .unwrap_or("")
        .to_string();

    let mut loc = Located { start: lines[close].0, end: lines[close].0, value: String::new(), style: Style::Plain, eol, body_line, found: false };
    let key_line = (1..close).find(|&i| {
        let l = lines[i].1;
        !l.starts_with(char::is_whitespace) && l.split_once(':').is_some_and(|(k, _)| k.trim() == "description")
    });
    let Some(k) = key_line else { return Ok(loc) };

    // The entry runs over the lines indented beneath it. A blank line belongs only if more indented text follows.
    let mut last = k;
    for (i, (_, l)) in lines.iter().enumerate().take(close).skip(k + 1) {
        if l.trim().is_empty() {
            continue;
        }
        if l.starts_with(char::is_whitespace) {
            last = i;
        } else {
            break;
        }
    }
    loc.found = true;
    loc.start = lines[k].0;
    loc.end = lines[last].0 + lines[last].1.len();
    let first = lines[k].1.split_once(':').map(|(_, v)| v).unwrap_or("").trim();
    let rest: Vec<&str> = lines[k + 1..=last].iter().map(|(_, l)| l.trim()).filter(|l| !l.is_empty()).collect();
    let joined = |parts: &[&str]| fold(&parts.join(" "));

    let block = first.starts_with(['>', '|']) && first[1..].chars().all(|c| "+-0123456789".contains(c));
    if block {
        loc.style = Style::Block;
        loc.value = joined(&rest);
        return Ok(loc);
    }
    let whole = joined(&[&[first], rest.as_slice()].concat());
    match first.chars().next() {
        Some('"') => {
            loc.style = Style::Double;
            let inner = whole.strip_prefix('"').and_then(|w| w.strip_suffix('"')).ok_or("has a quoted description Ferrule cannot read safely")?;
            let mut out = String::new();
            let mut chars = inner.chars();
            while let Some(c) = chars.next() {
                if c != '\\' {
                    out.push(c);
                    continue;
                }
                match chars.next() {
                    Some(e @ ('"' | '\\')) => out.push(e),
                    _ => return Err("uses an escape sequence in its description that Ferrule will not rewrite".into()),
                }
            }
            loc.value = out;
        }
        Some('\'') => {
            loc.style = Style::Single;
            let inner = whole.strip_prefix('\'').and_then(|w| w.strip_suffix('\'')).ok_or("has a quoted description Ferrule cannot read safely")?;
            loc.value = inner.replace("''", "'");
        }
        _ => {
            if whole.contains(" #") {
                return Err("has a comment on the description line, which Ferrule would lose".into());
            }
            loc.value = whole;
        }
    }
    Ok(loc)
}

/// Whether a plain (unquoted) YAML scalar can carry `v` unchanged.
fn plain_safe(v: &str) -> bool {
    !v.is_empty()
        && !v.starts_with(|c: char| c.is_whitespace() || "-?:,[]{}#&*!|>'\"%@`".contains(c))
        && !v.contains(": ")
        && !v.contains(" #")
        && !v.ends_with(':')
}

/// The description as it is written after `description: `, plus a note when the quoting had to change.
fn render(style: Style, value: &str) -> (String, Option<String>) {
    let double = |v: &str| format!("\"{}\"", v.replace('\\', "\\\\").replace('"', "\\\""));
    match style {
        Style::Double => (double(value), None),
        Style::Single => (format!("'{}'", value.replace('\'', "''")), None),
        Style::Block => (double(value), Some("The multi-line block becomes one line in quotes.".into())),
        Style::Plain if plain_safe(value) => (value.to_string(), None),
        Style::Plain => (double(value), Some("The description is put in quotes, because the new sentence contains a colon.".into())),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edit {
    /// The description now, one line. Empty when there is none.
    pub current: String,
    pub proposed: String,
    /// The whole file with the change made.
    pub new_text: String,
    pub note: Option<String>,
    pub used: Vec<String>,
    pub dropped: Vec<String>,
    /// The existing description entry exactly as written, so it can be put back. Empty when there was none.
    pub raw: String,
}

/// Works out the change to a SKILL.md's text. Pure.
pub fn edit_text(text: &str, keywords: &[String]) -> Result<Edit, String> {
    let loc = locate(text)?;
    let base = if loc.value.is_empty() { loc.body_line.clone() } else { loc.value.clone() };
    if base.is_empty() {
        return Err("has no description, and no text after the header to borrow one from".into());
    }
    let composed = compose(&base, keywords);
    let raw = text[loc.start..loc.end].to_string();
    let mut edit = Edit {
        current: loc.value.clone(),
        proposed: composed.text.clone(),
        new_text: text.to_string(),
        note: None,
        used: composed.used,
        dropped: composed.dropped,
        raw: if loc.found { raw } else { String::new() },
    };
    if !loc.value.is_empty() && composed.text == loc.value {
        return Ok(edit);
    }
    let (rendered, note) = render(loc.style, &composed.text);
    edit.note = note;
    let entry = format!("description: {rendered}{}", loc.eol);
    edit.new_text = format!("{}{entry}{}", &text[..loc.start], &text[loc.end..]);
    Ok(edit)
}

// ---- on disk ----

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    pub current: String,
    pub proposed: String,
    pub changed: bool,
    /// Why nothing would change, when nothing would.
    pub reason: Option<String>,
    pub note: Option<String>,
    pub keywords_used: Vec<String>,
    pub keywords_dropped: Vec<String>,
    /// Hash of the SKILL.md this preview was made from. `apply` refuses if the file is different now.
    pub base_hash: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Applied {
    /// A copy of the file as it was just before this change.
    pub backup: String,
    /// Copies Ferrule made of the skill, brought up to date.
    pub refreshed: Vec<String>,
    /// Copies left as they were because they had edits of their own or could not be refreshed.
    pub skipped_copies: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    /// The description entry before the first sharpening, exactly as written. Empty if there was none.
    original_raw: String,
    /// The description Ferrule wrote, one line.
    applied: String,
    backup: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Store {
    version: u32,
    skills: BTreeMap<String, Entry>,
}

fn store_file(store: &Path) -> PathBuf {
    store.join("sharpen.json")
}

fn load_store(store: &Path) -> Result<Store, String> {
    autoconf::load(&store_file(store))
}

fn key_of(dir: &Path) -> String {
    dir.to_string_lossy().replace('\\', "/").trim_end_matches('/').to_lowercase()
}

fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn read_skill(dir: &Path) -> Result<(Vec<u8>, String), String> {
    let file = dir.join("SKILL.md");
    let len = fs::metadata(&file).map_err(|e| format!("cannot read {}: {e}", file.display()))?.len();
    if len > MAX_FILE_BYTES {
        return Err(format!("{} is larger than 2 MB, so Ferrule will not rewrite it", file.display()));
    }
    let bytes = fs::read(&file).map_err(|e| format!("cannot read {}: {e}", file.display()))?;
    let text = String::from_utf8(bytes.clone()).map_err(|_| format!("{} is not valid UTF-8, so Ferrule will not rewrite it", file.display()))?;
    Ok((bytes, text))
}

fn named(dir: &Path, problem: String) -> String {
    format!("{} {problem}", dir.join("SKILL.md").display())
}

/// What sharpening would do. Reads files, writes nothing, creates no folder.
pub fn preview(skill_dir: &Path, keywords: &[String], _store: &Path) -> Result<Preview, String> {
    let (bytes, text) = read_skill(skill_dir)?;
    let edit = edit_text(&text, keywords).map_err(|e| named(skill_dir, e))?;
    let changed = edit.new_text != text;
    let reason = (!changed).then(|| {
        if keywords.iter().all(|k| k.trim().is_empty()) {
            "This skill has no keywords yet. Add some in Edit rules and they can go into the description.".to_string()
        } else if edit.used.is_empty() && !edit.dropped.is_empty() {
            format!("The description is too long to add keywords (the limit is {MAX_DESCRIPTION} characters).")
        } else if edit.used.is_empty() {
            "The description already says every keyword.".to_string()
        } else {
            "Already sharpened with these keywords.".to_string()
        }
    });
    Ok(Preview {
        current: edit.current,
        proposed: edit.proposed,
        changed,
        reason,
        note: edit.note,
        keywords_used: edit.used,
        keywords_dropped: edit.dropped,
        base_hash: hash(&bytes),
    })
}

fn write_atomic(file: &Path, bytes: &[u8]) -> Result<(), String> {
    let tmp = file.with_file_name("SKILL.md.ferrule-tmp");
    let written = fs::write(&tmp, bytes).and_then(|_| fs::rename(&tmp, file));
    if let Err(e) = written {
        let _ = fs::remove_file(&tmp);
        return Err(format!("cannot write {}: {e}", file.display()));
    }
    Ok(())
}

/// Saves the file as it is now under Ferrule's folder. Every change gets its own numbered file.
fn backup(store: &Path, skill_dir: &Path, bytes: &[u8]) -> Result<String, String> {
    let folder = skill_dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "skill".into());
    let dir = store.join("backups").join("sharpen").join(format!("{folder}-{}", &hash(key_of(skill_dir).as_bytes())[..8]));
    fs::create_dir_all(&dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    let path = (1..10_000)
        .map(|n| dir.join(format!("{n:03}-SKILL.md")))
        .find(|p| !p.exists())
        .ok_or("too many backups of this skill")?;
    fs::write(&path, bytes).map_err(|e| format!("cannot save a backup at {}: {e}", path.display()))?;
    Ok(path.to_string_lossy().into_owned())
}

/// Copies Ferrule made of this skill, split into those that matched the source before the edit and the rest.
fn copies_of<'a>(skill_dir: &Path, records: &'a [Record]) -> (Vec<&'a Record>, Vec<&'a Record>) {
    records
        .iter()
        .filter(|r| r.mode == LinkMode::Copy && same_path(&r.skill_id, &skill_dir.to_string_lossy()))
        .partition(|r| linker::verify(skill_dir, Path::new(&r.dest), LinkMode::Copy).is_ok())
}

fn resync(skill_dir: &Path, in_sync: Vec<&Record>, out_of_sync: Vec<&Record>, backup: String) -> Applied {
    let mut done = Applied { backup, refreshed: Vec::new(), skipped_copies: out_of_sync.iter().map(|r| r.dest.clone()).collect() };
    for r in in_sync {
        match linker::refresh_copy(skill_dir, Path::new(&r.dest)) {
            Ok(()) => done.refreshed.push(r.dest.clone()),
            Err(_) => done.skipped_copies.push(r.dest.clone()),
        }
    }
    done
}

/// Writes the sharpened description. `base_hash` is the hash from the preview the person saw.
pub fn apply(skill_dir: &Path, keywords: &[String], base_hash: &str, store: &Path, records: &[Record]) -> Result<Applied, String> {
    let (bytes, text) = read_skill(skill_dir)?;
    if hash(&bytes) != base_hash {
        return Err(format!("{} changed since the preview. Preview it again.", skill_dir.join("SKILL.md").display()));
    }
    let edit = edit_text(&text, keywords).map_err(|e| named(skill_dir, e))?;
    if edit.new_text == text {
        return Err("Nothing would change.".into());
    }
    // Everything that can fail before the file is touched comes first.
    let mut st = load_store(store)?;
    let (in_sync, out_of_sync) = copies_of(skill_dir, records);
    let saved = backup(store, skill_dir, &bytes)?;

    let key = key_of(skill_dir);
    let original_raw = match st.skills.get(&key) {
        Some(e) if e.applied == edit.current => e.original_raw.clone(),
        _ => edit.raw.clone(),
    };
    st.version = 1;
    st.skills.insert(key, Entry { original_raw, applied: edit.proposed.clone(), backup: saved.clone() });

    let file = skill_dir.join("SKILL.md");
    write_atomic(&file, edit.new_text.as_bytes())?;
    if let Err(e) = autoconf::save_json(&store_file(store), &st) {
        let _ = write_atomic(&file, &bytes);
        return Err(e);
    }
    Ok(resync(skill_dir, in_sync, out_of_sync, saved))
}

/// Puts the description entry back as it was before Ferrule sharpened it.
pub fn revert(skill_dir: &Path, store: &Path, records: &[Record]) -> Result<Applied, String> {
    let mut st = load_store(store)?;
    let key = key_of(skill_dir);
    let entry = st.skills.get(&key).cloned().ok_or("Ferrule has not sharpened this skill, so there is nothing to undo.")?;
    let (bytes, text) = read_skill(skill_dir)?;
    let loc = locate(&text).map_err(|e| named(skill_dir, e))?;
    if !loc.found || loc.value != entry.applied {
        return Err(format!(
            "The description was edited after Ferrule sharpened it, so Ferrule will not put the old one back over your edit. The file from before is saved at {}.",
            entry.backup
        ));
    }
    let (in_sync, out_of_sync) = copies_of(skill_dir, records);
    let saved = backup(store, skill_dir, &bytes)?;
    let restored = format!("{}{}{}", &text[..loc.start], entry.original_raw, &text[loc.end..]);

    let file = skill_dir.join("SKILL.md");
    write_atomic(&file, restored.as_bytes())?;
    st.skills.remove(&key);
    if let Err(e) = autoconf::save_json(&store_file(store), &st) {
        let _ = write_atomic(&file, &bytes);
        return Err(e);
    }
    Ok(resync(skill_dir, in_sync, out_of_sync, saved))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    /// Ferrule has not changed this description.
    Plain,
    /// The description is the one Ferrule wrote.
    Sharpened,
    /// Ferrule sharpened it once, and the description was edited since.
    Edited,
}

pub fn state(store: &Path, skill_dir: &Path) -> State {
    let Some(entry) = load_store(store).ok().and_then(|s| s.skills.get(&key_of(skill_dir)).cloned()) else { return State::Plain };
    match read_skill(skill_dir).ok().and_then(|(_, t)| locate(&t).ok()) {
        Some(loc) if loc.found && loc.value == entry.applied => State::Sharpened,
        _ => State::Edited,
    }
}

pub fn is_sharpened(store: &Path, skill_dir: &Path) -> bool {
    state(store, skill_dir) == State::Sharpened
}

// ---- the list on screen ----

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    /// Real folder of the skill. Previewing, applying and undoing are by this id.
    pub id: String,
    pub name: String,
    pub description: String,
    /// The harnesses that match it by description (Codex, Antigravity, the shared folder).
    pub matched_by: Vec<String>,
    /// Every harness that has it. Editing the description changes it for all of them.
    pub used_by: Vec<String>,
    pub keywords: usize,
    /// Muted skills are never triggered on purpose, so their descriptions are left alone.
    pub muted: bool,
    pub state: State,
}

/// The keywords to put in a skill's description: the person's own, none for a muted skill.
pub fn keywords_for(triggers: &BTreeMap<String, Triggers>, name: &str) -> Vec<String> {
    match triggers.get(&name.trim().to_lowercase()) {
        Some(t) if !t.muted => t.keywords.clone(),
        _ => Vec::new(),
    }
}

/// The listed skill with this id. Anything else is refused, so a request cannot point Ferrule at an arbitrary file.
pub fn find<'a>(items: &'a [Item], id: &str) -> Result<&'a Item, String> {
    items.iter().find(|i| same_path(&i.id, id)).ok_or_else(|| format!("{id} is not a skill Ferrule can sharpen."))
}

/// The skills a sharpened description would help: those a description-matching harness has.
pub fn list(skills: &[Skill], defs: &[HarnessDef], triggers: &BTreeMap<String, Triggers>, store: &Path) -> Vec<Item> {
    let label = |id: &str| defs.iter().find(|d| d.id == id).map(|d| d.display_name.to_string()).unwrap_or_else(|| id.to_string());
    let mut items = Vec::new();
    for s in skills {
        let live: Vec<&str> = s.deployments.iter().filter(|d| !d.legacy).map(|d| d.harness_id.as_str()).collect();
        let mut matched_by: Vec<String> = live.iter().filter(|h| NATIVE.contains(h)).map(|h| label(h)).collect();
        if matched_by.is_empty() {
            continue;
        }
        matched_by.dedup();
        let mut used_by: Vec<String> = live.iter().map(|h| label(h)).collect();
        used_by.dedup();
        let rules = triggers.get(&s.name.trim().to_lowercase());
        let keywords = rules.map(|t| t.keywords.len()).unwrap_or(0);
        items.push(Item {
            muted: rules.is_some_and(|t| t.muted),
            id: s.id.clone(),
            name: s.name.clone(),
            description: s.description.clone(),
            matched_by,
            used_by,
            keywords,
            state: state(store, Path::new(&s.id)),
        });
    }
    items
}
