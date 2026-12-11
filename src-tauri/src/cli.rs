//! The `ferrule-cli` command: Ferrule's library from a terminal or another agent.
//! scan, list and doctor only read. enable, disable and install write through the same code and
//! checks as the app, and each takes `--dry-run` to run those checks and report without writing.
//! The JSON shapes carry `"schema": 1` and are a contract: add fields, never rename or remove
//! them without bumping the schema.

use crate::harness::{HarnessDef, LinkMode};
use crate::scan::{scan_defs, ScanResult};
use crate::settings::Settings;
use crate::{drift, harness, installer, ledger, manage, scanner, settings, sources};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub const EXIT_OK: i32 = 0;
pub const EXIT_ISSUES: i32 = 1;
pub const EXIT_USAGE: i32 = 2;
pub const EXIT_FAILED: i32 = 3;
pub const EXIT_REFUSED: i32 = 4;

const SCHEMA: u32 = 1;

const USAGE: &str = "Usage: ferrule-cli <command> [options]

Commands:
  scan                 the harnesses Ferrule knows, whether each is on this PC, and its skill count
  list                 every skill and the harnesses it is on
  list --harness <id>  only the skills on one harness
  doctor               broken or out-of-date deployments, duplicate skills, unreadable folders

  enable <skill> --harness <id>
                       turn a skill on in one harness (a link, or a copy if the harness needs one)
  disable <skill> --harness <id>
                       turn a skill off in one harness. The skill itself is kept
  install <source> --harness <id> [--harness <id>...] [--skill <subpath>] [--as <folder>]
                       copy a skill into the shared folder and turn it on in each harness.
                       <source> is a GitHub link, owner/repo, a folder, or a .zip or .skill file

  <skill> is a skill name from `list`, or the full path of its folder when two skills share a name.

