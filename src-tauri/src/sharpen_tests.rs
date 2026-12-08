use super::*;
use crate::harness::LinkMode;
use crate::ledger::Record;
use crate::linker;
use std::fs;
use std::path::{Path, PathBuf};
use tempfile::TempDir;

fn kw(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

// ---- compose: the new description text ----

#[test]
fn adds_a_clause_with_the_keywords() {
    let c = compose("Reads PDF files.", &kw(&["acme memo", "invoice"]));
    assert_eq!(c.text, "Reads PDF files. Use when the user mentions: acme memo, invoice.");
    assert_eq!(c.used, kw(&["acme memo", "invoice"]));
    assert!(c.dropped.is_empty());
}

#[test]
fn adds_a_full_stop_when_the_description_has_none() {
    assert_eq!(compose("Reads PDF files", &kw(&["invoice"])).text, "Reads PDF files. Use when the user mentions: invoice.");
}

#[test]
fn keeps_other_closing_punctuation() {
    assert_eq!(compose("Reads PDFs!", &kw(&["x1"])).text, "Reads PDFs! Use when the user mentions: x1.");
}

#[test]
fn skips_keywords_the_description_already_says() {
    let c = compose("Edits Word documents and tracked changes.", &kw(&["Word documents", "memo"]));
    assert_eq!(c.used, kw(&["memo"]));
    assert_eq!(c.text, "Edits Word documents and tracked changes. Use when the user mentions: memo.");
}

#[test]
fn a_keyword_inside_another_word_does_not_count_as_present() {
    // "tax" is not said by "syntax".
    assert_eq!(compose("Fixes syntax errors.", &kw(&["tax"])).used, kw(&["tax"]));
}

#[test]
fn nothing_to_add_leaves_the_text_alone() {
    let c = compose("Reads PDF files.", &[]);
    assert_eq!(c.text, "Reads PDF files.");
    assert!(c.used.is_empty());
}

#[test]
fn duplicate_and_blank_keywords_are_dropped() {
    let c = compose("Reads files.", &kw(&["Invoice", " invoice ", "", "memo"]));
    assert_eq!(c.used, kw(&["Invoice", "memo"]));
}

#[test]
fn an_earlier_clause_is_replaced_not_stacked() {
    let once = compose("Reads PDF files.", &kw(&["invoice"])).text;
    let twice = compose(&once, &kw(&["invoice", "memo"]));
    assert_eq!(twice.text, "Reads PDF files. Use when the user mentions: invoice, memo.");
    assert_eq!(compose(&twice.text, &kw(&["invoice", "memo"])).text, twice.text);
}

#[test]
fn removing_every_keyword_removes_the_clause() {
    let once = compose("Reads PDF files.", &kw(&["invoice"])).text;
    assert_eq!(compose(&once, &[]).text, "Reads PDF files.");
}

#[test]
fn whitespace_in_the_description_is_folded() {
    assert_eq!(compose("Reads   PDF\n files.", &kw(&["invoice"])).text, "Reads PDF files. Use when the user mentions: invoice.");
}

#[test]
fn the_result_never_passes_the_length_limit() {
    let base = "x".repeat(MAX_DESCRIPTION - 60);
    let c = compose(&base, &kw(&["alpha beta", "gamma delta", "epsilon zeta", "eta theta", "iota kappa"]));
    assert!(c.text.chars().count() <= MAX_DESCRIPTION, "{}", c.text.chars().count());
    assert!(!c.used.is_empty() && !c.dropped.is_empty());
    assert_eq!(c.used.len() + c.dropped.len(), 5);
    // The ones kept are the first ones, in order.
    assert_eq!(c.used[0], "alpha beta");
}

#[test]
fn no_room_for_even_one_keyword_adds_nothing() {
    let base = "y".repeat(MAX_DESCRIPTION - 5);
    let c = compose(&base, &kw(&["invoice"]));
    assert_eq!(c.text, base);
    assert!(c.used.is_empty());
    assert_eq!(c.dropped, kw(&["invoice"]));
}

// ---- edit_text: rewriting the header ----

#[test]
fn plain_description_is_replaced_and_everything_else_is_byte_identical() {
    let text = "---\nname: pdf\ndescription: Reads PDFs.\nallowed-tools: Read, Write\n---\n\n# Body\ndescription: not this one\n";
    let e = edit_text(text, &kw(&["invoice"])).unwrap();
    assert_eq!(e.current, "Reads PDFs.");
    assert_eq!(e.proposed, "Reads PDFs. Use when the user mentions: invoice.");
    assert_eq!(
        e.new_text,
        "---\nname: pdf\ndescription: \"Reads PDFs. Use when the user mentions: invoice.\"\nallowed-tools: Read, Write\n---\n\n# Body\ndescription: not this one\n"
    );
}

#[test]
fn crlf_and_bom_survive() {
    let text = "\u{feff}---\r\nname: pdf\r\ndescription: Reads PDFs.\r\n---\r\n# Body\r\n";
    let e = edit_text(text, &kw(&["invoice"])).unwrap();
    assert_eq!(e.new_text, "\u{feff}---\r\nname: pdf\r\ndescription: \"Reads PDFs. Use when the user mentions: invoice.\"\r\n---\r\n# Body\r\n");
}

#[test]
fn double_quoted_stays_double_quoted_and_escapes() {
    let text = "---\nname: a\ndescription: \"Say \\\"hi\\\" to PDFs.\"\n---\n";
    let e = edit_text(text, &kw(&["invoice"])).unwrap();
    assert_eq!(e.current, "Say \"hi\" to PDFs.");
    assert_eq!(e.new_text, "---\nname: a\ndescription: \"Say \\\"hi\\\" to PDFs. Use when the user mentions: invoice.\"\n---\n");
}

#[test]
fn single_quoted_stays_single_quoted_and_doubles_its_quotes() {
    let text = "---\nname: a\ndescription: 'It''s a PDF tool.'\n---\n";
    let e = edit_text(text, &kw(&["o'clock"])).unwrap();
    assert_eq!(e.current, "It's a PDF tool.");
    assert_eq!(e.new_text, "---\nname: a\ndescription: 'It''s a PDF tool. Use when the user mentions: o''clock.'\n---\n");
}

#[test]
fn a_plain_value_that_would_break_yaml_is_quoted() {
    // "a: b" inside a plain scalar is not valid, so the new value must be quoted.
    let text = "---\nname: a\ndescription: Reads PDFs.\n---\n";
    let e = edit_text(text, &kw(&["error: timeout"])).unwrap();
    assert_eq!(e.new_text, "---\nname: a\ndescription: \"Reads PDFs. Use when the user mentions: error: timeout.\"\n---\n");
    assert!(e.note.as_deref().unwrap_or("").contains("quotes"));
}

#[test]
fn a_folded_block_becomes_one_line_and_the_next_key_is_kept() {
    let text = "---\nname: a\ndescription: >\n  Reads PDFs\n  and forms.\n\nlicense: MIT\n---\nbody\n";
    let e = edit_text(text, &kw(&["invoice"])).unwrap();
    assert_eq!(e.current, "Reads PDFs and forms.");
    assert_eq!(e.new_text, "---\nname: a\ndescription: \"Reads PDFs and forms. Use when the user mentions: invoice.\"\n\nlicense: MIT\n---\nbody\n");
    assert!(e.note.as_deref().unwrap_or("").contains("one line"));
}

#[test]
fn a_description_that_continues_on_indented_lines_is_read_whole() {
    let text = "---\nname: a\ndescription: Reads PDFs\n  and forms.\nlicense: MIT\n---\n";
    let e = edit_text(text, &kw(&["invoice"])).unwrap();
    assert_eq!(e.current, "Reads PDFs and forms.");
    assert!(e.new_text.contains("license: MIT"));
    assert!(!e.new_text.contains("\n  and forms."));
}

#[test]
fn a_missing_description_is_added_from_the_first_body_line() {
    let text = "---\nname: a\n---\n# Title\n\nDoes a useful thing.\nMore.\n";
    let e = edit_text(text, &kw(&["invoice"])).unwrap();
    assert_eq!(e.current, "");
    assert_eq!(e.proposed, "Does a useful thing. Use when the user mentions: invoice.");
    assert_eq!(e.new_text, "---\nname: a\ndescription: \"Does a useful thing. Use when the user mentions: invoice.\"\n---\n# Title\n\nDoes a useful thing.\nMore.\n");
}

#[test]
fn an_empty_description_value_is_filled_the_same_way() {
    let text = "---\nname: a\ndescription:\n---\nDoes a thing.\n";
    let e = edit_text(text, &kw(&["invoice"])).unwrap();
    assert_eq!(e.proposed, "Does a thing. Use when the user mentions: invoice.");
    assert_eq!(e.new_text, "---\nname: a\ndescription: \"Does a thing. Use when the user mentions: invoice.\"\n---\nDoes a thing.\n");
}

#[test]
fn no_description_and_no_text_to_borrow_is_skipped() {
    let err = edit_text("---\nname: a\n---\n", &kw(&["invoice"])).unwrap_err();
    assert!(err.contains("no description"), "{err}");
}

#[test]
fn a_file_without_a_header_is_skipped() {
    let err = edit_text("# Title\nText.\n", &kw(&["invoice"])).unwrap_err();
    assert!(err.contains("header"), "{err}");
}

#[test]
fn an_unclosed_header_is_skipped() {
    assert!(edit_text("---\nname: a\ndescription: x\n", &kw(&["i"])).unwrap_err().contains("header"));
}

#[test]
fn escapes_ferrule_cannot_round_trip_are_skipped() {
    let err = edit_text("---\nname: a\ndescription: \"caf\\u00e9 tool\"\n---\n", &kw(&["x"])).unwrap_err();
    assert!(err.contains("escape"), "{err}");
}

#[test]
fn an_inline_comment_is_skipped_rather_than_swallowed() {
    let err = edit_text("---\nname: a\ndescription: Reads PDFs. # keep me\n---\n", &kw(&["x"])).unwrap_err();
    assert!(err.contains("comment"), "{err}");
}

#[test]
fn nothing_to_change_reports_the_same_text() {
    let e = edit_text("---\nname: a\ndescription: Reads PDFs.\n---\n", &[]).unwrap();
    assert_eq!(e.new_text, "---\nname: a\ndescription: Reads PDFs.\n---\n");
    assert_eq!(e.current, e.proposed);
}

// ---- on disk ----

struct W {
    _t: TempDir,
    store: PathBuf,
    skills: PathBuf,
}

fn world() -> W {
    let t = TempDir::new().unwrap();
    let store = t.path().join("Ferrule");
    let skills = t.path().join("skills");
    fs::create_dir_all(&skills).unwrap();
    W { _t: t, store, skills }
}

const ORIGINAL: &str = "---\nname: docx\ndescription: Edits Word documents.\n---\n\n# Docx\nSteps.\n";

fn make(w: &W, folder: &str, text: &str) -> PathBuf {
    let p = w.skills.join(folder);
    fs::create_dir_all(&p).unwrap();
    fs::write(p.join("SKILL.md"), text).unwrap();
    p
}

fn read(dir: &Path) -> String {
    fs::read_to_string(dir.join("SKILL.md")).unwrap()
}

#[test]
fn preview_changes_nothing_on_disk() {
    let w = world();
    let dir = make(&w, "docx", ORIGINAL);
    let p = preview(&dir, &kw(&["acme memo"]), &w.store).unwrap();
    assert!(p.changed);
    assert_eq!(p.current, "Edits Word documents.");
    assert_eq!(p.proposed, "Edits Word documents. Use when the user mentions: acme memo.");
    assert_eq!(p.keywords_used, kw(&["acme memo"]));
    assert_eq!(read(&dir), ORIGINAL);
    assert!(!w.store.exists(), "a preview must not create Ferrule's folders");
}

#[test]
fn preview_with_no_keywords_says_why_nothing_changes() {
    let w = world();
    let dir = make(&w, "docx", ORIGINAL);
    let p = preview(&dir, &[], &w.store).unwrap();
    assert!(!p.changed);
    assert!(p.reason.as_deref().unwrap_or("").contains("keyword"), "{:?}", p.reason);
}

#[test]
fn apply_writes_the_description_saves_a_backup_and_changes_nothing_else() {
    let w = world();
    let dir = make(&w, "docx", ORIGINAL);
    fs::write(dir.join("notes.txt"), "keep").unwrap();
    let p = preview(&dir, &kw(&["acme memo"]), &w.store).unwrap();
    let done = apply(&dir, &kw(&["acme memo"]), &p.base_hash, &w.store, &[]).unwrap();

    assert_eq!(
        read(&dir),
        "---\nname: docx\ndescription: \"Edits Word documents. Use when the user mentions: acme memo.\"\n---\n\n# Docx\nSteps.\n"
    );
    assert_eq!(fs::read_to_string(&done.backup).unwrap(), ORIGINAL);
    assert!(Path::new(&done.backup).starts_with(&w.store));
    assert_eq!(fs::read_to_string(dir.join("notes.txt")).unwrap(), "keep");
    let names: Vec<_> = fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    assert!(!names.iter().any(|n| n.contains("tmp")), "left a temp file: {names:?}");
}

#[test]
fn apply_refuses_when_the_file_changed_since_the_preview() {
    let w = world();
    let dir = make(&w, "docx", ORIGINAL);
    let p = preview(&dir, &kw(&["acme memo"]), &w.store).unwrap();
    let edited = format!("{ORIGINAL}Added by hand.\n");
    fs::write(dir.join("SKILL.md"), &edited).unwrap();
    let err = apply(&dir, &kw(&["acme memo"]), &p.base_hash, &w.store, &[]).unwrap_err();
    assert!(err.contains("changed"), "{err}");
    assert_eq!(read(&dir), edited);
}

#[test]
fn apply_refuses_when_nothing_would_change() {
    let w = world();
    let dir = make(&w, "docx", ORIGINAL);
    let p = preview(&dir, &[], &w.store).unwrap();
    assert!(apply(&dir, &[], &p.base_hash, &w.store, &[]).is_err());
    assert!(!w.store.exists());
}

#[test]
fn a_skipped_file_is_never_written() {
    let w = world();
    let dir = make(&w, "plain", "# No header\nText.\n");
    let err = preview(&dir, &kw(&["x"]), &w.store).unwrap_err();
    assert!(err.contains("header"), "{err}");
    assert_eq!(read(&dir), "# No header\nText.\n");
}

#[test]
fn undo_puts_the_original_description_back_exactly() {
    let w = world();
    let dir = make(&w, "docx", ORIGINAL);
    let p = preview(&dir, &kw(&["acme memo"]), &w.store).unwrap();
    apply(&dir, &kw(&["acme memo"]), &p.base_hash, &w.store, &[]).unwrap();
    assert!(is_sharpened(&w.store, &dir));
    revert(&dir, &w.store, &[]).unwrap();
    assert_eq!(read(&dir), ORIGINAL);
    assert!(!is_sharpened(&w.store, &dir));
}

#[test]
fn undo_removes_a_description_that_sharpening_added() {
    let w = world();
    let original = "---\nname: a\n---\nDoes a thing.\n";
    let dir = make(&w, "a", original);
    let p = preview(&dir, &kw(&["thing"]), &w.store).unwrap();
    apply(&dir, &kw(&["thing"]), &p.base_hash, &w.store, &[]).unwrap();
    assert!(read(&dir).contains("description:"));
    revert(&dir, &w.store, &[]).unwrap();
    assert_eq!(read(&dir), original);
}

#[test]
fn sharpening_again_with_new_keywords_keeps_the_true_original_for_undo() {
    let w = world();
    let dir = make(&w, "docx", ORIGINAL);
    let p = preview(&dir, &kw(&["acme memo"]), &w.store).unwrap();
    apply(&dir, &kw(&["acme memo"]), &p.base_hash, &w.store, &[]).unwrap();
    let p2 = preview(&dir, &kw(&["acme memo", "board paper"]), &w.store).unwrap();
    assert_eq!(p2.current, "Edits Word documents. Use when the user mentions: acme memo.");
    assert_eq!(p2.proposed, "Edits Word documents. Use when the user mentions: acme memo, board paper.");
    let second = apply(&dir, &kw(&["acme memo", "board paper"]), &p2.base_hash, &w.store, &[]).unwrap();
    assert!(Path::new(&second.backup).is_file());
    revert(&dir, &w.store, &[]).unwrap();
    assert_eq!(read(&dir), ORIGINAL);
}

#[test]
fn every_apply_gets_its_own_backup_file() {
    let w = world();
    let dir = make(&w, "docx", ORIGINAL);
    let p = preview(&dir, &kw(&["a1"]), &w.store).unwrap();
    let one = apply(&dir, &kw(&["a1"]), &p.base_hash, &w.store, &[]).unwrap();
    let p2 = preview(&dir, &kw(&["a1", "b2"]), &w.store).unwrap();
    let two = apply(&dir, &kw(&["a1", "b2"]), &p2.base_hash, &w.store, &[]).unwrap();
    assert_ne!(one.backup, two.backup);
    assert_eq!(fs::read_to_string(&one.backup).unwrap(), ORIGINAL);
    assert!(fs::read_to_string(&two.backup).unwrap().contains("a1."));
}

#[test]
fn undo_refuses_to_overwrite_a_description_edited_since() {
    let w = world();
    let dir = make(&w, "docx", ORIGINAL);
    let p = preview(&dir, &kw(&["acme memo"]), &w.store).unwrap();
    let done = apply(&dir, &kw(&["acme memo"]), &p.base_hash, &w.store, &[]).unwrap();
    let mine = "---\nname: docx\ndescription: Written by hand.\n---\nBody\n";
    fs::write(dir.join("SKILL.md"), mine).unwrap();
    let err = revert(&dir, &w.store, &[]).unwrap_err();
    assert!(err.contains("edited"), "{err}");
    assert!(err.contains(&done.backup), "the message should say where the backup is: {err}");
    assert_eq!(read(&dir), mine);
}

#[test]
fn undo_keeps_edits_made_to_the_rest_of_the_file() {
    let w = world();
    let dir = make(&w, "docx", ORIGINAL);
    let p = preview(&dir, &kw(&["acme memo"]), &w.store).unwrap();
    apply(&dir, &kw(&["acme memo"]), &p.base_hash, &w.store, &[]).unwrap();
    let with_body_edit = format!("{}More steps.\n", read(&dir));
    fs::write(dir.join("SKILL.md"), with_body_edit).unwrap();
    revert(&dir, &w.store, &[]).unwrap();
    assert_eq!(read(&dir), format!("{ORIGINAL}More steps.\n"));
}

#[test]
fn undo_of_something_never_sharpened_is_an_error_and_changes_nothing() {
    let w = world();
    let dir = make(&w, "docx", ORIGINAL);
    assert!(revert(&dir, &w.store, &[]).is_err());
    assert_eq!(read(&dir), ORIGINAL);
}

#[test]
fn a_corrupt_store_is_reported_and_left_alone() {
    let w = world();
    let dir = make(&w, "docx", ORIGINAL);
    fs::create_dir_all(&w.store).unwrap();
    fs::write(w.store.join("sharpen.json"), "{ nope").unwrap();
    let p = preview(&dir, &kw(&["acme memo"]), &w.store).unwrap();
    let err = apply(&dir, &kw(&["acme memo"]), &p.base_hash, &w.store, &[]).unwrap_err();
    assert!(err.contains("sharpen.json"), "{err}");
    assert_eq!(read(&dir), ORIGINAL);
    assert_eq!(fs::read_to_string(w.store.join("sharpen.json")).unwrap(), "{ nope");
}

// ---- copies Ferrule made (Antigravity) ----

fn copy_of(source: &Path, w: &W, folder: &str) -> Record {
    let dest = w.skills.join("..").join("antigravity").join(folder);
    fs::create_dir_all(dest.parent().unwrap()).unwrap();
    linker::link(source, &dest, LinkMode::Copy).unwrap();
    Record { skill_id: source.to_string_lossy().into_owned(), harness_id: "antigravity".into(), dest: dest.to_string_lossy().into_owned(), mode: LinkMode::Copy }
}

#[test]
fn a_copy_that_matched_the_source_is_refreshed_so_it_does_not_drift() {
    let w = world();
    let dir = make(&w, "docx", ORIGINAL);
    let rec = copy_of(&dir, &w, "docx");
    let p = preview(&dir, &kw(&["acme memo"]), &w.store).unwrap();
    let done = apply(&dir, &kw(&["acme memo"]), &p.base_hash, &w.store, std::slice::from_ref(&rec)).unwrap();
    assert_eq!(done.refreshed, vec![rec.dest.clone()]);
    assert!(linker::verify(&dir, Path::new(&rec.dest), LinkMode::Copy).is_ok());
    assert!(read(Path::new(&rec.dest)).contains("acme memo"));
}

#[test]
fn a_copy_with_edits_of_its_own_is_left_alone_and_reported() {
    let w = world();
    let dir = make(&w, "docx", ORIGINAL);
    let rec = copy_of(&dir, &w, "docx");
    fs::write(Path::new(&rec.dest).join("SKILL.md"), "mine\n").unwrap();
    let p = preview(&dir, &kw(&["acme memo"]), &w.store).unwrap();
    let done = apply(&dir, &kw(&["acme memo"]), &p.base_hash, &w.store, std::slice::from_ref(&rec)).unwrap();
    assert!(done.refreshed.is_empty());
    assert_eq!(done.skipped_copies, vec![rec.dest.clone()]);
    assert_eq!(read(Path::new(&rec.dest)), "mine\n");
}

#[test]
fn undo_refreshes_copies_too() {
    let w = world();
    let dir = make(&w, "docx", ORIGINAL);
    let rec = copy_of(&dir, &w, "docx");
    let p = preview(&dir, &kw(&["acme memo"]), &w.store).unwrap();
    apply(&dir, &kw(&["acme memo"]), &p.base_hash, &w.store, std::slice::from_ref(&rec)).unwrap();
    let undone = revert(&dir, &w.store, std::slice::from_ref(&rec)).unwrap();
    assert_eq!(undone.refreshed, vec![rec.dest.clone()]);
    assert_eq!(read(Path::new(&rec.dest)), ORIGINAL);
}

#[test]
fn links_and_other_skills_records_are_ignored() {
    let w = world();
    let dir = make(&w, "docx", ORIGINAL);
    let other = make(&w, "other", ORIGINAL);
    let mut link_rec = copy_of(&dir, &w, "docx");
    link_rec.mode = LinkMode::Junction;
    let other_rec = copy_of(&other, &w, "other");
    let p = preview(&dir, &kw(&["acme memo"]), &w.store).unwrap();
    let done = apply(&dir, &kw(&["acme memo"]), &p.base_hash, &w.store, &[link_rec, other_rec.clone()]).unwrap();
    assert!(done.refreshed.is_empty() && done.skipped_copies.is_empty());
    assert_eq!(read(Path::new(&other_rec.dest)), ORIGINAL);
}

// ---- the list on screen ----

use crate::harness::registry;
use crate::library::Deployment;
use crate::matcher::Triggers;
use crate::scanner::LinkKind;
use std::collections::BTreeMap;

fn listed(id: &str, name: &str, deployments: &[(&str, bool)]) -> Skill {
    Skill {
        id: id.into(),
        name: name.into(),
        description: format!("about {name}"),
        content_hash: "h".into(),
        deployments: deployments
            .iter()
            .map(|(h, legacy)| Deployment { harness_id: h.to_string(), path: format!("P/{h}/{name}"), kind: LinkKind::Folder, legacy: *legacy })
            .collect(),
    }
}

fn rules(entries: &[(&str, &[&str], bool)]) -> BTreeMap<String, Triggers> {
    entries
        .iter()
        .map(|(n, k, muted)| (n.to_string(), Triggers { keywords: kw(k), muted: *muted, ..Triggers::default() }))
        .collect()
}

#[test]
fn only_skills_a_description_matching_harness_has_are_listed() {
    let w = world();
    let defs = registry(Path::new("H"));
    let skills = vec![
        listed("S/claude-only", "claude-only", &[("claude-code", false)]),
        listed("S/codex", "codex-skill", &[("codex", false)]),
        listed("S/shared", "shared-skill", &[("agents", false), ("claude-code", false)]),
        listed("S/ag", "ag-skill", &[("antigravity", false)]),
        listed("S/old", "old-skill", &[("antigravity", true)]),
        listed("S/oc", "oc-skill", &[("opencode", false)]),
    ];
    let items = list(&skills, &defs, &BTreeMap::new(), &w.store);
    let names: Vec<_> = items.iter().map(|i| i.name.as_str()).collect();
    assert_eq!(names, vec!["codex-skill", "shared-skill", "ag-skill"]);
}

#[test]
fn a_listed_skill_says_who_matches_it_and_who_else_shares_the_file() {
    let w = world();
    let defs = registry(Path::new("H"));
    let skills = vec![listed("S/shared", "shared-skill", &[("agents", false), ("claude-code", false), ("codex", false)])];
    let i = &list(&skills, &defs, &BTreeMap::new(), &w.store)[0];
    assert_eq!(i.matched_by, vec!["Shared (.agents)", "Codex"]);
    assert_eq!(i.used_by, vec!["Shared (.agents)", "Claude Code", "Codex"]);
}

#[test]
fn keywords_are_counted_by_lowercase_name_and_a_muted_skill_is_flagged() {
    let w = world();
    let defs = registry(Path::new("H"));
    let skills = vec![listed("S/a", "Docx", &[("codex", false)]), listed("S/b", "quiet", &[("codex", false)]), listed("S/c", "bare", &[("codex", false)])];
    let triggers = rules(&[("docx", &["acme memo", "board paper"], false), ("quiet", &["x1"], true)]);
    let items = list(&skills, &defs, &triggers, &w.store);
    assert_eq!((items[0].keywords, items[0].muted), (2, false));
    assert_eq!((items[1].keywords, items[1].muted), (1, true));
    assert_eq!((items[2].keywords, items[2].muted), (0, false));
}

#[test]
fn keywords_for_a_muted_skill_are_none() {
    let triggers = rules(&[("docx", &["acme memo"], false), ("quiet", &["x1"], true)]);
    assert_eq!(keywords_for(&triggers, "DOCX"), kw(&["acme memo"]));
    assert!(keywords_for(&triggers, "quiet").is_empty());
    assert!(keywords_for(&triggers, "nobody").is_empty());
}

#[test]
fn the_state_follows_the_file() {
    let w = world();
    let defs = registry(Path::new("H"));
    let dir = make(&w, "docx", ORIGINAL);
    let id = dir.to_string_lossy().into_owned();
    let skills = vec![listed(&id, "docx", &[("codex", false)])];
    let st = |w: &W| list(&skills, &defs, &BTreeMap::new(), &w.store)[0].state;
    assert_eq!(st(&w), State::Plain);
    let p = preview(&dir, &kw(&["acme memo"]), &w.store).unwrap();
    apply(&dir, &kw(&["acme memo"]), &p.base_hash, &w.store, &[]).unwrap();
    assert_eq!(st(&w), State::Sharpened);
    fs::write(dir.join("SKILL.md"), "---\nname: docx\ndescription: mine\n---\n").unwrap();
    assert_eq!(st(&w), State::Edited);
}

#[test]
fn an_id_must_be_one_of_the_listed_skills() {
    let w = world();
    let defs = registry(Path::new("H"));
    let skills = vec![listed("C:\\Skills\\Docx", "docx", &[("codex", false)])];
    let items = list(&skills, &defs, &BTreeMap::new(), &w.store);
    assert_eq!(find(&items, "c:/skills/docx/").unwrap().name, "docx");
    let err = find(&items, "C:\\Windows\\System32").unwrap_err();
    assert!(err.contains("not a skill"), "{err}");
}
