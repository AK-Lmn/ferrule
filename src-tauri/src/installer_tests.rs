use super::*;
use crate::harness::registry;
use crate::ledger;
use crate::sources;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use tempfile::TempDir;

// ---- parsing ----

fn src(owner: &str, repo: &str, git_ref: Option<&str>, subpath: Option<&str>, skill: Option<&str>) -> Source {
    Source {
        owner: owner.into(),
        repo: repo.into(),
        git_ref: git_ref.map(Into::into),
        subpath: subpath.map(Into::into),
        skill: skill.map(Into::into),
    }
}

#[test]
fn a_plain_repo_url_parses() {
    for input in [
        "https://github.com/acme/tools",
        "https://github.com/acme/tools/",
        "https://github.com/acme/tools.git",
        "https://www.github.com/acme/tools",
        "github.com/acme/tools",
        "  https://github.com/acme/tools?tab=readme#install  ",
        "<https://github.com/acme/tools>",
        "acme/tools",
    ] {
        assert_eq!(parse(input), Ok(src("acme", "tools", None, None, None)), "input {input:?}");
    }
}

#[test]
fn tree_links_give_a_ref_and_a_subpath() {
    assert_eq!(
        parse("https://github.com/acme/tools/tree/main/skills/pdf-review"),
        Ok(src("acme", "tools", Some("main"), Some("skills/pdf-review"), None))
    );
    assert_eq!(parse("https://github.com/acme/tools/tree/v1.2"), Ok(src("acme", "tools", Some("v1.2"), None, None)));
}

#[test]
fn a_pasted_skill_md_link_means_its_folder() {
    assert_eq!(
        parse("https://github.com/acme/tools/blob/main/skills/pdf-review/SKILL.md"),
        Ok(src("acme", "tools", Some("main"), Some("skills/pdf-review"), None))
    );
    assert_eq!(parse("https://github.com/acme/tools/blob/main/SKILL.md"), Ok(src("acme", "tools", Some("main"), None, None)));
}

#[test]
fn owner_repo_at_skill_names_a_skill() {
    assert_eq!(parse("acme/tools@pdf-review"), Ok(src("acme", "tools", None, None, Some("pdf-review"))));
    assert_eq!(parse("github.com/acme/tools@pdf-review"), Ok(src("acme", "tools", None, None, Some("pdf-review"))));
}

#[test]
fn percent_encoded_spaces_in_a_subpath_are_decoded() {
    assert_eq!(
        parse("https://github.com/acme/tools/tree/main/my%20skills/pdf"),
        Ok(src("acme", "tools", Some("main"), Some("my skills/pdf"), None))
    );
}

#[test]
fn anything_else_is_refused_with_a_plain_reason() {
    for bad in [
        "",
        "   ",
        "pdf-review",
        "http://github.com/acme/tools",
        "https://gitlab.com/acme/tools",
        "https://gist.github.com/acme/abc",
        "https://github.com/acme",
        "https://github.com/acme/tools/issues/4",
        "--upload-pack=calc/x",
        "-oProxyCommand=x/y",
        "acme/-tools",
        "ac me/tools",
        "acme/tools@",
        "acme/tools@a/b",
        "acme/tools@..",
        "https://github.com/acme/tools/tree/main/../secrets",
        "https://github.com/acme/tools/tree/main/%2e%2e/secrets",
        "https://github.com/acme/tools/tree/main/a\\b",
        "https://github.com/acme/tools/tree/main/C:/x",
        "https://github.com/acme/tools/tree/-x/skills",
        "https://github.com/acme/tools/tree/ma in/skills",
        "file:///C:/repo",
        "C:\\Users\\me\\skill",
    ] {
        let err = parse(bad).unwrap_err();
        assert!(!err.is_empty(), "no message for {bad:?}");
    }
}

// ---- folder names ----