Options:
  --json               print JSON (\"schema\": 1) instead of text
  --dry-run            for enable, disable and install: run every check, say what would
                       change, and change nothing
  --help               print this text
  --version            print the version

scan, list and doctor never change a file.

Exit codes:
  0  done, nothing wrong
  1  doctor found something to fix, or install (or its dry run) could not turn the skill on
     in every harness
  2  the command line was wrong
  3  Ferrule could not run (for example, its settings file is not valid JSON)
  4  the change was refused or failed. The message says why, and what if anything changed";

/// The files a command reads. Tests point these into a temp folder.
pub struct Context {
    pub home: PathBuf,
    pub settings: PathBuf,
    pub ledger: PathBuf,
    pub sources: PathBuf,
}

impl Context {
    /// The real app files for this home: `%APPDATA%\Ferrule\settings.json` and `deployments.json`.
    pub fn for_home(home: &Path) -> Self {
        Context {
            home: home.to_path_buf(),
            settings: settings::default_path(home),
            ledger: ledger::default_path(home),
            sources: sources::default_path(home),
        }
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
    fn refused(message: String) -> Self {
        Outcome { code: EXIT_REFUSED, stdout: String::new(), stderr: format!("{message}\n") }
    }
}

enum Command {
    Scan,
    List { harness: Option<String> },
    Doctor,
    Enable { skill: String, harness: String },
    Disable { skill: String, harness: String },
    Install { source: String, harnesses: Vec<String>, subpath: Option<String>, folder: Option<String> },
}

struct Parsed {
    command: Command,
    json: bool,
    dry_run: bool,
}

fn parse(args: &[String]) -> Result<Parsed, Outcome> {
    let Some(first) = args.first() else { return Err(Outcome::usage("No command given.")) };
    let cmd = first.as_str();
    let writes = matches!(cmd, "enable" | "disable" | "install");
    let (mut json, mut dry_run) = (false, false);
    let (mut harnesses, mut positional) = (Vec::new(), Vec::new());
    let (mut subpath, mut folder) = (None, None);
    let mut rest = args[1..].iter();
    while let Some(arg) = rest.next() {
        let mut value = |flag: &str, what: &str| match rest.next() {
            Some(v) if !v.starts_with("--") => Ok(v.clone()),
            _ => Err(Outcome::usage(&format!("{flag} needs {what}."))),
        };
        match arg.as_str() {
            "--json" => json = true,
            "--dry-run" if writes => dry_run = true,
            "--harness" if cmd == "list" || writes => harnesses.push(value("--harness", "a harness id, like claude-code")?),
            "--skill" if cmd == "install" => subpath = Some(value("--skill", "the skill's folder inside the source")?),
            "--as" if cmd == "install" => folder = Some(value("--as", "a folder name")?),
            other if writes && !other.starts_with("--") => positional.push(other.to_string()),
            other => return Err(Outcome::usage(&format!("Unknown option for {cmd}: {other}"))),
        }
    }
    let one_harness = |h: &[String]| match h {
        [one] => Ok(one.clone()),
        [] => Err(Outcome::usage(&format!("{cmd} needs --harness <id>."))),
        _ => Err(Outcome::usage(&format!("{cmd} takes one --harness at a time."))),
    };
    let one_positional = |what: &str| match positional.as_slice() {
        [one] => Ok(one.clone()),
        [] => Err(Outcome::usage(&format!("{cmd} needs {what}."))),
        _ => Err(Outcome::usage(&format!("{cmd} takes one {what}. Put a path with spaces in quotes."))),
    };
    let command = match cmd {
        "scan" => Command::Scan,
        "list" if harnesses.len() > 1 => return Err(Outcome::usage("list takes one --harness at a time.")),
        "list" => Command::List { harness: harnesses.pop() },
        "doctor" => Command::Doctor,
        "enable" => Command::Enable { skill: one_positional("a skill")?, harness: one_harness(&harnesses)? },
        "disable" => Command::Disable { skill: one_positional("a skill")?, harness: one_harness(&harnesses)? },
        "install" => {
            let source = one_positional("a source")?;
            if harnesses.is_empty() {
                return Err(Outcome::usage("install needs at least one --harness <id>, or the skill would show up nowhere."));
            }
            Command::Install { source, harnesses, subpath, folder }
        }
        other => return Err(Outcome::usage(&format!("Unknown command: {other}"))),
    };
    Ok(Parsed { command, json, dry_run })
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
    let (saved, defs) = match load(ctx) {
        Ok(d) => d,
        Err(e) => return Outcome::failed(format!("Could not read Ferrule's settings: {e}\n")),
    };
    let (json, dry) = (parsed.json, parsed.dry_run);
    match parsed.command {
        Command::Scan => scan(defs, json),
        Command::List { harness } => list(defs, harness.as_deref(), json),
        Command::Doctor => doctor(defs, ctx, json),
        Command::Enable { skill, harness } => enable(&defs, &saved, ctx, &skill, &harness, dry, json),
        Command::Disable { skill, harness } => disable(&defs, &saved, ctx, &skill, &harness, dry, json),
        Command::Install { source, harnesses, subpath, folder } => {
            let req = installer::InstallRequest { input: source, subpath, folder_name: folder, harness_ids: harnesses };
            install(&defs, &saved, ctx, req, dry, json)
        }
    }
}

fn load(ctx: &Context) -> Result<(Settings, Vec<HarnessDef>), String> {
    let saved = settings::load(&ctx.settings, &ctx.home)?;
    let defs = harness::apply_settings(harness::registry(&ctx.home), &saved);
    Ok((saved, defs))
}

fn print(value: Value) -> String {
    format!("{}\n", serde_json::to_string_pretty(&value).expect("JSON values always serialize"))
}

fn scan(defs: Vec<HarnessDef>, as_json: bool) -> Outcome {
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

fn list(defs: Vec<HarnessDef>, only: Option<&str>, as_json: bool) -> Outcome {
    if let Some(id) = only
        && let Err(out) = known_harness(&defs, id)
    {
        return out;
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

fn doctor(defs: Vec<HarnessDef>, ctx: &Context, as_json: bool) -> Outcome {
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

fn known_harness<'a>(defs: &'a [HarnessDef], id: &str) -> Result<&'a HarnessDef, Outcome> {
    defs.iter().find(|d| d.id == id).ok_or_else(|| {
        let known: Vec<&str> = defs.iter().map(|d| d.id.as_str()).collect();
        Outcome::usage(&format!("Unknown harness: {id}. Known: {}", known.join(", ")))
    })
}

fn mode_word(mode: LinkMode) -> &'static str {
    match mode {
        LinkMode::Junction => "junction",
        LinkMode::Symlink => "symlink",
        LinkMode::Copy => "copy",
    }
}

/// A skill the user named: its real folder and its name.
struct Named {
    path: PathBuf,
    name: String,
}

/// Finds a skill by full folder path, or by name among every harness folder and the shared folder.
fn resolve_skill(arg: &str, defs: &[HarnessDef], saved: &Settings) -> Result<Named, Outcome> {
    let given = Path::new(arg);
    if given.is_absolute() {
        let real = std::fs::canonicalize(given)
            .map(scanner::strip_verbatim)
            .map_err(|_| Outcome::usage(&format!("No skill folder at {arg}.")))?;
        if !real.join("SKILL.md").is_file() {
            return Err(Outcome::usage(&format!("{arg} has no SKILL.md, so it is not a skill folder.")));
        }
        let name = real.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        return Ok(Named { path: real, name });
    }
    let mut found: Vec<Named> = Vec::new();
    let mut add = |path: PathBuf, name: &str| {
        if name == arg && !found.iter().any(|f| f.path == path) {
            found.push(Named { path, name: name.to_string() });
        }
    };
    for s in scan_defs(defs.to_vec()).skills {
        add(PathBuf::from(&s.id), &s.name);
    }
    if let Ok(shared) = scanner::scan_dir(Path::new(&saved.shared_dir)) {
        for e in shared.entries {
            add(e.real_path, &e.name);
        }
    }
    match found.len() {
        1 => Ok(found.remove(0)),
        0 => Err(Outcome::usage(&format!("No skill named {arg}. Run `ferrule-cli list` to see the names."))),
        _ => {
            let paths: Vec<String> = found.iter().map(|f| format!("  {}", f.path.display())).collect();
            Err(Outcome::usage(&format!(
                "{} skills are named {arg}. Give the full path of the one you mean:\n{}",
                found.len(),
                paths.join("\n")
            )))
        }
    }
}

fn enable(defs: &[HarnessDef], saved: &Settings, ctx: &Context, skill: &str, harness_id: &str, dry: bool, as_json: bool) -> Outcome {
    let def = match known_harness(defs, harness_id) {
        Ok(d) => d,
        Err(out) => return out,
    };
    let named = match resolve_skill(skill, defs, saved) {
        Ok(n) => n,
        Err(out) => return out,
    };
    let plan = match manage::plan_enable(defs, &named.path, harness_id) {
        Ok(p) => p,
        Err(e) => return Outcome::refused(e),
    };
    let mode = if dry || plan.already_on {
        plan.mode
    } else {
        match manage::enable_recorded(defs, &named.path, harness_id, &ctx.ledger) {
            Ok(m) => m,
            Err(e) => return Outcome::refused(e),
        }
    };
    if as_json {
        return Outcome::ok(print(json!({
            "schema": SCHEMA,
            "dryRun": dry,
            "skill": { "id": named.path.to_string_lossy(), "name": named.name },
            "harnessId": harness_id,
            "dest": plan.dest.to_string_lossy(),
            "mode": mode,
            "alreadyOn": plan.already_on,
        })));
    }
    let (name, harness, dest) = (&named.name, &def.display_name, plan.dest.display());
    Outcome::ok(match (plan.already_on, dry) {
        (true, _) => format!("{name} is already on in {harness}: {dest}\n"),
        (false, true) => format!("Would turn on {name} in {harness} as a {}: {dest}\n", mode_word(mode)),
        (false, false) => format!("Turned on {name} in {harness} as a {}: {dest}\n", mode_word(mode)),
    })
}

fn disable(defs: &[HarnessDef], saved: &Settings, ctx: &Context, skill: &str, harness_id: &str, dry: bool, as_json: bool) -> Outcome {
    let def = match known_harness(defs, harness_id) {
        Ok(d) => d,
        Err(out) => return out,
    };
    let named = match resolve_skill(skill, defs, saved) {
        Ok(n) => n,
        Err(out) => return out,
    };
    let victims = match manage::plan_disable(defs, &named.path, harness_id) {
        Ok(v) => v,
        Err(e) => return Outcome::refused(e),
    };
    let removed = if dry {
        0
    } else {
        match manage::disable_recorded(defs, &named.path, harness_id, &ctx.ledger) {
            Ok(n) => n,
            Err(e) => return Outcome::refused(e),
        }
    };
    let paths: Vec<String> = victims.iter().map(|p| p.to_string_lossy().into_owned()).collect();
    if as_json {
        return Outcome::ok(print(json!({
            "schema": SCHEMA,
            "dryRun": dry,
            "skill": { "id": named.path.to_string_lossy(), "name": named.name },
            "harnessId": harness_id,
            "remove": paths,
            "removed": removed,
        })));
    }
    let list: Vec<String> = paths.iter().map(|p| format!("  {p}")).collect();
    let head = if dry {
        format!("Would turn off {} in {} by removing:", named.name, def.display_name)
    } else {
        format!("Turned off {} in {}. Removed:", named.name, def.display_name)
    };
    Outcome::ok(format!("{head}\n{}\nThe skill itself is kept at {}\n", list.join("\n"), named.path.display()))
}

fn install(defs: &[HarnessDef], saved: &Settings, ctx: &Context, req: installer::InstallRequest, dry: bool, as_json: bool) -> Outcome {
    for id in &req.harness_ids {
        if let Err(out) = known_harness(defs, id) {
            return out;
        }
    }
    let fetch = installer::Fetch::github();
    let shared = Path::new(&saved.shared_dir);
    if dry {
        let preview = match installer::preview(&fetch, &req.input, shared) {
            Ok(p) => p,
            Err(e) => return Outcome::refused(e),
        };
        let skills: Vec<_> = preview
            .skills
            .iter()
            .filter(|s| req.subpath.as_deref().is_none_or(|sub| s.subpath == sub))
            .collect();
        let checks: Vec<(&String, Option<String>)> =
            req.harness_ids.iter().map(|id| (id, manage::check_harness(defs, id).err())).collect();
        let code = if checks.iter().all(|(_, e)| e.is_none()) { EXIT_OK } else { EXIT_ISSUES };
        if as_json {
            let harness_checks: Vec<Value> =
                checks.iter().map(|(id, e)| json!({ "harnessId": id, "ok": e.is_none(), "error": e })).collect();
            let body = json!({
                "schema": SCHEMA,
                "dryRun": true,
                "source": preview.source,
                "skills": skills,
                "harnesses": req.harness_ids,
                "harnessChecks": harness_checks,
            });
            return Outcome { code, stdout: print(body), stderr: String::new() };
        }
        let mut out = format!("From {}:\n", preview.source);
        for s in &skills {
            let status = serde_json::to_value(s.status).ok().and_then(|v| v.as_str().map(String::from)).unwrap_or_default();
            out.push_str(&format!("  {} ({status}) {}\n", s.name, s.description));
        }
        if skills.len() > 1 && req.subpath.is_none() {
            out.push_str("More than one skill: pick one with --skill <subpath>.\n");
        }
        out.push_str(&format!("Would install into {} and turn it on in:\n", shared.display()));
        for (id, e) in &checks {
            match e {
                None => out.push_str(&format!("  {id}\n")),
                Some(e) => out.push_str(&format!("  not {id}: {e}\n")),
            }
        }
        return Outcome { code, stdout: out, stderr: String::new() };
    }
    let paths = installer::Paths { shared_dir: shared, ledger: &ctx.ledger, sources: &ctx.sources };
    let result = match installer::install(&fetch, defs, &req, &paths) {
        Ok(r) => r,
        Err(e) => return Outcome::refused(e),
    };
    let code = if result.harnesses.iter().all(|h| h.ok) { EXIT_OK } else { EXIT_ISSUES };
    if as_json {
        let body = json!({
            "schema": SCHEMA,
            "dryRun": false,
            "skillId": result.skill_id,
            "name": result.name,
            "folder": result.folder,
            "alreadyInstalled": result.already_installed,
            "harnesses": result.harnesses,
        });
        return Outcome { code, stdout: print(body), stderr: String::new() };
    }
    let mut out = if result.already_installed {
        format!("{} was already in the shared folder: {}\n", result.name, result.skill_id)
    } else {
        format!("Installed {} to {}\n", result.name, result.skill_id)
    };
    for h in &result.harnesses {
        match &h.error {
            None => out.push_str(&format!("  on in {}\n", h.harness_id)),
            Some(e) => out.push_str(&format!("  not on in {}: {e}\n", h.harness_id)),
        }
    }
    Outcome { code, stdout: out, stderr: String::new() }
}

#[cfg(test)]
#[path = "cli_tests.rs"]
mod tests;
