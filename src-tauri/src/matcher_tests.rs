use super::*;

fn skill(name: &str, description: &str) -> SkillEntry {
    SkillEntry { name: name.into(), description: description.into(), path: format!("C:/skills/{name}/SKILL.md").into(), triggers: Triggers::default() }
}

fn with(mut s: SkillEntry, keywords: &[&str], regex: &[&str], globs: &[&str]) -> SkillEntry {
    s.triggers = Triggers {
        keywords: keywords.iter().map(|k| k.to_string()).collect(),
        regex: regex.iter().map(|k| k.to_string()).collect(),
        globs: globs.iter().map(|k| k.to_string()).collect(),
        muted: false,
    };
    s
}

fn library() -> Vec<SkillEntry> {
    vec![
        skill("pdf", "Reads PDF files, extracts text and tables, fills in forms, and merges or splits documents."),
        skill("docx", "Creates and edits Word documents with tracked changes, comments and formatting."),
        skill("systematic-debugging", "Use when encountering any bug, test failure, or unexpected behavior, before proposing fixes."),
        skill("frontend-ui", "Builds web interfaces: layout, typography, color, spacing, responsive components and accessibility."),
        skill("git-workflow", "Commits, branches, rebases and pull requests with clean history and conventional messages."),
    ]
}

fn names(m: &[Match], skills: &[SkillEntry]) -> Vec<String> {
    m.iter().map(|x| skills[x.index].name.clone()).collect()
}

// ---- words ----

#[test]
fn words_are_lowercase_alphanumeric_runs() {
    assert_eq!(words("Fix the Bug-Tracker, v2.1 (urgent)!"), ["fix", "the", "bug", "tracker", "v2", "1", "urgent"]);
    assert_eq!(words("  "), Vec::<String>::new());
}

#[test]
fn light_stemming_joins_common_endings() {
    for (a, b) in [("extracts", "extract"), ("extracting", "extract"), ("extracted", "extract"), ("libraries", "library"), ("files", "file")] {
        assert_eq!(stem(a), stem(b), "{a} vs {b}");
    }
    assert_eq!(stem("pdf"), "pdf");
    assert_eq!(stem("bus"), "bus", "short words are left alone");
}

// ---- explicit triggers ----

#[test]
fn a_keyword_is_a_strong_match_on_whole_words_only() {
    let lib = vec![with(skill("pdf", "x"), &["pdf"], &[], &[])];
    assert_eq!(names(&rank("please summarize this PDF", &lib), &lib), ["pdf"]);
    assert!(rank("pdf", &lib).iter().all(|m| m.strength == Strength::Strong));
    assert!(rank("the pdfium library", &lib).is_empty(), "a longer word is not the keyword");
}

#[test]
fn a_keyword_can_be_a_phrase() {
    let lib = vec![with(skill("tdd", "x"), &["unit test"], &[], &[])];
    assert_eq!(rank("write a unit test for this", &lib).len(), 1);
    assert!(rank("a test of the unit", &lib).is_empty());
}

#[test]
fn a_regex_trigger_matches_the_prompt() {
    let lib = vec![with(skill("tickets", "x"), &[], &["(?i)\\bABC-\\d+\\b"], &[])];
    assert_eq!(rank("look at abc-1234 please", &lib).len(), 1);
    assert!(rank("look at abc-x please", &lib).is_empty());
}

#[test]
fn a_broken_regex_is_ignored_and_can_be_reported() {
    let lib = vec![with(skill("a", "x"), &["alpha"], &["("], &[])];
    assert_eq!(rank("alpha", &lib).len(), 1, "the keyword still works");
    assert!(check_regex("(").is_err());
    assert!(check_regex("\\d+").is_ok());
}

#[test]
fn a_file_glob_matches_a_path_in_the_prompt() {
    let lib = vec![with(skill("py", "x"), &[], &[], &["**/*.py", "Dockerfile"])];
    assert_eq!(rank("why does src/app/main.py crash", &lib).len(), 1);
    assert_eq!(rank("edit Dockerfile for me", &lib).len(), 1);
    assert!(rank("what is a python", &lib).is_empty());
}