#[test]
fn folder_names_are_made_safe_for_windows() {
    assert_eq!(sanitize_folder("pdf-review").as_deref(), Some("pdf-review"));
    assert_eq!(sanitize_folder("  Hello World  ").as_deref(), Some("Hello-World"));
    assert_eq!(sanitize_folder("a/b\\c:d").as_deref(), Some("a-b-c-d"));
    assert_eq!(sanitize_folder("..hidden.").as_deref(), Some("hidden"));
    assert_eq!(sanitize_folder("v1.2_final").as_deref(), Some("v1.2_final"));
    for bad in ["", "   ", "...", "con", "NUL", "com1", "Lpt9", "con.txt"] {
        assert_eq!(sanitize_folder(bad), None, "accepted {bad:?}");
    }
    assert!(sanitize_folder(&"x".repeat(200)).unwrap().len() <= 64);
}

// ---- finding skills in a checkout ----

fn write(root: &Path, rel: &str, body: &str) {
    let p = root.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, body).unwrap();
}

fn skill_md(name: &str) -> String {
    format!("---\nname: {name}\ndescription: about {name}\n---\nbody\n")
}

#[test]
fn a_root_skill_is_named_after_the_repo() {
    let t = TempDir::new().unwrap();
    write(t.path(), "SKILL.md", &skill_md("Root Skill"));
    write(t.path(), "tools/run.py", "x");
    let found = find_skills(t.path(), "my-repo");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].subpath, "");
    assert_eq!(found[0].folder, "my-repo");
    assert_eq!(found[0].name, "Root Skill");
    assert_eq!(found[0].description, "about Root Skill");
}

#[test]
fn nested_skills_are_found_with_forward_slash_subpaths_in_order() {
    let t = TempDir::new().unwrap();
    write(t.path(), "skills/zeta/SKILL.md", &skill_md("zeta"));
    write(t.path(), "skills/alpha/SKILL.md", &skill_md("alpha"));
    write(t.path(), ".claude/skills/hidden-dir/SKILL.md", &skill_md("hidden-dir"));
    let found = find_skills(t.path(), "r");
    let subpaths: Vec<&str> = found.iter().map(|f| f.subpath.as_str()).collect();
    assert_eq!(subpaths, [".claude/skills/hidden-dir", "skills/alpha", "skills/zeta"]);
    assert_eq!(found[1].folder, "alpha");
}

#[test]
fn files_inside_a_skill_do_not_start_another_skill() {
    let t = TempDir::new().unwrap();
    write(t.path(), "skills/outer/SKILL.md", &skill_md("outer"));
    write(t.path(), "skills/outer/examples/inner/SKILL.md", &skill_md("inner"));
    let found = find_skills(t.path(), "r");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].name, "outer");
}

#[test]
fn git_node_modules_and_very_deep_folders_are_skipped() {
    let t = TempDir::new().unwrap();
    write(t.path(), ".git/x/SKILL.md", &skill_md("git"));
    write(t.path(), "node_modules/pkg/SKILL.md", &skill_md("npm"));
    write(t.path(), "a/b/c/d/e/f/g/SKILL.md", &skill_md("deep"));
    assert!(find_skills(t.path(), "r").is_empty());
}

#[test]
fn a_skill_without_a_header_falls_back_to_its_folder_name() {
    let t = TempDir::new().unwrap();
    write(t.path(), "skills/plain/SKILL.md", "just text\n");
    let found = find_skills(t.path(), "r");
    assert_eq!(found[0].name, "plain");
}

// ---- real git, against local repos standing in for GitHub ----

struct Fx {
    hosts: TempDir,
    home: TempDir,
    work: TempDir,
}

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .current_dir(dir)
        .args(["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false"])
        .args(args)
        .output()
        .expect("git must be installed to run these tests");
    assert!(out.status.success(), "git {args:?} failed: {}", String::from_utf8_lossy(&out.stderr));
}

