use super::*;
use crate::sources;
use std::fs;
use tempfile::TempDir;

fn skill(root: &TempDir) -> std::path::PathBuf {
    let s = root.path().join("pdf");
    fs::create_dir_all(s.join("scripts/deep")).unwrap();
    fs::write(s.join("SKILL.md"), "---\nname: pdf\ndescription: d\n---\nBody text\n").unwrap();
    fs::write(s.join("scripts/run.py"), "print(1)\n").unwrap();
    fs::write(s.join("scripts/deep/x.txt"), "abc").unwrap();
    s
}

#[test]
fn reads_skill_md_and_lists_every_file_with_its_size() {
    let root = TempDir::new().unwrap();
    let s = skill(&root);
    let d = detail(&s, &root.path().join("sources.json")).unwrap();
    assert!(d.skill_md.contains("Body text"));
    assert!(!d.truncated);
    let files: Vec<(&str, u64)> = d.files.iter().map(|f| (f.path.as_str(), f.size)).collect();
    assert_eq!(files, [("SKILL.md", 43), ("scripts/deep/x.txt", 3), ("scripts/run.py", 9)]);
    assert!(d.source.is_none());
}

#[test]
fn includes_where_it_was_installed_from() {
    let root = TempDir::new().unwrap();
    let s = skill(&root);
    let sp = root.path().join("sources.json");
    sources::save(
        &sp,
        &[sources::Record {
            skill_id: s.to_string_lossy().to_uppercase(),
            source: "https://github.com/o/r/tree/main/pdf".into(),
            installed_at: "2026-12-01T00:00:00Z".into(),
            content_hash: "h".into(),
            tree_hash: None,
            updated_at: Some("2026-12-09T00:00:00Z".into()),
        }],
    )
    .unwrap();
    let d = detail(&s, &sp).unwrap();
    let src = d.source.unwrap();
    assert_eq!(src.source, "https://github.com/o/r/tree/main/pdf");
    assert_eq!(src.updated_at.as_deref(), Some("2026-12-09T00:00:00Z"));
}

#[test]
fn a_huge_skill_md_is_cut_short() {
    let root = TempDir::new().unwrap();
    let s = skill(&root);
    fs::write(s.join("SKILL.md"), "é".repeat(MAX_TEXT)).unwrap();
    let d = detail(&s, &root.path().join("sources.json")).unwrap();
    assert!(d.truncated);
    assert!(d.skill_md.len() <= MAX_TEXT);
}

#[test]
fn the_file_list_is_capped() {
    let root = TempDir::new().unwrap();
    let s = skill(&root);
    for i in 0..MAX_FILES + 10 {
        fs::write(s.join(format!("f{i:04}.txt")), "x").unwrap();
    }
    let d = detail(&s, &root.path().join("sources.json")).unwrap();
    assert_eq!(d.files.len(), MAX_FILES);
    assert_eq!(d.file_count, MAX_FILES + 13);
}

#[test]
fn a_folder_without_skill_md_is_refused() {
    let root = TempDir::new().unwrap();
    assert!(detail(root.path(), &root.path().join("sources.json")).is_err());
    assert!(open_folder(root.path()).is_err());
}

#[test]
fn json_is_camel_case() {
    let root = TempDir::new().unwrap();
    let s = skill(&root);
    let v = serde_json::to_value(detail(&s, &root.path().join("sources.json")).unwrap()).unwrap();
    assert!(v.get("skillMd").is_some() && v.get("fileCount").is_some());
}
