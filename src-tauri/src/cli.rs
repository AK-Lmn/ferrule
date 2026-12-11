//! The `ferrule-cli` command: Ferrule's library from a terminal or another agent.
//! This slice only reads. The JSON shapes carry `"schema": 1` and are a contract: add fields,
//! never rename or remove them without bumping the schema.

use crate::scan::{scan_defs, ScanResult};
use crate::{drift, harness, ledger, settings};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub const EXIT_OK: i32 = 0;
pub const EXIT_ISSUES: i32 = 1;
pub const EXIT_USAGE: i32 = 2;
pub const EXIT_FAILED: i32 = 3;

const SCHEMA: u32 = 1;

const USAGE: &str = "Usage: ferrule-cli <command> [options]

Commands:
  scan                 the harnesses Ferrule knows, whether each is on this PC, and its skill count
  list                 every skill and the harnesses it is on
  list --harness <id>  only the skills on one harness
  doctor               broken or out-of-date deployments, duplicate skills, unreadable folders

Options:
  --json               print JSON (\"schema\": 1) instead of text
  --help               print this text
  --version            print the version

These commands only read. They never change a file.

Exit codes:
  0  done, nothing wrong
  1  doctor found something to fix
  2  the command line was wrong
  3  Ferrule could not run (for example, its settings file is not valid JSON)";

/// The files a command reads. Tests point these into a temp folder.
pub struct Context {
    pub home: PathBuf,
    pub settings: PathBuf,
    pub ledger: PathBuf,
}

impl Context {
    /// The real app files for this home: `%APPDATA%\Ferrule\settings.json` and `deployments.json`.
    pub fn for_home(home: &Path) -> Self {
        Context { home: home.to_path_buf(), settings: settings::default_path(home), ledger: ledger::default_path(home) }
    }
}

pub struct Outcome {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
}

impl Outcome {
    fn ok(stdout: String) -> Self {
        Outcome { code: EXIT_OK, stdout, stderr: String::new() }
    }
    fn usage(message: &str) -> Self {
        Outcome { code: EXIT_USAGE, stdout: String::new(), stderr: format!("{message}\n\n{USAGE}") }
    }
    fn failed(message: String) -> Self {
        Outcome { code: EXIT_FAILED, stdout: String::new(), stderr: message }
    }
}

enum Command {
    Scan,
    List { harness: Option<String> },
    Doctor,
}

struct Parsed {
    command: Command,
    json: bool,
}

fn parse(args: &[String]) -> Result<Parsed, Outcome> {
    let Some(first) = args.first() else { return Err(Outcome::usage("No command given.")) };
    let mut json = false;
    let mut harness = None;
    let mut rest = args[1..].iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--json" => json = true,
            "--harness" if first == "list" => match rest.next() {
                Some(id) if !id.starts_with("--") => harness = Some(id.clone()),
                _ => return Err(Outcome::usage("--harness needs a harness id, like claude-code.")),
            },
            other => return Err(Outcome::usage(&format!("Unknown option for {first}: {other}"))),
        }
    }
    let command = match first.as_str() {
        "scan" => Command::Scan,
        "list" => Command::List { harness },
        "doctor" => Command::Doctor,
        other => return Err(Outcome::usage(&format!("Unknown command: {other}"))),
    };
    Ok(Parsed { command, json })
}

pub fn run(args: &[String], ctx: &Context) -> Outcome {
    match args.first().map(String::as_str) {
        Some("--help" | "-h" | "help") => return Outcome::ok(format!("{USAGE}\n")),
        Some("--version" | "-V") => return Outcome::ok(format!("{}\n", env!("CARGO_PKG_VERSION"))),
        _ => {}
    }
    let parsed = match parse(args) {
        Ok(p) => p,
        Err(out) => return out,
    };
    let defs = match load_defs(ctx) {
        Ok(d) => d,
        Err(e) => return Outcome::failed(format!("Could not read Ferrule's settings: {e}\n")),
    };
    match parsed.command {
        Command::Scan => scan(defs, parsed.json),
        Command::List { harness } => list(defs, harness.as_deref(), parsed.json),
        Command::Doctor => doctor(defs, ctx, parsed.json),
    }
}

fn load_defs(ctx: &Context) -> Result<Vec<harness::HarnessDef>, String> {
    let saved = settings::load(&ctx.settings, &ctx.home)?;
    Ok(harness::apply_settings(harness::registry(&ctx.home), &saved))
}

fn print(value: Value) -> String {
    format!("{}\n", serde_json::to_string_pretty(&value).expect("JSON values always serialize"))
}

fn scan(defs: Vec<harness::HarnessDef>, as_json: bool) -> Outcome {
    let r = scan_defs(defs);
    if as_json {
        let harnesses: Vec<Value> = r
            .harnesses
            .iter()
            .map(|h| {
                json!({
                    "id": h.id,
                    "name": h.display_name,
                    "detected": h.detected,
                    "skillsDir": h.skills_dir,
                    "linkMode": h.link_mode,
                    "skillCount": h.skill_count,
                    "error": h.error,
                })
            })
            .collect();
        return Outcome::ok(print(json!({ "schema": SCHEMA, "harnesses": harnesses, "problems": r.problems })));
    }
    let mut out = String::new();
    for h in &r.harnesses {
        let state = match (&h.error, h.detected) {
            (Some(e), _) => format!("error: {e}"),
            (None, true) => format!("{} skill{}", h.skill_count, if h.skill_count == 1 { "" } else { "s" }),
            (None, false) => "not on this PC".to_string(),
        };
        out.push_str(&format!("{:<20} {:<16} {}\n", h.display_name, h.id, state));
    }
    Outcome::ok(out)
}