impl Fx {
    fn new() -> Fx {
        let f = Fx { hosts: TempDir::new().unwrap(), home: TempDir::new().unwrap(), work: TempDir::new().unwrap() };
        // The Claude Code config folder exists, like an installed harness.
        fs::create_dir_all(f.home.path().join(".claude")).unwrap();
        f
    }

    fn host(&self) -> GitHost {
        GitHost { base: format!("file:///{}", self.hosts.path().to_string_lossy().replace('\\', "/")), protocol: "file".into() }
    }

    fn fetch(&self) -> Fetch {
        Fetch { host: self.host(), work_dir: self.work.path().to_path_buf(), limits: Limits::default() }
    }

    /// Makes `hosts/owner/repo.git` a repo with one commit on `main`.
    fn repo(&self, owner: &str, repo: &str, files: &[(&str, &str)]) -> PathBuf {
        let dir = self.hosts.path().join(owner).join(format!("{repo}.git"));
        fs::create_dir_all(&dir).unwrap();
        git(&dir, &["init", "-q", "-b", "main"]);
        for (rel, body) in files {
            write(&dir, rel, body);
        }
        git(&dir, &["add", "-A"]);
        git(&dir, &["commit", "-q", "-m", "init"]);
        dir
    }

    fn shared(&self) -> PathBuf {
        self.home.path().join(".skills")
    }

    fn paths_in<'a>(&'a self, shared: &'a Path, ledger: &'a Path, sources: &'a Path) -> Paths<'a> {
        Paths { shared_dir: shared, ledger, sources }
    }

    fn install(&self, req: &InstallRequest) -> Result<InstallResult, String> {
        let defs = registry(self.home.path());
        let shared = self.shared();
        let ledger = self.home.path().join("appdata").join("deployments.json");
        let sources = self.home.path().join("appdata").join("sources.json");
        install(&self.fetch(), &defs, req, &self.paths_in(&shared, &ledger, &sources))
    }

    fn ledger(&self) -> Vec<ledger::Record> {
        ledger::load(&self.home.path().join("appdata").join("deployments.json")).unwrap()
    }

    fn sources(&self) -> Vec<sources::Record> {
        sources::load(&self.home.path().join("appdata").join("sources.json")).unwrap()
    }

    fn work_is_clean(&self) -> bool {
        fs::read_dir(self.work.path()).unwrap().next().is_none()
    }
}

fn req(input: &str, harnesses: &[&str]) -> InstallRequest {
    InstallRequest {
        input: input.into(),
        subpath: None,
        folder_name: None,
        harness_ids: harnesses.iter().map(|s| s.to_string()).collect(),
    }
}

const ONE_SKILL: &[(&str, &str)] = &[
    ("skills/pdf/SKILL.md", "---\nname: pdf\ndescription: reads pdfs\n---\nbody\n"),
    ("skills/pdf/tools/run.py", "print('x')\n"),
    ("skills/pdf/references/notes.md", "notes\n"),
    ("README.md", "readme\n"),
];

const TWO_SKILLS: &[(&str, &str)] = &[
    ("skills/pdf/SKILL.md", "---\nname: pdf\ndescription: reads pdfs\n---\nbody\n"),
    ("skills/docx/SKILL.md", "---\nname: docx\ndescription: writes docs\n---\nbody\n"),
];

#[test]
fn installing_copies_the_whole_skill_folder_and_links_it_out() {
    let fx = Fx::new();
    fx.repo("acme", "tools", ONE_SKILL);
    let r = fx.install(&req("acme/tools", &["claude-code"])).unwrap();
    let shared_skill = fx.shared().join("pdf");
    assert_eq!(r.folder, "pdf");
    assert_eq!(r.name, "pdf");
    assert!(!r.already_installed);
    assert!(shared_skill.join("SKILL.md").is_file());
    assert_eq!(fs::read_to_string(shared_skill.join("tools/run.py")).unwrap(), "print('x')\n");
    assert!(shared_skill.join("references/notes.md").is_file());
    assert!(!shared_skill.join(".git").exists());
    assert!(!fx.shared().join("README.md").exists(), "only the skill folder is installed");
    assert_eq!(r.harnesses.len(), 1);
    assert!(r.harnesses[0].ok, "{:?}", r.harnesses[0].error);
    assert!(fx.home.path().join(".claude/skills/pdf/tools/run.py").is_file());
    assert_eq!(fx.ledger().len(), 1);
    assert!(fx.work_is_clean(), "temp checkout left behind");
}

