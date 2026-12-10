//! Updates for skills installed from GitHub. A check downloads each source repo once, with the
//! installer's locked-down shallow clone, and compares it with the installed copy. Applying an
//! update swaps the shared folder for the new version in one step, then refreshes the real copies
//! Ferrule made for harnesses that cannot follow a link. Links need nothing: they point at the
//! shared folder. Nothing from the skill is ever run.

use crate::harness::LinkMode;
use crate::installer::{self, Fetch, Source};
use crate::{ledger, linker, manage, sources};
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[cfg(test)]
#[path = "updates_tests.rs"]
mod tests;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum UpdateState {
    UpToDate,
    Available,
    /// The repo or the skill could not be reached; `message` says why.
    Unavailable,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateStatus {
    pub skill_id: String,
    pub source: String,
    pub state: UpdateState,
    /// The installed copy was edited here since it was installed or last updated. An update
    /// would replace those edits.
    pub local_changes: bool,
    pub message: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CopyFailure {
    pub dest: String,
    pub error: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Applied {
    pub skill_id: String,
    /// Harness copies brought up to date.
    pub refreshed: Vec<String>,
    /// Harness copies that could not be refreshed. Drift checks will show them as stale.
    pub failed: Vec<CopyFailure>,
}

// ---- deciding ----

/// Hashes of one skill: as recorded at install, as it is here, as it is upstream.
pub(crate) struct Hashes<'a> {
    pub recorded_tree: Option<&'a str>,
    pub recorded_md: &'a str,
    pub local_tree: &'a str,
    pub local_md: &'a str,
    pub remote_tree: &'a str,
    pub remote_md: &'a str,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Verdict {
    /// Upstream has something the installed copy lacks.
    pub upstream: bool,
    /// The installed copy was edited here.
    pub local: bool,
}

pub(crate) fn decide(h: &Hashes) -> Verdict {
    if h.local_tree == h.remote_tree {
        return Verdict { upstream: false, local: false };
    }
    match h.recorded_tree {
        Some(t) => Verdict { upstream: h.remote_tree != t, local: h.local_tree != t },
        // Records from before folder hashes only know SKILL.md.
        None => {
            let local = h.local_md != h.recorded_md;
            Verdict { upstream: h.remote_md != h.recorded_md || !local, local }
        }
    }
}

// ---- reading a record ----

/// The repo, branch and folder a record points at, or `None` for a skill installed from this PC.
fn github_source(record: &sources::Record) -> Option<Source> {
    if !record.source.starts_with("https://github.com/") {
        return None;
    }
    let mut src = installer::parse(&record.source).ok()?;
    // Recorded links say HEAD for "the default branch", which `git clone --branch` cannot take.
    if src.git_ref.as_deref() == Some("HEAD") {
        src.git_ref = None;
    }
    Some(src)
}

fn subpath_of(src: &Source) -> &str {
    src.subpath.as_deref().unwrap_or("")
}

struct Compared {
    verdict: Verdict,
    /// The skill's folder inside the checkout.
    remote_dir: PathBuf,
}

/// Compares one installed skill with its folder in a checkout.
fn compare(record: &sources::Record, src: &Source, checkout_root: &Path) -> Result<Compared, String> {
    let sub = subpath_of(src);
    let remote_dir = if sub.is_empty() { checkout_root.to_path_buf() } else { checkout_root.join(sub) };
    let what = format!("{}/{}", src.owner, src.repo);
    if !remote_dir.join("SKILL.md").is_file() {
        let place = if sub.is_empty() { "at the top".to_string() } else { sub.to_string() };
        return Err(format!("{what} no longer has a skill in {place}."));
    }
    let local = Path::new(&record.skill_id);
    if !local.join("SKILL.md").is_file() {
        return Err(format!("The installed copy at {} is missing.", local.display()));
    }
    let hash = |dir: &Path| linker::tree_hash(dir).map_err(|e| format!("cannot read {}: {e}", dir.display()));
    let (local_tree, remote_tree) = (hash(local)?, hash(&remote_dir)?);
    let (local_md, remote_md) = (manage::skill_md_hash(local)?, manage::skill_md_hash(&remote_dir)?);
    let verdict = decide(&Hashes {
        recorded_tree: record.tree_hash.as_deref(),
        recorded_md: &record.content_hash,
        local_tree: &local_tree,
        local_md: &local_md,
        remote_tree: &remote_tree,
        remote_md: &remote_md,
    });
    Ok(Compared { verdict, remote_dir })
}

// ---- checking ----

/// Checks every skill installed from GitHub. Each repo and branch is downloaded once. Skills
/// installed from a folder or archive on this PC are left out.
pub fn check(fetch: &Fetch, records: &[sources::Record]) -> Vec<UpdateStatus> {
    // Owner, repo and branch, lowercased so one download serves every skill from that repo.
    type RepoKey = (String, String, Option<String>);
    let mut groups: BTreeMap<RepoKey, Vec<(usize, Source)>> = BTreeMap::new();
    for (i, r) in records.iter().enumerate() {
        if let Some(src) = github_source(r) {
            let key = (src.owner.to_lowercase(), src.repo.to_lowercase(), src.git_ref.clone());
            groups.entry(key).or_default().push((i, src));
        }
    }
    let mut out: Vec<(usize, UpdateStatus)> = Vec::new();
    for members in groups.values() {
        let checkout = installer::clone(fetch, &members[0].1);
        for (i, src) in members {
            let r = &records[*i];
            let status = |state, local_changes, message| UpdateStatus { skill_id: r.skill_id.clone(), source: r.source.clone(), state, local_changes, message };
            let st = match &checkout {
                Err(e) => status(UpdateState::Unavailable, false, Some(e.clone())),
                Ok(c) => match compare(r, src, &c.root()) {
                    Err(e) => status(UpdateState::Unavailable, false, Some(e)),
                    Ok(cmp) => {
                        let state = if cmp.verdict.upstream { UpdateState::Available } else { UpdateState::UpToDate };
                        status(state, cmp.verdict.local, None)
                    }
                },
            };
            out.push((*i, st));
        }
    }
    out.sort_by_key(|(i, _)| *i);
    out.into_iter().map(|(_, s)| s).collect()
}

// ---- applying ----

/// Replaces an installed skill with the current version from its repo. Edits made here are only
/// replaced when `overwrite_local` is set.
pub fn apply(fetch: &Fetch, skill_id: &str, overwrite_local: bool, sources_path: &Path, ledger_path: &Path) -> Result<Applied, String> {
    let mut records = sources::load(sources_path)?;
    let deployments = ledger::load(ledger_path)?;
    let idx = records
        .iter()
        .position(|r| ledger::same_path(&r.skill_id, skill_id) && github_source(r).is_some())
        .ok_or_else(|| format!("{skill_id} was not installed from GitHub, so there is nothing to update it from."))?;
    let src = github_source(&records[idx]).expect("checked above");

    let checkout = installer::clone(fetch, &src)?;
    let cmp = compare(&records[idx], &src, &checkout.root())?;
    if !cmp.verdict.upstream {
        return Err("This skill is already up to date.".into());
    }
    if cmp.verdict.local && !overwrite_local {
        return Err("This skill was changed here since it was installed. Updating replaces those changes; confirm to go ahead.".into());
    }
    installer::check_size(&cmp.remote_dir, fetch.limits)?;

    let local = PathBuf::from(&records[idx].skill_id);
    linker::refresh_copy(&cmp.remote_dir, &local)?;

    let (mut refreshed, mut failed) = (Vec::new(), Vec::new());
    for d in deployments.iter().filter(|d| d.mode == LinkMode::Copy && ledger::same_path(&d.skill_id, &records[idx].skill_id)) {
        match linker::refresh_copy(&local, Path::new(&d.dest)) {
            Ok(()) => refreshed.push(d.dest.clone()),
            Err(error) => failed.push(CopyFailure { dest: d.dest.clone(), error }),
        }
    }

    let rec = &mut records[idx];
    rec.content_hash = manage::skill_md_hash(&local)?;
    rec.tree_hash = linker::tree_hash(&local).ok();
    rec.updated_at = Some(sources::now_iso());
    let skill_id = rec.skill_id.clone();
    sources::save(sources_path, &records).map_err(|e| format!("updated the skill but could not record it: {e}"))?;
    Ok(Applied { skill_id, refreshed, failed })
}
