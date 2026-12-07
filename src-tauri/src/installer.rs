//! Installing a skill from a GitHub link. A shallow `git clone` goes to a temp folder, the skill
//! folder is copied into the shared folder, then linked into the chosen harnesses. Nothing from
//! the skill is ever run, and a failed install leaves nothing half-done.

use crate::harness::{HarnessDef, LinkMode};
use crate::scanner::{kind_of, parse_frontmatter, strip_verbatim, LinkKind};
use crate::{ledger, linker, manage, sources};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[cfg(test)]
#[path = "installer_tests.rs"]
mod tests;

// ---- parsing a link ----

/// What a pasted link points at. Nothing here has touched the network yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    pub owner: String,
    pub repo: String,
    pub git_ref: Option<String>,
    /// Folder inside the repo, forward slashes. `None` means "find the skill".
    pub subpath: Option<String>,
    /// `owner/repo@skill`: the skill to look for by name.
    pub skill: Option<String>,
}

const LINK_HELP: &str = "Paste a GitHub link, like https://github.com/owner/repo, a link to a folder in it, or owner/repo@skill.";

fn percent_decode(segment: &str) -> Result<String, String> {
    let bytes = segment.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = segment.get(i + 1..i + 3).ok_or("The link has a broken % escape.")?;
            out.push(u8::from_str_radix(hex, 16).map_err(|_| "The link has a broken % escape.")?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).map_err(|_| "The link is not valid text.".to_string())
}

