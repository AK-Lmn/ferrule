//! Installing from a folder or an archive on this PC. Shares the fixtures of the GitHub tests.

use super::*;
use std::io::Write;

fn s(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

/// A zip with the given entries, stored uncompressed so names and sizes stay exactly as written.
fn make_zip(path: &Path, entries: &[(&str, &[u8])]) {
    let mut zw = zip::ZipWriter::new(fs::File::create(path).unwrap());
    let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for (name, body) in entries {
        zw.start_file(*name, opts).unwrap();
        zw.write_all(body).unwrap();
    }
    zw.finish().unwrap();
}

const PDF_MD: &[u8] = b"---\nname: pdf\ndescription: reads pdfs\n---\nbody\n";
const DOCX_MD: &[u8] = b"---\nname: docx\ndescription: writes docs\n---\nbody\n";

// ---- telling a path from a link ----

#[test]
fn a_folder_path_a_zip_and_a_skill_file_are_told_apart() {
    let t = TempDir::new().unwrap();
    let dir = t.path().join("my-skill");
    fs::create_dir_all(&dir).unwrap();
    let zip = t.path().join("a.zip");
    let skill = t.path().join("b.SKILL");
    make_zip(&zip, &[("x", b"x")]);
    make_zip(&skill, &[("x", b"x")]);
    assert!(matches!(classify(&s(&dir)), Ok(Origin::Folder(p)) if p == dir));
    assert!(matches!(classify(&s(&zip)), Ok(Origin::Archive(p)) if p == zip));
    assert!(matches!(classify(&s(&skill)), Ok(Origin::Archive(p)) if p == skill));
}

#[test]
fn a_path_copied_as_path_keeps_working_with_its_quotes_and_spaces() {
    let t = TempDir::new().unwrap();
    let dir = t.path().join("my skill");
    fs::create_dir_all(&dir).unwrap();
    for input in [format!("\"{}\"", s(&dir)), format!("  {}  ", s(&dir)), format!("'{}'", s(&dir))] {
        assert!(matches!(classify(&input), Ok(Origin::Folder(p)) if p == dir), "input {input:?}");
    }
}

#[test]
fn a_github_link_is_still_a_github_link() {
    assert!(matches!(classify("acme/tools@pdf"), Ok(Origin::Github(_))));
    assert!(matches!(classify("https://github.com/acme/tools"), Ok(Origin::Github(_))));
}

#[test]
fn a_path_that_is_missing_or_not_an_archive_is_explained() {
    let t = TempDir::new().unwrap();
    let missing = t.path().join("nope");
    assert!(classify(&s(&missing)).unwrap_err().to_lowercase().contains("does not exist"));
    let txt = t.path().join("notes.txt");
    fs::write(&txt, "x").unwrap();
    let err = classify(&s(&txt)).unwrap_err();
    assert!(err.contains(".zip") && err.contains(".skill"), "got: {err}");
}

// ---- a folder ----

fn skill_folder(t: &TempDir, name: &str) -> PathBuf {
    let dir = t.path().join(name);
    write(&dir, "SKILL.md", &skill_md(name));
    write(&dir, "tools/run.py", "print('x')\n");
    write(&dir, "references/notes.md", "notes\n");
    dir
}

#[test]
fn a_skill_folder_is_copied_whole_and_linked_out() {
    let fx = Fx::new();
    let t = TempDir::new().unwrap();
    let dir = skill_folder(&t, "my-skill");
    let r = fx.install(&req(&s(&dir), &["claude-code"])).unwrap();
    assert_eq!(r.folder, "my-skill");
    assert_eq!(r.name, "my-skill");
    assert!(!r.already_installed);
    let shared = fx.shared().join("my-skill");
    assert_eq!(fs::read_to_string(shared.join("tools/run.py")).unwrap(), "print('x')\n");
    assert!(shared.join("references/notes.md").is_file());
    assert!(r.harnesses[0].ok, "{:?}", r.harnesses[0].error);
    assert!(fx.home.path().join(".claude/skills/my-skill/tools/run.py").is_file());
    assert!(dir.join("SKILL.md").is_file(), "the original is left alone");
    assert!(fx.work_is_clean());
}

#[test]
fn the_folder_path_is_recorded_as_the_source() {
    let fx = Fx::new();
    let t = TempDir::new().unwrap();
    let dir = skill_folder(&t, "my-skill");
    fx.install(&req(&s(&dir), &["claude-code"])).unwrap();
    let records = fx.sources();
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].source, s(&dir));
    assert!(sources_same(&records[0].skill_id, &fx.shared().join("my-skill")));
}