#[test]
fn the_source_is_recorded_without_touching_the_skill_folder() {
    let fx = Fx::new();
    fx.repo("acme", "tools", ONE_SKILL);
    fx.install(&req("acme/tools", &["claude-code"])).unwrap();
    let records = fx.sources();
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].source, "https://github.com/acme/tools/tree/HEAD/skills/pdf");
    assert_eq!(records[0].installed_at.len(), 20);
    assert_eq!(records[0].content_hash.len(), 64);
    // The whole folder's hash too, so an update check can tell a change upstream from an edit here.
    assert_eq!(records[0].tree_hash.as_deref(), Some(linker::tree_hash(&fx.shared().join("pdf")).unwrap().as_str()));
    assert_eq!(records[0].updated_at, None);
    assert!(sources_same(&records[0].skill_id, &fx.shared().join("pdf")));
    let names: Vec<_> = fs::read_dir(fx.shared().join("pdf")).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert_eq!(names.len(), 3, "got {names:?}"); // SKILL.md, tools, references
}

fn sources_same(a: &str, b: &Path) -> bool {
    // The installer records the resolved folder. A temp dir can come back as a short 8.3 name
    // (C:\Users\RUNNER~1\...), as on GitHub's Windows runners, so resolve the expected path too.
    let b = fs::canonicalize(b).map(crate::scanner::strip_verbatim).unwrap_or_else(|_| b.to_path_buf());
    ledger::same_path(a, &b.to_string_lossy())
}

#[test]
fn a_file_is_installed_byte_for_byte_even_with_unix_line_endings() {
    let fx = Fx::new();
    fx.repo("acme", "tools", &[("SKILL.md", "---\nname: lf\ndescription: d\n---\nline one\nline two\n")]);
    fx.install(&req("acme/tools", &["claude-code"])).unwrap();
    let bytes = fs::read(fx.shared().join("tools/SKILL.md")).unwrap();
    assert!(!bytes.contains(&b'\r'), "git changed the line endings");
}

#[test]
fn a_root_skill_installs_under_the_repo_name_without_the_git_folder() {
    let fx = Fx::new();
    fx.repo("acme", "my-skill", &[("SKILL.md", "---\nname: Fancy Name\ndescription: d\n---\n"), ("tools/a.py", "a")]);
    let r = fx.install(&req("https://github.com/acme/my-skill", &["claude-code"])).unwrap();
    assert_eq!(r.folder, "my-skill");
    assert_eq!(r.name, "Fancy Name");
    assert!(fx.shared().join("my-skill/tools/a.py").is_file());
    assert!(!fx.shared().join("my-skill/.git").exists());
}

#[test]
fn a_repo_with_several_skills_needs_a_choice_and_installs_nothing_until_then() {
    let fx = Fx::new();
    fx.repo("acme", "tools", TWO_SKILLS);
    let err = fx.install(&req("acme/tools", &["claude-code"])).unwrap_err();
    assert!(err.contains("docx") && err.contains("pdf") && err.contains("2"), "got: {err}");
    assert!(!fx.shared().exists());
    assert!(fx.ledger().is_empty());
    assert!(fx.work_is_clean());
}