fn valid_owner(s: &str) -> bool {
    !s.is_empty() && s.len() <= 39 && !s.starts_with('-') && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

fn valid_repo(s: &str) -> bool {
    !s.is_empty()
        && s != "."
        && s != ".."
        && !s.starts_with(['-', '.'])
        && !s.ends_with('.')
        && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

fn valid_ref(s: &str) -> bool {
    !s.is_empty() && !s.starts_with('-') && !s.contains("..") && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

fn valid_segment(s: &str) -> bool {
    !s.is_empty()
        && s != "."
        && s != ".."
        && !s.ends_with(['.', ' '])
        && !s.chars().any(|c| c.is_control() || matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|'))
}

/// A folder path inside a repo: forward slashes, no empty parts, nothing that climbs out.
fn valid_subpath(s: &str) -> bool {
    !s.is_empty() && s.split('/').all(valid_segment)
}

pub fn parse(input: &str) -> Result<Source, String> {
    let trimmed = input.trim().trim_matches(['<', '>', '"', '\'']).trim();
    if trimmed.is_empty() {
        return Err(LINK_HELP.into());
    }
    let no_extras = trimmed.split(['?', '#']).next().unwrap_or("");

    let (rest, had_scheme) = if let Some(r) = no_extras.strip_prefix("https://") {
        (r, true)
    } else if no_extras.starts_with("http://") {
        return Err("Use an https:// link.".into());
    } else if no_extras.contains("://") {
        return Err("Only GitHub links are supported.".into());
    } else {
        (no_extras, false)
    };

    let (path, url_form) = match rest.strip_prefix("www.github.com/").or_else(|| rest.strip_prefix("github.com/")) {
        Some(p) => (p, true),
        None if had_scheme => return Err("Only GitHub links are supported.".into()),
        None => (rest, false),
    };

    let segments: Vec<String> = path.split('/').filter(|s| !s.is_empty()).map(percent_decode).collect::<Result<_, _>>()?;
    if segments.len() < 2 || (!url_form && segments.len() != 2) {
        return Err(LINK_HELP.into());
    }

    let owner = segments[0].clone();
    if !valid_owner(&owner) {
        return Err(format!("{owner:?} is not a valid GitHub owner name."));
    }
    let (repo_part, skill) = match segments[1].split_once('@') {
        Some((r, s)) if segments.len() == 2 => (r.to_string(), Some(s.to_string())),
        _ => (segments[1].clone(), None),
    };
    let repo = repo_part.strip_suffix(".git").unwrap_or(&repo_part).to_string();
    if !valid_repo(&repo) {
        return Err(format!("{repo:?} is not a valid repository name."));
    }
    if let Some(s) = &skill {
        if !valid_segment(s) {
            return Err(format!("{s:?} is not a valid skill name."));
        }
    }

    let mut out = Source { owner, repo, git_ref: None, subpath: None, skill };
    if segments.len() > 2 {
        let kind = segments[2].as_str();
        if kind != "tree" && kind != "blob" {
            return Err("That GitHub link is not a repository or a folder in one.".into());
        }
        let git_ref = segments.get(3).ok_or("The link names no branch.")?;
        if !valid_ref(git_ref) {
            return Err(format!(
                "{git_ref:?} is not a branch name Ferrule can use. Paste the repo link and choose the skill from the list."
            ));
        }
        out.git_ref = Some(git_ref.clone());
        let mut path: Vec<&str> = segments[4..].iter().map(String::as_str).collect();
        if kind == "blob" {
            match path.pop() {
                Some(file) if file.eq_ignore_ascii_case("SKILL.md") => {}
                _ => return Err("Link to the skill's folder, or to its SKILL.md.".into()),
            }
        }
        if !path.is_empty() {
            if !path.iter().all(|s| valid_segment(s)) {
                return Err("The folder in that link has characters Ferrule will not use.".into());
            }
            out.subpath = Some(path.join("/"));
        }
    }
    Ok(out)
}

/// The link as it will be recorded.
fn describe(src: &Source, subpath: &str) -> String {
    let base = format!("https://github.com/{}/{}", src.owner, src.repo);
    if src.git_ref.is_none() && subpath.is_empty() {
        base
    } else {
        let git_ref = src.git_ref.as_deref().unwrap_or("HEAD");
        if subpath.is_empty() { format!("{base}/tree/{git_ref}") } else { format!("{base}/tree/{git_ref}/{subpath}") }
    }
}

// ---- folder names ----

const RESERVED: &[&str] = &[
    "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8", "com9", "lpt1", "lpt2", "lpt3", "lpt4",
    "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
];

/// A folder name that is safe on Windows, or `None` when nothing usable is left.
pub fn sanitize_folder(name: &str) -> Option<String> {
    let mapped: String = name.trim().chars().map(|c| if c.is_alphanumeric() || matches!(c, '.' | '_' | '-') { c } else { '-' }).collect();
    let mut collapsed = String::new();
    for c in mapped.chars() {
        if !(c == '-' && collapsed.ends_with('-')) {
            collapsed.push(c);
        }
    }
    let mut out: String = collapsed.trim_matches(['-', '.']).chars().take(64).collect();
    out = out.trim_matches(['-', '.']).to_string();
    let stem = out.split('.').next().unwrap_or("").to_ascii_lowercase();
    if out.is_empty() || RESERVED.contains(&stem.as_str()) { None } else { Some(out) }
}

// ---- finding skills in a checkout ----

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FoundSkill {
    /// Folder inside the repo, forward slashes. Empty for a skill at the repo root.
    pub subpath: String,
    /// Folder name it will have in the shared folder.
    pub folder: String,
    pub name: String,
    pub description: String,
}

const MAX_SEARCH_DEPTH: usize = 5;
const MAX_FOUND: usize = 200;

fn describe_skill(dir: &Path, subpath: &str, repo: &str) -> Option<FoundSkill> {
    let text = fs::read_to_string(dir.join("SKILL.md")).ok()?;
    let fm = parse_frontmatter(&text);
    let raw_folder = subpath.rsplit('/').next().filter(|s| !s.is_empty()).unwrap_or(repo);
    let folder = sanitize_folder(raw_folder).unwrap_or_else(|| "skill".to_string());
    Some(FoundSkill {
        subpath: subpath.to_string(),
        name: fm.name.filter(|n| !n.trim().is_empty()).unwrap_or_else(|| raw_folder.to_string()),
        description: fm.description.unwrap_or_default(),
        folder,
    })
}

fn walk(root: &Path, dir: &Path, rel: &str, depth: usize, repo: &str, out: &mut Vec<FoundSkill>) {
    if out.len() >= MAX_FOUND {
        return;
    }
    if dir.join("SKILL.md").is_file() {
        out.extend(describe_skill(dir, rel, repo));
        return; // files inside a skill belong to it
    }
    if depth >= MAX_SEARCH_DEPTH {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name == ".git" || name == "node_modules" {
            continue;
        }
        let path = entry.path();
        if !matches!(kind_of(&path), Ok(LinkKind::Folder)) || !path.is_dir() {
            continue;
        }
        let child = if rel.is_empty() { name } else { format!("{rel}/{name}") };
        walk(root, &path, &child, depth + 1, repo, out);
    }
}

/// Every skill folder in a checkout, sorted by path.
pub fn find_skills(root: &Path, repo: &str) -> Vec<FoundSkill> {
    let mut out = Vec::new();
    walk(root, root, "", 0, repo, &mut out);
    out.sort_by_key(|s| s.subpath.to_lowercase());
    out
}

/// The skills a request could mean: the one it names, or every skill in the repo.
fn candidates(root: &Path, src: &Source, explicit_subpath: Option<&str>) -> Result<Vec<FoundSkill>, String> {
    let named = explicit_subpath.filter(|s| !s.is_empty()).or(src.subpath.as_deref());
    if let Some(sub) = named {
        if !valid_subpath(sub) {
            return Err(format!("{sub:?} is not a folder Ferrule can install from."));
        }
        let dir = root.join(sub);
        let inside = fs::canonicalize(&dir)
            .ok()
            .zip(fs::canonicalize(root).ok())
            .is_some_and(|(d, r)| d.starts_with(r));
        if !inside || !dir.join("SKILL.md").is_file() {
            return Err(format!("There is no SKILL.md in {sub:?} in {}/{}.", src.owner, src.repo));
        }
        return describe_skill(&dir, sub, &src.repo).map(|s| vec![s]).ok_or_else(|| format!("Cannot read SKILL.md in {sub:?}."));
    }

    let all = find_skills(root, &src.repo);
    if let Some(want) = &src.skill {
        let matches: Vec<FoundSkill> = all
            .into_iter()
            .filter(|s| {
                let last = s.subpath.rsplit('/').next().unwrap_or("");
                [s.folder.as_str(), s.name.as_str(), last].iter().any(|c| c.eq_ignore_ascii_case(want))
            })
            .collect();
        if matches.is_empty() {
            return Err(format!("There is no skill called {want:?} in {}/{}.", src.owner, src.repo));
        }
        return Ok(matches);
    }
    if all.is_empty() {
        return Err(format!("No SKILL.md found in {}/{}. Link a repo or folder that holds a skill.", src.owner, src.repo));
    }
    Ok(all)
}

// ---- downloading ----

#[derive(Debug, Clone)]
pub struct GitHost {
    pub base: String,
    /// The one transport git may use, so a link can never make it read local files.
    pub protocol: String,
}

impl GitHost {
    pub fn github() -> Self {
        GitHost { base: "https://github.com".into(), protocol: "https".into() }
    }

    fn url(&self, src: &Source) -> String {
        format!("{}/{}/{}.git", self.base.trim_end_matches('/'), src.owner, src.repo)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub max_files: usize,
    pub max_bytes: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Limits { max_files: 2_000, max_bytes: 50 * 1024 * 1024 }
    }
}

#[derive(Debug, Clone)]
pub struct Fetch {
    pub host: GitHost,
    /// Where checkouts are made. Each one is removed when the call ends.
    pub work_dir: PathBuf,
    pub limits: Limits,
}

impl Fetch {
    pub fn github() -> Self {
        Fetch { host: GitHost::github(), work_dir: std::env::temp_dir(), limits: Limits::default() }
    }
}

const CLONE_TIMEOUT: Duration = Duration::from_secs(120);
static COUNTER: AtomicU32 = AtomicU32::new(0);

/// A checkout in a private temp folder, deleted on drop.
struct Checkout {
    dir: PathBuf,
}

impl Checkout {
    fn root(&self) -> PathBuf {
        self.dir.join("repo")
    }
}

impl Drop for Checkout {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn clone_failure(src: &Source, log: &str) -> String {
    let lower = log.to_lowercase();
    let what = format!("{}/{}", src.owner, src.repo);
    if lower.contains("remote branch") && lower.contains("not found") {
        let git_ref = src.git_ref.as_deref().unwrap_or("the default branch");
        return format!("The branch or tag {git_ref:?} was not found in {what}.");
    }
    let hint = if lower.contains("could not resolve host") || lower.contains("unable to access") && lower.contains("resolve") {
        "There is no internet connection."
    } else if lower.contains("not found") || lower.contains("does not exist") || lower.contains("does not appear to be a git repository") {
        "It may not exist, or it is private and Git has no saved sign-in for it."
    } else if lower.contains("authentication") || lower.contains("terminal prompts disabled") || lower.contains("could not read username") {
        "It is private and Git has no saved sign-in for it."
    } else {
        "Git reported an error."
    };
    let detail = log.lines().map(str::trim).rfind(|l| !l.is_empty()).unwrap_or("");
    if detail.is_empty() { format!("Could not download {what}. {hint}") } else { format!("Could not download {what}. {hint} ({detail})") }
}

fn clone(fetch: &Fetch, src: &Source) -> Result<Checkout, String> {
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = fetch.work_dir.join(format!("ferrule-install-{}-{stamp}-{n}", std::process::id()));
    fs::create_dir_all(&dir).map_err(|e| format!("cannot create a temp folder in {}: {e}", fetch.work_dir.display()))?;
    let checkout = Checkout { dir };
    let log_path = checkout.dir.join("git.log");
    let log = fs::File::create(&log_path).map_err(|e| format!("cannot create a temp file: {e}"))?;

    let allow = format!("protocol.{}.allow=always", fetch.host.protocol);
    let mut cmd = Command::new("git");
    cmd.args(["-c", "core.symlinks=false", "-c", "core.autocrlf=false", "-c", "protocol.allow=never", "-c", &allow])
        .args(["clone", "--quiet", "--depth", "1", "--single-branch", "--no-tags"]);
    if let Some(git_ref) = &src.git_ref {
        cmd.args(["--branch", git_ref]);
    }
    cmd.arg("--").arg(fetch.host.url(src)).arg(checkout.root());
    // Never wait for a password prompt; use only what Git has saved.
    cmd.env("GIT_TERMINAL_PROMPT", "0").env("GCM_INTERACTIVE", "never").env("GIT_LFS_SKIP_SMUDGE", "1");
    cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::from(log));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // no console window
    }

    let mut child = cmd.spawn().map_err(|e| match e.kind() {
        io::ErrorKind::NotFound => "Git is not installed, or is not on your PATH. Install Git for Windows, then try again.".to_string(),
        _ => format!("cannot start git: {e}"),
    })?;
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if started.elapsed() > CLONE_TIMEOUT => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("Could not download {}/{}. It took longer than 2 minutes.", src.owner, src.repo));
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(50)),
            Err(e) => return Err(format!("cannot wait for git: {e}")),
        }
    };
    if !status.success() {
        let text = fs::read_to_string(&log_path).unwrap_or_default();
        return Err(clone_failure(src, &text));
    }
    // The skill is a plain copy of the files. Git's own data stays behind.
    let _ = fs::remove_dir_all(checkout.root().join(".git"));
    Ok(checkout)
}

