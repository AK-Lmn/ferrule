use super::*;
use std::fs;
use tempfile::TempDir;

fn skill(dir: &std::path::Path, name: &str) {
    let s = dir.join(name);
    fs::create_dir_all(&s).unwrap();
    fs::write(s.join("SKILL.md"), format!("---\nname: {name}\ndescription: about {name}\n---\n")).unwrap();
}

#[test]
fn folders_are_added_once_and_removed() {
    let t = TempDir::new().unwrap();
    let list = t.path().join("appdata/projects.json");
    let proj = t.path().join("web");
    fs::create_dir_all(&proj).unwrap();
    let p = proj.to_string_lossy().into_owned();

    assert!(load(&list).unwrap().is_empty());
    assert_eq!(add(&list, &p).unwrap(), std::slice::from_ref(&p));
    assert_eq!(add(&list, &p.to_uppercase()).unwrap().len(), 1, "the same folder twice is one entry");
    assert_eq!(remove(&list, &p.to_uppercase()).unwrap(), Vec::<String>::new());
}

#[test]
fn only_existing_full_paths_can_be_added() {
    let t = TempDir::new().unwrap();
    let list = t.path().join("projects.json");
    assert!(add(&list, "relative/dir").is_err());
    assert!(add(&list, &t.path().join("nope").to_string_lossy()).is_err());
    assert!(!list.exists());
}

#[test]
fn scanning_finds_skills_in_each_harness_folder_of_a_project() {
    let t = TempDir::new().unwrap();
    let proj = t.path().join("web");
    skill(&proj.join(".claude/skills"), "deploy");
    skill(&proj.join(".agents/skills"), "lint");
    skill(&proj.join(".opencode/skills"), "review");
    fs::create_dir_all(proj.join(".claude/skills/not-a-skill")).unwrap();

    let out = scan(&[proj.to_string_lossy().into_owned()]);

    assert_eq!(out.len(), 1);
    assert_eq!(out[0].name, "web");
    assert!(out[0].error.is_none());
    let got: Vec<(&str, &str)> = out[0].skills.iter().map(|s| (s.name.as_str(), s.place.as_str())).collect();
    assert_eq!(got, [("deploy", ".claude/skills"), ("lint", ".agents/skills"), ("review", ".opencode/skills")]);
    assert_eq!(out[0].skills[0].description, "about deploy");
    assert_eq!(out[0].skills[0].harnesses, ["Claude Code"]);
    assert_eq!(out[0].skills[1].harnesses, ["Codex", "Paseo"]);
}

#[test]
fn a_project_folder_that_is_gone_is_reported_not_dropped() {
    let t = TempDir::new().unwrap();
    let gone = t.path().join("old").to_string_lossy().into_owned();
    let out = scan(&[gone]);
    assert_eq!(out.len(), 1);
    assert!(out[0].error.as_deref().unwrap().contains("not found"));
}

#[test]
fn a_project_without_skills_is_listed_empty() {
    let t = TempDir::new().unwrap();
    let out = scan(&[t.path().to_string_lossy().into_owned()]);
    assert!(out[0].skills.is_empty() && out[0].error.is_none());
}