#[test]
fn glob_rules() {
    assert!(glob_match("*.md", "README.md"));
    assert!(!glob_match("*.md", "docs/README.md"), "* stops at a slash");
    assert!(glob_match("**/*.md", "docs/a/README.md"));
    assert!(glob_match("**/*.md", "README.md"));
    assert!(glob_match("src/**", "src/a/b.rs"));
    assert!(glob_match("a?c", "abc"));
    assert!(!glob_match("a?c", "ac"));
    assert!(glob_match("*.TS", "x.ts"), "case does not matter on Windows");
}

#[test]
fn a_muted_skill_never_matches() {
    let mut s = with(skill("pdf", "Reads PDF files"), &["pdf"], &[], &[]);
    s.triggers.muted = true;
    assert!(rank("summarize this pdf file", &[s]).is_empty());
}

// ---- names ----

#[test]
fn naming_a_distinctive_skill_is_a_strong_match() {
    let lib = library();
    let m = rank("use the systematic debugging skill on this", &lib);
    assert_eq!(names(&m, &lib)[0], "systematic-debugging");
    assert_eq!(m[0].strength, Strength::Strong);
    let m = rank("/systematic-debugging now", &lib);
    assert_eq!(m[0].strength, Strength::Strong);
}

#[test]
fn a_short_plain_name_alone_is_only_a_weak_match() {
    let lib = library();
    let m = rank("merge pdf", &lib);
    assert_eq!(m[0].strength, Strength::Weak);
}

// ---- description fallback ----

#[test]
fn a_prompt_that_fits_a_description_matches_strongly() {
    let lib = library();
    let m = rank("extract the text and tables from this pdf and fill the forms", &lib);
    assert_eq!(names(&m, &lib)[0], "pdf");
    assert_eq!(m[0].strength, Strength::Strong);
}

#[test]
fn a_loose_overlap_is_weak() {
    let lib = library();
    let m = rank("can you merge these documents", &lib);
    assert_eq!(names(&m, &lib)[0], "pdf");
    assert_eq!(m[0].strength, Strength::Weak);
}

#[test]
fn unrelated_prompts_match_nothing() {
    let lib = library();
    for p in ["what is the weather today", "thanks!", "ok", "explain how rust lifetimes work", "", "   "] {
        assert!(rank(p, &lib).is_empty(), "prompt {p:?} matched {:?}", names(&rank(p, &lib), &lib));
    }
}

#[test]
fn one_common_word_is_not_enough() {
    let lib = library();
    assert!(rank("fix this bug", &lib).is_empty(), "one shared word is noise");
}

#[test]
fn a_skill_with_triggers_is_not_also_matched_by_its_description() {
    // Triggers are the user's own rules, so the description fallback stays out of the way.
    let lib = vec![with(skill("pdf", "Reads PDF files, extracts text and tables, fills in forms."), &["acrobat"], &[], &[])];
    assert!(rank("extract text and tables and forms from this file", &lib).is_empty());
    assert_eq!(rank("open it in acrobat", &lib).len(), 1);
}

#[test]
fn rarer_words_count_for_more() {
    // "text" is in every description here, so it should not carry a match on its own.
    let lib = vec![
        skill("a", "Handles text input and text output with careful text parsing."),
        skill("b", "Formats text with templates and text styles for text reports."),
        skill("c", "Cleans text, removes text noise, and normalizes text."),
    ];
    assert!(rank("please clean up this text", &lib).is_empty());
}

// ---- ranking and limits ----

#[test]
fn results_are_strongest_first_and_capped() {
    let mut lib = Vec::new();
    for i in 0..6 {
        lib.push(with(skill(&format!("s{i}"), "x"), &["alpha"], &[], &[]));
    }
    let m = rank("alpha", &lib);
    assert_eq!(m.iter().filter(|x| x.strength == Strength::Strong).count(), MAX_STRONG);
    assert!(m.len() <= MAX_STRONG + MAX_WEAK);
    assert!(m.windows(2).all(|w| (w[0].strength as u8) >= (w[1].strength as u8)));
}

#[test]
fn matches_say_why() {
    let lib = vec![with(skill("pdf", "x"), &["pdf"], &[], &[])];
    let m = rank("a pdf", &lib);
    assert!(m[0].reason.contains("pdf"), "reason was {:?}", m[0].reason);
}

#[test]
fn a_very_long_prompt_still_ranks_quickly_and_does_not_panic() {
    let lib = library();
    let prompt = "extract the text from this pdf ".repeat(20_000);
    let m = rank(&prompt, &lib);
    assert_eq!(names(&m, &lib)[0], "pdf");
}