// ---- checks before copying ----

fn check_size(dir: &Path, limits: Limits) -> Result<(), String> {
    fn go(dir: &Path, depth: usize, files: &mut usize, bytes: &mut u64, limits: Limits) -> Result<(), String> {
        let too_large = || {
            format!(
                "This skill is too large to install (the limit is {} files or {} MB).",
                limits.max_files,
                limits.max_bytes / (1024 * 1024)
            )
        };
        if depth > 32 {
            return Err("This skill is nested too deeply to install.".into());
        }
        for entry in fs::read_dir(dir).map_err(|e| format!("cannot read {}: {e}", dir.display()))? {
            let entry = entry.map_err(|e| format!("cannot read {}: {e}", dir.display()))?;
            let path = entry.path();
            let meta = fs::symlink_metadata(&path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
            if meta.is_dir() {
                if !matches!(kind_of(&path), Ok(LinkKind::Folder)) {
                    return Err(format!("{} is a link. Ferrule will not install links.", path.display()));
                }
                go(&path, depth + 1, files, bytes, limits)?;
            } else {
                *files += 1;
                *bytes += meta.len();
                if *files > limits.max_files || *bytes > limits.max_bytes {
                    return Err(too_large());
                }
            }
        }
        Ok(())
    }
    go(dir, 0, &mut 0, &mut 0, limits)
}

// ---- preview ----

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum SharedStatus {
    /// Not in the shared folder yet.
    Fresh,
    /// The shared folder already holds this exact skill.
    Installed,
    /// The shared folder has a different skill under that name.
    Conflict,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewSkill {
    pub subpath: String,
    pub folder: String,
    pub name: String,
    pub description: String,
    pub status: SharedStatus,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    /// `owner/repo`.
    pub source: String,
    pub skills: Vec<PreviewSkill>,
}

fn shared_status(skill_dir: &Path, dest: &Path) -> SharedStatus {
    match kind_of(dest) {
        Err(_) => SharedStatus::Fresh,
        Ok(LinkKind::Folder) => match (linker::tree_hash(skill_dir), linker::tree_hash(dest)) {
            (Ok(a), Ok(b)) if a == b => SharedStatus::Installed,
            _ => SharedStatus::Conflict,
        },
        Ok(_) => SharedStatus::Conflict,
    }
}

/// Downloads the repo to a temp folder, lists the skills in it, and deletes the download.
pub fn preview(fetch: &Fetch, input: &str, shared_dir: &Path) -> Result<Preview, String> {
    let src = parse(input)?;
    let checkout = clone(fetch, &src)?;
    let root = checkout.root();
    let skills = candidates(&root, &src, None)?
        .into_iter()
        .map(|f| {
            let dir = if f.subpath.is_empty() { root.clone() } else { root.join(&f.subpath) };
            let status = shared_status(&dir, &shared_dir.join(&f.folder));
            PreviewSkill { subpath: f.subpath, folder: f.folder, name: f.name, description: f.description, status }
        })
        .collect();
    Ok(Preview { source: format!("{}/{}", src.owner, src.repo), skills })
}

// ---- install ----

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[derive(Default)]
pub struct InstallRequest {
    pub input: String,
    /// The skill to install when the link does not name one.
    pub subpath: Option<String>,
    /// Install under this folder name instead, for when the name is taken.
    pub folder_name: Option<String>,
    pub harness_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HarnessOutcome {
    pub harness_id: String,
    pub ok: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallResult {
    /// Real path of the skill in the shared folder.
    pub skill_id: String,
    pub name: String,
    pub folder: String,
    /// The shared folder already held this exact skill, so nothing was copied.
    pub already_installed: bool,
    pub harnesses: Vec<HarnessOutcome>,
}

pub struct Paths<'a> {
    pub shared_dir: &'a Path,
    pub ledger: &'a Path,
    pub sources: &'a Path,
}

/// Installs one skill into the shared folder and links it into each harness. A harness that cannot
/// take it is reported in the result; the shared copy and the other harnesses still succeed.
pub fn install(fetch: &Fetch, defs: &[HarnessDef], req: &InstallRequest, paths: &Paths) -> Result<InstallResult, String> {
    if req.harness_ids.is_empty() {
        return Err("Pick at least one harness to install into. Otherwise the skill would not show up anywhere.".into());
    }
    let folder_override = match &req.folder_name {
        Some(name) if sanitize_folder(name).as_deref() != Some(name.as_str()) => {
            return Err(format!("{name:?} is not a usable folder name. Use letters, numbers, dots, dashes and underscores."));
        }
        other => other.clone(),
    };
    let src = parse(&req.input)?;
    // A corrupt record file stops the install before anything is copied.
    ledger::load(paths.ledger)?;
    let mut records = sources::load(paths.sources)?;

    let checkout = clone(fetch, &src)?;
    let root = checkout.root();
    let mut found = candidates(&root, &src, req.subpath.as_deref())?;
    if found.len() > 1 {
        let names: Vec<&str> = found.iter().map(|f| f.name.as_str()).collect();
        return Err(format!("{}/{} holds {} skills: {}. Choose one.", src.owner, src.repo, found.len(), names.join(", ")));
    }
    let skill = found.remove(0);
    let skill_dir = if skill.subpath.is_empty() { root.clone() } else { root.join(&skill.subpath) };
    check_size(&skill_dir, fetch.limits)?;

    let folder = folder_override.unwrap_or_else(|| skill.folder.clone());
    let dest = paths.shared_dir.join(&folder);
    let already = match shared_status(&skill_dir, &dest) {
        SharedStatus::Conflict => {
            return Err(format!(
                "A different skill named {folder:?} is already in {}. Rename the new one and try again.",
                paths.shared_dir.display()
            ));
        }
        SharedStatus::Installed => true,
        SharedStatus::Fresh => {
            fs::create_dir_all(paths.shared_dir).map_err(|e| format!("cannot create {}: {e}", paths.shared_dir.display()))?;
            linker::link(&skill_dir, &dest, LinkMode::Copy)?;
            false
        }
    };

    let skill_id = fs::canonicalize(&dest).map(strip_verbatim).unwrap_or(dest.clone());
    let skill_id_text = skill_id.to_string_lossy().into_owned();
    if !already || !records.iter().any(|r| ledger::same_path(&r.skill_id, &skill_id_text)) {
        sources::upsert(
            &mut records,
            sources::Record {
                skill_id: skill_id_text.clone(),
                source: describe(&src, &skill.subpath),
                installed_at: sources::now_iso(),
                content_hash: manage::skill_md_hash(&skill_id)?,
            },
        );
        sources::save(paths.sources, &records).map_err(|e| format!("installed the skill but could not record where it came from: {e}"))?;
    }

    let mut harnesses: Vec<HarnessOutcome> = Vec::new();
    for id in &req.harness_ids {
        if harnesses.iter().any(|h| &h.harness_id == id) {
            continue;
        }
        let outcome = manage::enable_recorded(defs, &skill_id, id, paths.ledger);
        harnesses.push(HarnessOutcome { harness_id: id.clone(), ok: outcome.is_ok(), error: outcome.err() });
    }
    Ok(InstallResult { skill_id: skill_id_text, name: skill.name, folder, already_installed: already, harnesses })
}