#[test]
fn the_choice_can_come_from_the_link_the_slug_or_the_request() {
    for (input, subpath) in [
        ("https://github.com/acme/tools/tree/main/skills/docx", None),
        ("acme/tools@docx", None),
        ("acme/tools", Some("skills/docx")),
    ] {
        let fx = Fx::new();
        fx.repo("acme", "tools", TWO_SKILLS);
        let mut r = req(input, &["claude-code"]);
        r.subpath = subpath.map(Into::into);
        let done = fx.install(&r).unwrap_or_else(|e| panic!("{input}: {e}"));
        assert_eq!(done.folder, "docx", "{input}");
        assert!(!fx.shared().join("pdf").exists(), "{input}: installed the wrong skill");
    }
}

#[test]
fn an_unknown_skill_or_subpath_is_a_clear_error() {
    let fx = Fx::new();
    fx.repo("acme", "tools", TWO_SKILLS);
    assert!(fx.install(&req("acme/tools@nope", &["claude-code"])).unwrap_err().contains("nope"));
    assert!(fx.install(&req("https://github.com/acme/tools/tree/main/skills/missing", &["claude-code"])).is_err());
    assert!(!fx.shared().exists());
}

#[test]
fn a_subpath_that_climbs_out_of_the_checkout_is_refused() {
    let fx = Fx::new();
    fx.repo("acme", "tools", TWO_SKILLS);
    let mut r = req("acme/tools", &["claude-code"]);
    for bad in ["../x", "skills/../../x", "C:/Windows", "\\\\server\\share", "/etc"] {
        r.subpath = Some(bad.into());
        assert!(fx.install(&r).is_err(), "accepted {bad:?}");
    }
    assert!(!fx.shared().exists());
}

#[test]
fn a_repo_with_no_skill_installs_nothing() {
    let fx = Fx::new();
    fx.repo("acme", "docs", &[("README.md", "hi")]);
    let err = fx.install(&req("acme/docs", &["claude-code"])).unwrap_err();
    assert!(err.contains("SKILL.md"), "got: {err}");
    assert!(!fx.shared().exists());
    assert!(fx.work_is_clean());
}

#[test]
fn installing_needs_at_least_one_harness() {
    let fx = Fx::new();
    fx.repo("acme", "tools", ONE_SKILL);
    let err = fx.install(&req("acme/tools", &[])).unwrap_err();
    assert!(err.to_lowercase().contains("harness"), "got: {err}");
    assert!(!fx.shared().exists());
}

#[test]
fn a_harness_that_cannot_take_it_is_reported_while_the_rest_succeed() {
    let fx = Fx::new(); // no .codex folder
    fx.repo("acme", "tools", ONE_SKILL);
    let r = fx.install(&req("acme/tools", &["claude-code", "codex", "ghost"])).unwrap();
    let by_id = |id: &str| r.harnesses.iter().find(|h| h.harness_id == id).unwrap();
    assert!(by_id("claude-code").ok);
    assert!(!by_id("codex").ok && by_id("codex").error.as_deref().unwrap().contains("installed"));
    assert!(!by_id("ghost").ok);
    assert!(fx.shared().join("pdf/SKILL.md").is_file(), "the shared copy stays");
    assert!(!fx.home.path().join(".codex").exists(), "never creates a harness folder");
    assert_eq!(fx.ledger().len(), 1);
}

#[test]
fn installing_again_is_a_no_op_that_still_links_new_harnesses() {
    let fx = Fx::new();
    fs::create_dir_all(fx.home.path().join(".gemini")).unwrap();
    fx.repo("acme", "tools", ONE_SKILL);
    fx.install(&req("acme/tools", &["claude-code"])).unwrap();
    let again = fx.install(&req("acme/tools", &["claude-code", "antigravity"])).unwrap();
    assert!(again.already_installed);
    assert!(again.harnesses.iter().all(|h| h.ok), "{:?}", again.harnesses);
    assert_eq!(fx.ledger().len(), 2);
    assert_eq!(fx.sources().len(), 1);
}