#[test]
fn a_folder_of_skills_is_listed_and_one_is_chosen() {
    let fx = Fx::new();
    let t = TempDir::new().unwrap();
    let lib = t.path().join("library");
    write(&lib, "pdf/SKILL.md", &String::from_utf8_lossy(PDF_MD));
    write(&lib, "nested/docx/SKILL.md", &String::from_utf8_lossy(DOCX_MD));
    let p = preview_of(&fx, &s(&lib)).unwrap();
    assert_eq!(p.source, "library");
    let subs: Vec<&str> = p.skills.iter().map(|k| k.subpath.as_str()).collect();
    assert_eq!(subs, ["nested/docx", "pdf"]);

    let err = fx.install(&req(&s(&lib), &["claude-code"])).unwrap_err();
    assert!(err.contains("2 skills") && err.contains("Choose one"), "got: {err}");
    assert!(!fx.shared().exists());

    let mut r = req(&s(&lib), &["claude-code"]);
    r.subpath = Some("nested/docx".into());
    let done = fx.install(&r).unwrap();
    assert_eq!(done.folder, "docx");
    assert_eq!(fx.sources()[0].source, s(&lib.join("nested/docx")));
}

#[test]
fn a_folder_with_no_skill_installs_nothing() {
    let fx = Fx::new();
    let t = TempDir::new().unwrap();
    write(t.path(), "docs/readme.md", "x");
    let err = fx.install(&req(&s(t.path()), &["claude-code"])).unwrap_err();
    assert!(err.contains("SKILL.md"), "got: {err}");
    assert!(!fx.shared().exists());
}

#[test]
fn a_local_skill_never_overwrites_a_different_one_and_can_be_renamed() {
    let fx = Fx::new();
    let t = TempDir::new().unwrap();
    let dir = skill_folder(&t, "my-skill");
    fx.install(&req(&s(&dir), &["claude-code"])).unwrap();
    write(&dir, "SKILL.md", &skill_md("changed"));
    let err = fx.install(&req(&s(&dir), &["claude-code"])).unwrap_err();
    assert!(err.contains("already in"), "got: {err}");
    assert!(fs::read_to_string(fx.shared().join("my-skill/SKILL.md")).unwrap().contains("name: my-skill"));
    assert_eq!(preview_of(&fx, &s(&dir)).unwrap().skills[0].status, SharedStatus::Conflict);

    let mut r = req(&s(&dir), &["claude-code"]);
    r.folder_name = Some("my-skill-2".into());
    assert_eq!(fx.install(&r).unwrap().folder, "my-skill-2");
}

#[test]
fn installing_the_same_folder_again_is_a_no_op() {
    let fx = Fx::new();
    let t = TempDir::new().unwrap();
    let dir = skill_folder(&t, "my-skill");
    fx.install(&req(&s(&dir), &["claude-code"])).unwrap();
    let again = fx.install(&req(&s(&dir), &["claude-code"])).unwrap();
    assert!(again.already_installed);
    assert_eq!(fx.sources().len(), 1);
}

