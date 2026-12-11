---
name: ferrule
description: Use when the user asks which agent skills are installed on their Windows PC, wants a skill turned on or off in Claude Code, Codex, OpenCode, Gemini CLI, GitHub Copilot, Cursor or another harness, wants to install a skill from GitHub, a folder or a .zip, or asks about duplicate or broken skill links, and Ferrule is installed.
---

# Ferrule

Ferrule manages the skill folders of every AI agent on a Windows PC. Its command line, `ferrule-cli.exe`, reads and changes those folders with the same safety checks as the Ferrule app. Use it for every skill change instead of copying, linking or deleting folders yourself.

## Find the command

The installer puts it next to the app:

```powershell
& "$env:LOCALAPPDATA\Ferrule\ferrule-cli.exe" --version
```

If that file is missing, Ferrule is not installed, or the installed version has no command line yet. Tell the user; don't install it yourself. In the examples below, `ferrule-cli` stands for that full path.

## Read first

Read the current state with `--json` before you change anything. Every reply has `"schema": 1`.

```text
ferrule-cli scan --json                     # harnesses: id, name, detected, skillsDir, linkMode, skillCount
ferrule-cli list --json                     # skills: id, name, description, harnesses, legacy, duplicate
ferrule-cli list --harness claude-code --json
ferrule-cli doctor --json                   # ok, drift, duplicates, problems
```

Harness ids come from `scan`, such as `claude-code`, `codex`, `opencode`, `gemini-cli` and `github-copilot`. `"detected": false` means the harness's skills folder does not exist yet. Ferrule creates that folder when the tool itself is installed, and refuses when it is not; the dry run tells you which.

## Change something

Each change is two runs. Run it with `--dry-run`, show the user what it would do, and run it again without `--dry-run` only after the user agrees.

```text
ferrule-cli enable pdf --harness claude-code --dry-run --json
ferrule-cli enable pdf --harness claude-code --json
ferrule-cli disable pdf --harness codex --dry-run --json
ferrule-cli install owner/repo --skill skills/pdf --harness claude-code --harness codex --dry-run --json
ferrule-cli install C:\Downloads\pdf-skill.zip --harness claude-code --dry-run
ferrule-cli install "C:\Downloads\table-tidy" --harness claude-code --dry-run --json
```

- `enable` links the skill into one harness, or copies it when that harness needs real copies. Running it again on a skill that is already on changes nothing.
- `disable` removes the skill from one harness and keeps the skill itself. Ferrule refuses when the harness folder holds the only copy.
- `install` copies a skill into the shared folder and turns it on in every `--harness` you name. The source can be a GitHub link, `owner/repo`, a folder, or a `.zip` or `.skill` file. When the source holds several skills, the dry run lists them; pick one with `--skill <subpath>`. Use `--as <folder>` when the name is already taken by a different skill. A folder or archive that holds one skill needs no `--skill`. Put a path in quotes when it has spaces.

The `install` dry run returns `skills`, each with a `status`: `fresh` (not in the shared folder yet), `installed` (the same skill is already there) or `conflict` (a different skill has that folder name, so use `--as`). It also returns `harnessChecks`, one `{harnessId, ok, error}` per `--harness`. Any `ok: false` means the real install would leave the skill off in that harness, and the dry run exits 1. When that happens, tell the user which harness and its `error`, and ask whether to install for the other harnesses only. If the error says the tool is not installed, the user can install that tool and open it once, and you can then run `enable` for it.

The real `install` returns `skillId` (the skill's folder in the shared folder), `name`, `alreadyInstalled` and `harnesses`, one `{harnessId, ok, error}` each. To confirm the result, run `ferrule-cli list --json` and check the skill's `harnesses`. For later `enable` or `disable` runs, use the skill's `name`; use `skillId` only when two skills share that name.

Name a skill the way `list` shows it. When two skills share that name, Ferrule exits 2 and prints each one's full path; run the command again with the path of the one the user means.

## Exit codes

| Code | Meaning | What to do |
| --- | --- | --- |
| 0 | Done, nothing wrong | Report the result |
| 1 | `doctor` found something, or `install` (or its dry run) could not turn the skill on in every harness | Show the user the details from the JSON |
| 2 | The command line was wrong, or a skill name matched several skills | Read stderr and fix the command |
| 3 | Ferrule could not run, for example a broken settings file | Show the user stderr; don't edit Ferrule's files |
| 4 | The change was refused or failed | Show the user stderr. Don't work around it by editing folders by hand |

## Common mistakes

- Copying a skill folder into `~/.claude/skills` or another harness folder by hand. Ferrule then has no record of it, and `doctor` can't check it. Use `install` or `enable`.
- Skipping the dry run because the change looks small. The dry run is where Ferrule reports a name clash, a missing harness or an only copy.
- Treating exit 1 from `doctor` as a failure of the command. It ran fine and found something to report.