#[test]
fn a_different_skill_with_the_same_folder_name_is_never_overwritten() {
    let fx = Fx::new();
    write(&fx.shared(), "pdf/SKILL.md", "---\nname: mine\ndescription: my own\n---\n");
    fx.repo("acme", "tools", ONE_SKILL);
    let err = fx.install(&req("acme/tools", &["claude-code"])).unwrap_err();
    assert!(err.contains("pdf") && err.to_lowercase().contains("rename"), "got: {err}");
    assert!(fs::read_to_string(fx.shared().join("pdf/SKILL.md")).unwrap().contains("my own"));
    assert!(fx.ledger().is_empty() && fx.sources().is_empty());
}

#[test]
fn a_rename_installs_next_to_the_existing_skill() {
    let fx = Fx::new();
    write(&fx.shared(), "pdf/SKILL.md", "---\nname: mine\ndescription: my own\n---\n");
    fx.repo("acme", "tools", ONE_SKILL);
    let mut r = req("acme/tools", &["claude-code"]);
    r.folder_name = Some("pdf-acme".into());
    let done = fx.install(&r).unwrap();
    assert_eq!(done.folder, "pdf-acme");
    assert!(fx.shared().join("pdf-acme/tools/run.py").is_file());
    assert!(fs::read_to_string(fx.shared().join("pdf/SKILL.md")).unwrap().contains("my own"));
    assert!(fx.home.path().join(".claude/skills/pdf-acme").exists());
}

#[test]
fn an_unsafe_rename_is_refused() {
    let fx = Fx::new();
    fx.repo("acme", "tools", ONE_SKILL);
    for bad in ["..", "a/b", "con", ""] {
        let mut r = req("acme/tools", &["claude-code"]);
        r.folder_name = Some(bad.into());
        assert!(fx.install(&r).is_err(), "accepted {bad:?}");
    }
    assert!(!fx.shared().exists());
}

#[test]
fn a_missing_repo_gives_a_plain_message_and_leaves_nothing() {
    let fx = Fx::new();
    let err = fx.install(&req("acme/ghost", &["claude-code"])).unwrap_err();
    assert!(err.to_lowercase().contains("could not download"), "got: {err}");
    assert!(!fx.shared().exists());
    assert!(fx.work_is_clean());
}

#[test]
fn a_missing_branch_names_the_branch() {
    let fx = Fx::new();
    fx.repo("acme", "tools", ONE_SKILL);
    let err = fx.install(&req("https://github.com/acme/tools/tree/nope/skills/pdf", &["claude-code"])).unwrap_err();
    assert!(err.contains("nope"), "got: {err}");
}

#[test]
fn a_named_branch_is_the_one_installed() {
    let fx = Fx::new();
    let dir = fx.repo("acme", "tools", ONE_SKILL);
    git(&dir, &["checkout", "-q", "-b", "next"]);
    write(&dir, "skills/pdf/SKILL.md", "---\nname: pdf-next\ndescription: next\n---\n");
    git(&dir, &["commit", "-q", "-am", "next"]);
    git(&dir, &["checkout", "-q", "main"]);
    let r = fx.install(&req("https://github.com/acme/tools/tree/next/skills/pdf", &["claude-code"])).unwrap();
    assert_eq!(r.name, "pdf-next");
}

#[test]
fn an_oversized_skill_is_refused_before_anything_is_copied() {
    let fx = Fx::new();
    fx.repo("acme", "tools", ONE_SKILL);
    let defs = registry(fx.home.path());
    let shared = fx.shared();
    let (l, s) = (fx.home.path().join("l.json"), fx.home.path().join("s.json"));
    for limits in [Limits { max_files: 2, max_bytes: 1 << 20 }, Limits { max_files: 100, max_bytes: 5 }] {
        let f = Fetch { limits, ..fx.fetch() };
        let err = install(&f, &defs, &req("acme/tools", &["claude-code"]), &fx.paths_in(&shared, &l, &s)).unwrap_err();
        assert!(err.to_lowercase().contains("too large"), "got: {err}");
    }
    assert!(!shared.exists());
}