#[test]
fn an_oversized_folder_is_refused_before_anything_is_copied() {
    let fx = Fx::new();
    let t = TempDir::new().unwrap();
    let dir = skill_folder(&t, "my-skill");
    let defs = registry(fx.home.path());
    let shared = fx.shared();
    let (l, so) = (fx.home.path().join("l.json"), fx.home.path().join("s.json"));
    let f = Fetch { limits: Limits { max_files: 2, max_bytes: 1 << 20 }, ..fx.fetch() };
    let err = install(&f, &defs, &req(&s(&dir), &["claude-code"]), &fx.paths_in(&shared, &l, &so)).unwrap_err();
    assert!(err.to_lowercase().contains("too large"), "got: {err}");
    assert!(!shared.exists());
}

#[test]
fn a_huge_folder_tree_stops_the_search_instead_of_walking_forever() {
    let t = TempDir::new().unwrap();
    for i in 0..30 {
        fs::create_dir_all(t.path().join(format!("d{i:02}"))).unwrap();
    }
    write(t.path(), "zz/SKILL.md", &skill_md("zz"));
    // With room for only a few folders the skill at the end is never reached.
    assert!(find_skills_limited(t.path(), "r", 5).is_empty());
    assert_eq!(find_skills_limited(t.path(), "r", 1000).len(), 1);
}

// ---- an archive ----

#[test]
fn a_zip_with_a_skill_folder_installs_it() {
    let fx = Fx::new();
    let t = TempDir::new().unwrap();
    let z = t.path().join("bundle.zip");
    make_zip(&z, &[("pdf/SKILL.md", PDF_MD), ("pdf/tools/run.py", b"print('x')\n"), ("pdf/", b"")]);
    let r = fx.install(&req(&s(&z), &["claude-code"])).unwrap();
    assert_eq!(r.folder, "pdf");
    assert_eq!(fs::read_to_string(fx.shared().join("pdf/tools/run.py")).unwrap(), "print('x')\n");
    assert!(fx.home.path().join(".claude/skills/pdf/SKILL.md").is_file());
    assert_eq!(fx.sources()[0].source, format!("{}!/pdf", s(&z)));
    assert!(z.is_file(), "the archive is left alone");
    assert!(fx.work_is_clean(), "unpacked files left behind");
}

#[test]
fn a_skill_file_with_the_skill_at_the_top_is_named_after_the_file() {
    let fx = Fx::new();
    let t = TempDir::new().unwrap();
    let z = t.path().join("Cool Skill.skill");
    make_zip(&z, &[("SKILL.md", PDF_MD), ("notes.md", b"n")]);
    let p = preview_of(&fx, &s(&z)).unwrap();
    assert_eq!(p.source, "Cool Skill.skill");
    assert_eq!(p.skills[0].folder, "Cool-Skill");
    let r = fx.install(&req(&s(&z), &["claude-code"])).unwrap();
    assert_eq!(r.folder, "Cool-Skill");
    assert!(fx.shared().join("Cool-Skill/notes.md").is_file());
    assert_eq!(fx.sources()[0].source, s(&z));
}

#[test]
fn a_github_style_zip_with_one_top_folder_lists_every_skill_in_it() {
    let fx = Fx::new();
    let t = TempDir::new().unwrap();
    let z = t.path().join("tools-main.zip");
    make_zip(&z, &[("tools-main/README.md", b"r"), ("tools-main/skills/pdf/SKILL.md", PDF_MD), ("tools-main/skills/docx/SKILL.md", DOCX_MD)]);
    let p = preview_of(&fx, &s(&z)).unwrap();
    let subs: Vec<&str> = p.skills.iter().map(|k| k.subpath.as_str()).collect();
    assert_eq!(subs, ["tools-main/skills/docx", "tools-main/skills/pdf"]);
    assert!(fx.work_is_clean());
}

#[test]
fn backslash_names_from_old_zip_tools_are_understood() {
    let fx = Fx::new();
    let t = TempDir::new().unwrap();
    let z = t.path().join("old.zip");
    make_zip(&z, &[("pdf\\SKILL.md", PDF_MD), ("pdf\\tools\\run.py", b"x")]);
    let r = fx.install(&req(&s(&z), &["claude-code"])).unwrap();
    assert_eq!(r.folder, "pdf");
    assert!(fx.shared().join("pdf/tools/run.py").is_file());
}

