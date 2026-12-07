//! Turns raw per-folder scan entries into one library: skills keyed by real path,
//! each with the places it is deployed, plus groups of likely duplicates.

use crate::scanner::{LinkKind, RawEntry};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Deployment {
    pub harness_id: String,
    pub path: String,
    pub kind: LinkKind,
    /// The entry sits in a folder the harness no longer reads.
    pub legacy: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Skill {
    /// Real (resolved) folder path.
    pub id: String,
    pub name: String,
    pub description: String,
    pub content_hash: String,
    pub deployments: Vec<Deployment>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum MatchKey {
    Hash,
    Name,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateGroup {
    pub id: u32,
    pub matched_by: Vec<MatchKey>,
    pub skill_ids: Vec<String>,
}

/// Everything one harness folder yielded.
pub struct FolderEntries {
    pub harness_id: String,
    pub legacy: bool,
    pub entries: Vec<RawEntry>,
}

pub fn merge(folders: Vec<FolderEntries>) -> Vec<Skill> {
    let mut by_path: BTreeMap<String, Skill> = BTreeMap::new();
    for folder in folders {
        for e in folder.entries {
            let id = e.real_path.to_string_lossy().into_owned();
            let deployment = Deployment {
                harness_id: folder.harness_id.clone(),
                path: e.path.to_string_lossy().into_owned(),
                kind: e.kind,
                legacy: folder.legacy,
            };
            by_path
                .entry(id.clone())
                .or_insert_with(|| Skill {
                    id,
                    name: e.name,
                    description: e.description,
                    content_hash: e.content_hash,
                    deployments: vec![],
                })
                .deployments
                .push(deployment);
        }
    }
    let mut skills: Vec<Skill> = by_path.into_values().collect();
    skills.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then_with(|| a.id.cmp(&b.id)));
    skills
}

fn find_root(parent: &mut [usize], mut i: usize) -> usize {
    while parent[i] != i {
        parent[i] = parent[parent[i]];
        i = parent[i];
    }
    i
}

/// Groups skills that share a content hash or a name. Matches chain: if A matches B and B
/// matches C, all three land in one group.
pub fn find_duplicates(skills: &[Skill]) -> Vec<DuplicateGroup> {
    let mut parent: Vec<usize> = (0..skills.len()).collect();
    let mut buckets: Vec<(MatchKey, Vec<usize>)> = Vec::new();

    for (key, extract) in [
        (MatchKey::Hash, (|s: &Skill| s.content_hash.trim().to_string()) as fn(&Skill) -> String),
        (MatchKey::Name, |s: &Skill| s.name.trim().to_lowercase()),
    ] {
        let mut map: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        for (i, s) in skills.iter().enumerate() {
            let value = extract(s);
            if !value.is_empty() {
                map.entry(value).or_default().push(i);
            }
        }
        for members in map.into_values().filter(|m| m.len() > 1) {
            for w in members.windows(2) {
                let (a, b) = (find_root(&mut parent, w[0]), find_root(&mut parent, w[1]));
                if a != b {
                    parent[b] = a;
                }
            }
            buckets.push((key, members));
        }
    }

    let mut components: BTreeMap<usize, (Vec<usize>, Vec<MatchKey>)> = BTreeMap::new();
    for i in 0..skills.len() {
        let root = find_root(&mut parent, i);
        components.entry(root).or_default().0.push(i);
    }
    for (key, members) in &buckets {
        let root = find_root(&mut parent, members[0]);
        let keys = &mut components.get_mut(&root).expect("bucket member has a component").1;
        if !keys.contains(key) {
            keys.push(*key);
        }
    }

    let mut groups: Vec<(Vec<usize>, Vec<MatchKey>)> =
        components.into_values().filter(|(m, _)| m.len() > 1).collect();
    groups.sort_by_key(|(m, _)| m[0]);
    groups
        .into_iter()
        .enumerate()
        .map(|(n, (members, mut keys))| {
            keys.sort();
            DuplicateGroup {
                id: n as u32 + 1,
                matched_by: keys,
                skill_ids: members.into_iter().map(|i| skills[i].id.clone()).collect(),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn entry(real: &str, name: &str, hash: &str) -> RawEntry {
        RawEntry {
            folder_name: name.to_string(),
            path: PathBuf::from(format!("link-to-{real}")),
            real_path: PathBuf::from(real),
            kind: LinkKind::Folder,
            name: name.to_string(),
            description: format!("about {name}"),
            content_hash: hash.to_string(),
        }
    }

    fn folder(harness: &str, legacy: bool, entries: Vec<RawEntry>) -> FolderEntries {
        FolderEntries { harness_id: harness.to_string(), legacy, entries }
    }

    fn skill(id: &str, name: &str, hash: &str) -> Skill {
        Skill {
            id: id.to_string(),
            name: name.to_string(),
            description: String::new(),
            content_hash: hash.to_string(),
            deployments: vec![],
        }
    }

    // ---- merge ----

    #[test]
    fn same_real_path_in_two_harnesses_is_one_skill_with_two_deployments() {
        let skills = merge(vec![
            folder("claude-code", false, vec![entry("C:/lib/alpha", "alpha", "h1")]),
            folder("codex", false, vec![entry("C:/lib/alpha", "alpha", "h1")]),
        ]);
        assert_eq!(skills.len(), 1);
        let ids: Vec<_> = skills[0].deployments.iter().map(|d| d.harness_id.as_str()).collect();
        assert_eq!(ids, ["claude-code", "codex"]);
    }

    #[test]
    fn different_real_paths_stay_separate_skills() {
        let skills = merge(vec![
            folder("claude-code", false, vec![entry("C:/a/alpha", "alpha", "h1")]),
            folder("codex", false, vec![entry("C:/b/alpha", "alpha", "h1")]),
        ]);
        assert_eq!(skills.len(), 2);
    }

    #[test]
    fn deployment_carries_path_kind_and_legacy_flag() {
        let mut e = entry("C:/lib/alpha", "alpha", "h1");
        e.kind = LinkKind::Junction;
        let skills = merge(vec![folder("antigravity", true, vec![e])]);
        let d = &skills[0].deployments[0];
        assert_eq!(d.kind, LinkKind::Junction);
        assert!(d.legacy);
        assert_eq!(d.path, "link-to-C:/lib/alpha");
    }

    #[test]
    fn skills_are_sorted_by_name_ignoring_case() {
        let skills = merge(vec![folder(
            "claude-code",
            false,
            vec![entry("C:/z", "Zeta", "1"), entry("C:/a", "alpha", "2"), entry("C:/m", "Mid", "3")],
        )]);
        let names: Vec<_> = skills.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["alpha", "Mid", "Zeta"]);
    }

    #[test]
    fn same_name_skills_sort_by_id_so_output_is_stable() {
        let skills = merge(vec![folder(
            "claude-code",
            false,
            vec![entry("C:/b/x", "x", "1"), entry("C:/a/x", "x", "2")],
        )]);
        assert_eq!(skills[0].id, "C:/a/x");
        assert_eq!(skills[1].id, "C:/b/x");
    }

    #[test]
    fn empty_input_gives_empty_library() {
        assert!(merge(vec![]).is_empty());
        assert!(merge(vec![folder("codex", false, vec![])]).is_empty());
    }

    // ---- find_duplicates ----

    #[test]
    fn same_hash_different_paths_is_a_hash_duplicate() {
        let g = find_duplicates(&[skill("p1", "one", "H"), skill("p2", "two", "H")]);
        assert_eq!(g.len(), 1);
        assert_eq!(g[0].matched_by, [MatchKey::Hash]);
        assert_eq!(g[0].skill_ids, ["p1", "p2"]);
    }

    #[test]
    fn same_name_different_content_is_a_name_duplicate() {
        let g = find_duplicates(&[skill("p1", "tdd", "H1"), skill("p2", "tdd", "H2")]);
        assert_eq!(g.len(), 1);
        assert_eq!(g[0].matched_by, [MatchKey::Name]);
    }

    #[test]
    fn name_match_ignores_case_and_edge_whitespace() {
        let g = find_duplicates(&[skill("p1", "TDD", "H1"), skill("p2", " tdd ", "H2")]);
        assert_eq!(g.len(), 1);
    }

    #[test]
    fn same_name_and_hash_reports_both_keys() {
        let g = find_duplicates(&[skill("p1", "tdd", "H"), skill("p2", "tdd", "H")]);
        assert_eq!(g[0].matched_by, [MatchKey::Hash, MatchKey::Name]);
    }

    #[test]
    fn chains_merge_into_one_group() {
        // a~b by hash, b~c by name => one group of three
        let g = find_duplicates(&[
            skill("pa", "alpha", "H"),
            skill("pb", "beta", "H"),
            skill("pc", "beta", "other"),
        ]);
        assert_eq!(g.len(), 1);
        assert_eq!(g[0].skill_ids, ["pa", "pb", "pc"]);
        assert_eq!(g[0].matched_by, [MatchKey::Hash, MatchKey::Name]);
    }

    #[test]
    fn unique_skills_form_no_group() {
        assert!(find_duplicates(&[skill("p1", "a", "1"), skill("p2", "b", "2")]).is_empty());
        assert!(find_duplicates(&[]).is_empty());
        assert!(find_duplicates(&[skill("p1", "a", "1")]).is_empty());
    }

    #[test]
    fn blank_names_never_match_each_other() {
        assert!(find_duplicates(&[skill("p1", "", "1"), skill("p2", "  ", "2")]).is_empty());
    }

    #[test]
    fn group_ids_count_up_from_one_in_skill_order() {
        let g = find_duplicates(&[
            skill("p1", "a", "H1"),
            skill("p2", "b", "H1"),
            skill("p3", "c", "H2"),
            skill("p4", "d", "H2"),
        ]);
        assert_eq!(g.iter().map(|x| x.id).collect::<Vec<_>>(), [1, 2]);
        assert_eq!(g[0].skill_ids, ["p1", "p2"]);
        assert_eq!(g[1].skill_ids, ["p3", "p4"]);
    }

    #[test]
    fn serializes_camel_case() {
        let g = find_duplicates(&[skill("p1", "a", "H"), skill("p2", "b", "H")]);
        let v = serde_json::to_value(&g[0]).unwrap();
        assert_eq!(v["matchedBy"][0], "hash");
        assert_eq!(v["skillIds"][1], "p2");
    }
}