// ---- preview ----

fn preview_of(fx: &Fx, input: &str) -> Result<Preview, String> {
    preview(&fx.fetch(), input, &fx.shared())
}

#[test]
fn a_preview_lists_every_skill_with_its_description() {
    let fx = Fx::new();
    fx.repo("acme", "tools", TWO_SKILLS);
    let p = preview_of(&fx, "acme/tools").unwrap();
    assert_eq!(p.source, "acme/tools");
    let names: Vec<&str> = p.skills.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["docx", "pdf"]);
    assert_eq!(p.skills[1].description, "reads pdfs");
    assert_eq!(p.skills[1].subpath, "skills/pdf");
    assert!(p.skills.iter().all(|s| s.status == SharedStatus::Fresh));
    assert!(fx.work_is_clean());
    assert!(!fx.shared().exists(), "a preview changes nothing");
}

#[test]
fn a_preview_narrows_to_the_skill_the_link_names() {
    let fx = Fx::new();
    fx.repo("acme", "tools", TWO_SKILLS);
    let p = preview_of(&fx, "acme/tools@pdf").unwrap();
    assert_eq!(p.skills.len(), 1);
    assert_eq!(p.skills[0].folder, "pdf");
}

#[test]
fn a_preview_says_whether_the_shared_folder_already_has_it() {
    let fx = Fx::new();
    fx.repo("acme", "tools", TWO_SKILLS);
    fx.install(&req("acme/tools@pdf", &["claude-code"])).unwrap();
    write(&fx.shared(), "docx/SKILL.md", "---\nname: other\ndescription: different\n---\n");
    let p = preview_of(&fx, "acme/tools").unwrap();
    let status = |f: &str| p.skills.iter().find(|s| s.folder == f).unwrap().status;
    assert_eq!(status("pdf"), SharedStatus::Installed);
    assert_eq!(status("docx"), SharedStatus::Conflict);
}

#[test]
fn a_preview_of_nothing_is_an_error() {
    let fx = Fx::new();
    fx.repo("acme", "docs", &[("README.md", "x")]);
    assert!(preview_of(&fx, "acme/docs").unwrap_err().contains("SKILL.md"));
    assert!(preview_of(&fx, "not a link").is_err());
}

#[test]
fn preview_json_is_camel_case_with_kebab_statuses() {
    let fx = Fx::new();
    fx.repo("acme", "tools", TWO_SKILLS);
    let v = serde_json::to_value(preview_of(&fx, "acme/tools").unwrap()).unwrap();
    assert_eq!(v["skills"][0]["status"], "fresh");
    assert!(v["skills"][0]["subpath"].is_string());
    let r = serde_json::to_value(InstallResult {
        skill_id: "x".into(),
        name: "n".into(),
        folder: "f".into(),
        already_installed: true,
        harnesses: vec![HarnessOutcome { harness_id: "h".into(), ok: false, error: Some("e".into()) }],
    })
    .unwrap();
    assert_eq!(r["alreadyInstalled"], true);
    assert_eq!(r["harnesses"][0]["harnessId"], "h");
}

#[test]
fn git_may_only_use_the_one_transport_it_was_given() {
    let fx = Fx::new();
    fx.repo("acme", "tools", ONE_SKILL);
    // The repo exists locally, but this host only allows https, so a file:// remote must be refused.
    let strict = Fetch { host: GitHost { protocol: "https".into(), ..fx.host() }, ..fx.fetch() };
    let err = preview(&strict, "acme/tools", &fx.shared()).unwrap_err();
    assert!(err.to_lowercase().contains("could not download"), "got: {err}");
    assert!(fx.work_is_clean());
}

#[path = "installer_local_tests.rs"]
mod local;