#[test]
fn mac_resource_junk_in_a_zip_is_ignored() {
    let fx = Fx::new();
    let t = TempDir::new().unwrap();
    let z = t.path().join("m.zip");
    make_zip(&z, &[("pdf/SKILL.md", PDF_MD), ("__MACOSX/pdf/._SKILL.md", b"junk"), ("__MACOSX/other/SKILL.md", DOCX_MD)]);
    let p = preview_of(&fx, &s(&z)).unwrap();
    assert_eq!(p.skills.len(), 1);
    assert_eq!(p.skills[0].folder, "pdf");
}

#[test]
fn a_zip_entry_that_climbs_out_or_names_a_stream_is_refused_and_writes_nothing() {
    for bad in ["../evil.txt", "pdf/../../evil.txt", "/abs/evil.txt", "C:/evil.txt", "pdf/SKILL.md:stream", "pdf/con", "pdf/aux.txt", "pdf/trailing.", "pdf/a?b"] {
        let fx = Fx::new();
        let t = TempDir::new().unwrap();
        let z = t.path().join("bad.zip");
        make_zip(&z, &[("pdf/SKILL.md", PDF_MD), (bad, b"evil")]);
        let err = preview_of(&fx, &s(&z)).unwrap_err();
        assert!(err.contains("unsafe") || err.contains("cannot be unpacked"), "entry {bad:?} got: {err}");
        assert!(!fx.work.path().parent().unwrap().join("evil.txt").exists(), "entry {bad:?} escaped");
        assert!(fx.work_is_clean(), "entry {bad:?} left files");
    }
}

#[test]
fn a_zip_with_a_symlink_is_refused() {
    let fx = Fx::new();
    let t = TempDir::new().unwrap();
    let z = t.path().join("l.zip");
    let mut zw = zip::ZipWriter::new(fs::File::create(&z).unwrap());
    let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    zw.start_file("pdf/SKILL.md", opts).unwrap();
    zw.write_all(PDF_MD).unwrap();
    zw.add_symlink("pdf/link", "../../secret", opts).unwrap();
    zw.finish().unwrap();
    let err = preview_of(&fx, &s(&z)).unwrap_err();
    assert!(err.to_lowercase().contains("link"), "got: {err}");
    assert!(fx.work_is_clean());
}

#[test]
fn a_zip_that_unpacks_too_big_or_too_many_is_refused() {
    let t = TempDir::new().unwrap();
    let z = t.path().join("big.zip");
    make_zip(&z, &[("pdf/SKILL.md", PDF_MD), ("pdf/a.bin", &[0u8; 4096]), ("pdf/b.bin", &[0u8; 4096])]);
    for limits in [Limits { max_files: 2, max_bytes: 1 << 20 }, Limits { max_files: 100, max_bytes: 2000 }] {
        let fx = Fx::new();
        let f = Fetch { limits, ..fx.fetch() };
        let err = preview(&f, &s(&z), &fx.shared()).unwrap_err();
        assert!(err.to_lowercase().contains("too large"), "got: {err}");
        assert!(fx.work_is_clean());
    }
}

#[test]
fn a_file_that_is_not_really_a_zip_is_explained() {
    let fx = Fx::new();
    let t = TempDir::new().unwrap();
    let z = t.path().join("fake.zip");
    fs::write(&z, "this is not a zip").unwrap();
    let err = preview_of(&fx, &s(&z)).unwrap_err();
    assert!(err.contains("not a valid zip"), "got: {err}");
    assert!(fx.work_is_clean());
}

#[test]
fn a_zip_with_no_skill_installs_nothing() {
    let fx = Fx::new();
    let t = TempDir::new().unwrap();
    let z = t.path().join("docs.zip");
    make_zip(&z, &[("readme.md", b"r")]);
    let err = fx.install(&req(&s(&z), &["claude-code"])).unwrap_err();
    assert!(err.contains("SKILL.md"), "got: {err}");
    assert!(!fx.shared().exists());
    assert!(fx.work_is_clean());
}