fn is_duplicate(r: &ScanResult, skill_id: &str) -> bool {
    r.duplicates.iter().any(|g| g.skill_ids.iter().any(|id| id == skill_id))
}

/// Harness ids a skill is deployed in, live or legacy, each once and in scan order.
fn harness_ids(skill: &crate::library::Skill, legacy: bool) -> Vec<String> {
    let mut ids: Vec<String> = Vec::new();
    for d in skill.deployments.iter().filter(|d| d.legacy == legacy) {
        if !ids.contains(&d.harness_id) {
            ids.push(d.harness_id.clone());
        }
    }
    ids
}

fn list(defs: Vec<harness::HarnessDef>, only: Option<&str>, as_json: bool) -> Outcome {
    if let Some(id) = only
        && !defs.iter().any(|d| d.id == id)
    {
        let known: Vec<&str> = defs.iter().map(|d| d.id.as_str()).collect();
        return Outcome::usage(&format!("Unknown harness: {id}. Known: {}", known.join(", ")));
    }
    let r = scan_defs(defs);
    let rows: Vec<(&crate::library::Skill, Vec<String>, Vec<String>, bool)> = r
        .skills
        .iter()
        .map(|s| (s, harness_ids(s, false), harness_ids(s, true), is_duplicate(&r, &s.id)))
        .filter(|(_, live, legacy, _)| only.is_none_or(|id| live.iter().chain(legacy).any(|h| h == id)))
        .collect();
    if as_json {
        let skills: Vec<Value> = rows
            .iter()
            .map(|(s, live, legacy, dup)| {
                json!({
                    "id": s.id,
                    "name": s.name,
                    "description": s.description,
                    "harnesses": live,
                    "legacy": legacy,
                    "duplicate": dup,
                })
            })
            .collect();
        return Outcome::ok(print(json!({ "schema": SCHEMA, "skills": skills })));
    }
    let mut out = String::new();
    for (s, live, legacy, dup) in &rows {
        let mut on = if live.is_empty() { "on no harness".to_string() } else { live.join(", ") };
        if !legacy.is_empty() {
            on.push_str(&format!(" (old folder: {})", legacy.join(", ")));
        }
        if *dup {
            on.push_str(" [duplicate]");
        }
        out.push_str(&format!("{:<28} {}\n", s.name, on));
    }
    if rows.is_empty() {
        out.push_str("No skills found.\n");
    }
    Outcome::ok(out)
}

fn doctor(defs: Vec<harness::HarnessDef>, ctx: &Context, as_json: bool) -> Outcome {
    let records = match ledger::load(&ctx.ledger) {
        Ok(r) => r,
        Err(e) => return Outcome::failed(format!("Could not read Ferrule's deployment records: {e}\n")),
    };
    let found = drift::check(&records, &defs);
    let r = scan_defs(defs);
    let name_of = |id: &str| r.skills.iter().find(|s| s.id == id).map(|s| s.name.clone()).unwrap_or_default();
    let ok = found.is_empty() && r.duplicates.is_empty() && r.problems.is_empty();
    let code = if ok { EXIT_OK } else { EXIT_ISSUES };

    if as_json {
        let drift: Vec<Value> = found
            .iter()
            .map(|d| {
                json!({
                    "kind": d.kind,
                    "skillId": d.skill_id,
                    "skillName": d.skill_name,
                    "harnessId": d.harness_id,
                    "dest": d.dest,
                    "mode": d.mode,
                    "detail": d.detail,
                    "repairable": d.repairable,
                })
            })
            .collect();
        let duplicates: Vec<Value> = r
            .duplicates
            .iter()
            .map(|g| {
                let skills: Vec<Value> = g.skill_ids.iter().map(|id| json!({ "id": id, "name": name_of(id) })).collect();
                json!({ "matchedBy": g.matched_by, "skills": skills })
            })
            .collect();
        let body = json!({ "schema": SCHEMA, "ok": ok, "drift": drift, "duplicates": duplicates, "problems": r.problems });
        return Outcome { code, stdout: print(body), stderr: String::new() };
    }

    let mut out = String::new();
    if ok {
        out.push_str("Nothing to fix.\n");
    }
    for d in &found {
        out.push_str(&format!("{} in {}: {}\n  {}\n", d.skill_name, d.harness_name, d.detail, d.dest));
    }
    for g in &r.duplicates {
        let names: Vec<String> = g.skill_ids.iter().map(|id| format!("{} ({id})", name_of(id))).collect();
        out.push_str(&format!("Duplicate skill: {}\n", names.join(", ")));
    }
    for p in &r.problems {
        out.push_str(&format!("Problem: {p}\n"));
    }
    Outcome { code, stdout: out, stderr: String::new() }
}

#[cfg(test)]
#[path = "cli_tests.rs"]
mod tests;
