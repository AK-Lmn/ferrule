# Technical Design Document (TDD) — Ferrule

- **Status:** Draft, updated 2026-12-08 with the results of the five spikes (`spikes/RESULTS.md`). Plan only. No app code has been written.
- **App name:** Ferrule (chosen 2026-12-08). Package and command name: `ferrule`.
- **Owner:** Kim (AK-Lmn)
- **Related docs:** `SDD.md` (software design), `~/workspace/research_notes/skills-manager-competitor-gaps-20261207-1518/report.md` (competitor teardown)

## 1. Stack

| Layer | Choice | Why |
|---|---|---|
| Desktop shell | Tauri 2.x | Lightest real desktop app. Binary a few MB, RAM around 150-200 MB (WebView2 floor, measured). Native window, no bundled Chromium. |
| Frontend | React + TypeScript + Vite | Kim's existing stack. No new UI paradigm to learn. |
| Styling | Tailwind CSS | Matches her other projects; fast to iterate. |
| Backend | Rust (Tauri commands) | Native filesystem work: scanning, symlinks/junctions, git clone, hook setup. |
| Package manager | pnpm | Her preference for JS tooling; fast, disk-efficient. |
| Rust toolchain | Stable, edition 2021 | Tauri 2 default. No nightly features. Windows needs the Visual Studio 2022 Build Tools (C++ workload) for `link.exe`; verified 2026-12-08 (cold release build 6m15s). |
| Distribution | GitHub Releases + npm wrapper | Binaries per platform; `npm i -g` / `npx` install path. |
| CI | GitHub Actions | Builds Windows/macOS/Linux from one workflow. |

Why not the alternatives: Electron is easier (no Rust) but heavy and fails the lightest requirement. A pure Node tool opening a local web UI is simpler to ship but is a browser tab, not a real desktop window, and Kim asked for an actual app. Pure Rust UI (egui/iced) is even lighter but means learning a new UI framework.

## 2. Repository layout

```
ferrule/
  src/                    # React + TypeScript frontend
    components/           # Library, SkillCard, InstallForm, Settings
    lib/                  # Tauri invoke wrappers, types
    App.tsx
  src-tauri/              # Rust backend (Tauri 2)
    src/
      main.rs             # Tauri setup, command registration
      scanner.rs          # Folder walking, SKILL.md parsing, hashing
      linker.rs           # Symlink / junction / copy, mode conversion
      installer.rs        # Git clone, zip extract, validation
      hooks.rs            # Auto-trigger hook setup per harness
      drift.rs            # Deployment verification and repair
      settings.rs         # Settings JSON read/write
      harness.rs          # Harness registry (paths, capabilities)
    Cargo.toml
    tauri.conf.json
  packages/
    npm-wrapper/          # Thin npm package (see section 11)
      package.json
      bin/
      install.js
  .github/workflows/
    release.yml           # Matrix build + GitHub Release + npm publish
  docs/
    SDD.md
    TDD.md
```

## 3. Core types

TypeScript (frontend) and Rust (backend) share these shapes. The frontend is the source of truth for the JSON contract; Rust serializes with serde.

```ts
interface Skill {
  id: string;            // slug from name, e.g. "pdf-review"
  name: string;          // from SKILL.md frontmatter `name`
  description: string;   // from SKILL.md frontmatter `description`
  source: string | null; // GitHub URL or local path it was installed from
  contentHash: string;   // sha256 of SKILL.md, for dedupe
  sharedPath: string;    // path inside the shared folder
  installedAt: string;   // ISO date
}

interface Harness {
  id: string;            // "claude-code" | "codex" | "opencode" | ...
  displayName: string;
  skillsDir: string;     // resolved path on this PC
  detected: boolean;     // false when path was entered manually
  supportsHooks: "yes" | "best-effort" | "no";
  linkMode: "symlink" | "junction" | "copy"; // registry default; Antigravity is "copy"
  legacySkillsDirs: string[]; // folders the harness no longer reads; skills found here are flagged invisible
}

interface Deployment {
  skillId: string;
  harnessId: string;
  mode: "symlink" | "junction" | "copy";
  status: "ok" | "broken" | "invisible"; // invisible = link exists but harness reads another dir
}

interface Settings {
  sharedDir: string;              // default %USERPROFILE%/.skills
  harnessOverrides: Record<string, string>; // harness id -> custom skills dir
  defaultLinkMode: "symlink" | "junction" | "copy";
  autoTrigger: Record<string, boolean>;      // harness id -> enabled
  checkForUpdates: boolean;
}
```

## 4. Tauri commands (backend API)

The frontend calls these with `invoke()`. All filesystem work happens here, never in the frontend.

| Command | Input | Output | Notes |
|---|---|---|---|
| `scan_harnesses` | none | `ScanResult` (skills, harnesses, duplicates) | Walks every known skills dir. |
| `get_settings` | none | `Settings` | Creates defaults on first run. |
| `save_settings` | `Settings` | `void` | Validates paths before writing. |
| `install_skill` | `{ url, targetHarnesses }` | `Skill` | Clone/extract into shared dir, then link out. |
| `link_skill` | `{ skillId, harnessId, mode }` | `Deployment` | Creates symlink/junction/copy. |
| `unlink_skill` | `{ skillId, harnessId }` | `void` | Removes deployment, keeps shared copy. |
| `set_link_mode` | `{ skillId, harnessId, mode }` | `Deployment` | One-click conversion between modes. |
| `resolve_duplicates` | `{ keepSkillId, dropSkillIds }` | `void` | Keeps one copy, re-links the rest to it. |
| `setup_hooks` | `{ harnessId, enabled }` | `void` | Writes/removes auto-trigger hook config. |
| `check_drift` | none | `Deployment[]` with status | Verifies every deployment resolves. |
| `repair_drift` | `{ deploymentId }` | `Deployment` | Re-links to the harness's current dir. |
| `check_for_updates` | none | `{ version, url } \| null` | Reads latest GitHub Release. |

## 5. Discovery algorithm

1. Build the harness list from the registry (section 6) plus any custom paths in settings.
2. For each harness, check its skills dir exists. Missing dirs are reported as "not detected", not as errors.
3. Walk each dir one level deep. Every subdirectory containing a `SKILL.md` is a skill.
4. Parse `SKILL.md` frontmatter for `name` and `description`. If frontmatter is missing, fall back to the folder name and the first non-heading line.
5. Hash `SKILL.md` with sha256 for dedupe.
6. Record whether the entry is a real folder, a symlink, or a junction, and where it points. This is how the app knows a skill is already linked to the shared folder. Follow links when walking: on the author's PC `~/.agents/skills` and dozens of entries in the Claude and OpenCode folders are junctions into a plugin store and into `OneDrive\Documents\GitHub\memory\skills`. A link into an existing store is adopted, not reported as a duplicate.
7. Also walk each harness's `legacySkillsDirs` and mark what is found there as legacy and invisible (11 skills sit in the old Antigravity folder today).
8. Merge across harnesses into one skill list, grouped by dedupe key (section 7).

Scan must be fast: one shallow walk per harness, no file reads beyond `SKILL.md`, no network. Target under 1 second for a typical library.

## 6. Harness registry

Each harness entry carries: id, display name, default skills dir (Windows, macOS, Linux), hook support, and notes. Defaults were verified on Kim's PC by the 2026-12-08 spikes. Method: put a uniquely named test skill in the folder and ask the harness (or its rendered prompt) whether it sees it.

| Harness | Windows skills dir | Default link mode | Hooks |
|---|---|---|---|
| Claude Code | `%USERPROFILE%\.claude\skills` | symlink, junction fallback | Yes (UserPromptSubmit, validated by spike 3) |
| Codex | `%USERPROFILE%\.codex\skills`; also reads `%USERPROFILE%\.agents\skills` | symlink, junction fallback | Best-effort (no public hook system known) |
| OpenCode | `%USERPROFILE%\.config\opencode\skills` | symlink, junction fallback | Yes (plugin/hook system) |
| Antigravity | `%USERPROFILE%\.gemini\config\skills`. Legacy, not read any more: `%USERPROFILE%\.gemini\antigravity\skills` | **copy** (ignores junctions; project level ignores symlinks too) | Best-effort |
| Paseo | No global dir. Project-level `.agents\skills` (`.claude\skills` only via the Claude provider) | copy when its Antigravity provider is used, otherwise symlink | Best-effort |
| Shared `.agents` | `%USERPROFILE%\.agents\skills` (on Kim's PC already a junction into the agent-skills plugin store) | symlink, junction fallback | n/a |
| Custom | User-entered path | probe capability, then pick | Best-effort |

The registry is data, not code: adding a harness is a new registry entry, not a release. Custom tools can be added by pointing at any folder.

## 7. Dedupe rules

Two installed copies are the same skill when any of these match:

1. **Same content hash.** Byte-identical `SKILL.md` files. Strongest signal.
2. **Same name.** Frontmatter `name` matches (case-insensitive, trimmed). Weaker, because two different skills can share a name; the UI shows both and lets the user decide.
3. **Same source.** Same GitHub repo and subpath recorded at install time.

Resolution: the user picks the copy to keep. The app moves it into the shared folder (if it is not there already) and replaces every other copy with a link to it, in each harness's configured mode. Nothing is deleted until the replacement link is verified.

## 8. Linking strategy

- **Symlink (default where allowed).** One shared copy, every harness points at it. Editing the shared copy updates all harnesses. On Windows, creating symlinks needs Developer Mode enabled or admin rights. The app detects this on first run and tells the user plainly.
- **Junction (Windows fallback).** Directory junctions do not need Developer Mode or admin. They only work for directories on local drives, which covers skills folders. This is the default on Windows when symlinks are unavailable.
- **Copy (last resort, and the default for Antigravity).** A plain copy per harness. Simple and always works, but copies drift apart on update. The app re-copies on skill update so copies do not go stale silently, and drift detection compares content hashes. Spike 4: Antigravity's CLI does not see junctions at all, and via Paseo's Antigravity provider it sees neither junctions nor symlinks at project level, only real copies. Codex and OpenCode see all three modes.
- **Capability probing.** Do not assume one mode per OS. Developer Mode is on on Kim's PC and symlinks work unelevated; with it off, a symlink created without `SYMBOLIC_LINK_FLAG_ALLOW_UNPRIVILEGED_CREATE` fails with error 1314, so fall back to a junction. Removing a link with `rmdir` leaves the target intact, so unlink is safe.
- **Per-tool and per-workspace override.** Each harness and each project workspace can override the default mode. Switching modes converts existing deployments in place: remove old link, create new one, verify.
- **Verification after every link operation.** Read back the link target and confirm the harness dir contains a readable `SKILL.md` through it. A failed verification is reported, never silently ignored.

## 9. Install flow

1. User pastes a link. The app parses it: full GitHub repo URL, repo URL with `/tree/<branch>/<subpath>`, `owner/repo@skill` slug, local folder path, or `.zip` / `.skill` file.
2. For GitHub: shallow clone (`--depth 1`) of the repo, or sparse checkout when a subpath is given. For zip: extract to a temp dir. For local folder: copy.
3. Validate: a `SKILL.md` exists at the skill root. If not, fail with a plain message and leave nothing half-installed.
4. Preserve auxiliary files. Anything next to the skill (for example `tools/`, scripts, reference files) is copied with it. Dropping them breaks skills; the competitor has an open issue on exactly this.
5. Copy into the shared folder under the skill's name. On name collision with a different skill, prompt for a rename.
6. Link into each target harness in its configured mode, verifying each link.
7. Record the source URL, install date, and content hash on the skill.

No code from a skill is executed at any point during install or scan. Skills are markdown plus files, and the app only reads and copies them.

## 10. Auto-trigger design

### Claude Code
Write a UserPromptSubmit hook into the user's Claude Code settings (`~/.claude/settings.json`, merged, never overwritten wholesale). The hook runs a small matcher script shipped with the app: it scores the prompt against each enabled skill's trigger rules (keywords, regex, file patterns from the skill's frontmatter or a per-skill triggers file) and injects matching skills into the prompt context. Strong matches load automatically; weak matches are suggested in the response.

### Validation (spike 3, 2026-12-08)
A project-level `UserPromptSubmit` hook ran a matcher script that read the prompt from stdin JSON, matched keyword triggers from the skill frontmatter, and printed `{"hookSpecificOutput":{"hookEventName":"UserPromptSubmit","additionalContext":"<SKILL.md text>"}}`. With a matching prompt the model quoted a word that exists only in the skill body; with a control prompt it did not. The prototype was Node; the shipped matcher stays a Rust binary. Test with `claude -p ... --setting-sources project` so the user's own hooks do not interfere. Note: the npm `claude` shim on Kim's PC is broken (missing native package); use the bundled binary.

### OpenCode
Use OpenCode's plugin/hook system to register the same matcher on its prompt event. Same scoring, same behavior.

### Other harnesses (Codex, Antigravity, Paseo)
No public hook system is known. The app cannot force auto-trigger there. Instead it sharpens each skill's `description` field (the text harnesses match prompts against) and reports per-harness status honestly in the UI: "auto-trigger supported" vs "relies on native matching".

### Matcher rules
- Per-skill triggers are editable in the app: keywords, regex, file globs.
- A skill with no triggers falls back to description matching.
- The matcher never modifies the user's prompt text; it only adds skill context.
- A third-party DeepSeek plugin proves the mechanism works; the design follows the same pattern (match every turn, load strong matches, suggest weak ones).

## 11. npm wrapper package

Published as `ferrule` on npm. It contains no app code, only:

- `package.json` with a `bin` entry pointing at a tiny launcher script.
- `install.js` (runs on install): detects OS and architecture, downloads the matching binary from the matching GitHub Release, verifies its checksum, and places it in the package folder.
- `bin/ferrule` launcher: runs the downloaded binary.

Install paths this enables: `npm i -g ferrule`, `pnpm add -g ferrule`, one-shot `npx ferrule`, `pnpm dlx ferrule`. Users without Node download the `.exe` / `.msi` directly from GitHub Releases. The wrapper must stay tiny: download, verify, launch, nothing else.

## 12. Release pipeline (GitHub Actions)

- One workflow, matrix build: Windows x64, macOS arm64 + x64, Linux x64.
- Tauri builds the native binary per platform; the workflow uploads them to a GitHub Release.
- Windows artifacts: the NSIS `-setup.exe` is the primary installer (per-user, no admin, clean uninstall, tested). The `.msi` is published too, but its uninstall failed without elevation in testing (error 1603), so document that.
- Measured with a hello-world app: exe 4.41 MB, MSI 2.11 MB, NSIS 1.44 MB, window visible in 0.28 s, about 170 MB private memory with WebView2.
- The npm wrapper is published on version tags only, after the binaries exist, so `npm i -g` never points at a missing binary.
- Release order is Windows-first. macOS notarization is fragile: the competitor is currently stalled 25 days on an Apple Developer account problem, so macOS signing must never block a Windows release. If macOS signing fails, ship Windows and Linux and retry macOS separately.
- Versioning: semver. v0.1, v0.2, v0.3, then v1.0 per the SDD milestones.

## 13. Testing

- **Unit (Rust):** scanner parsing (frontmatter present/absent), hash dedupe, link-mode conversion, hook config merge. Run with `cargo test`.
- **Unit (frontend):** duplicate grouping, filter/search, settings form validation. Run with Vitest.
- **Integration:** temp-directory harness fixtures. Create fake skills folders for each harness, run scan/install/link/unlink, assert on-disk results. No real harness installs needed.
- **Manual QA (Windows 11, Kim's PC):** real Claude Code, Codex, OpenCode, Antigravity folders; Developer Mode off (junction path) and on (symlink path); install from a real GitHub skill link; toggle per harness; verify the harness actually sees the skill.
- **No end-to-end browser tests in v1.** The UI is a Tauri webview; manual QA plus unit/integration coverage is the right weight for a solo project.

## 14. Open questions and decisions needed

1. **App name.** Resolved 2026-12-08: Ferrule. The `ferrule` npm name was free when checked; it is not reserved until the first publish, so check again before publishing. Domains and trademarks were not checked.
2. **Tetracode vs T3 Code.** Resolved 2026-12-08: dropped. T3 Code is no longer installed (its data folders remain, the app binary is gone) and nothing called Tetracode exists on the PC.
3. **Paseo skills path.** Resolved: no global path exists. Paseo reads project-level `.agents/skills` and inherits its provider agents' folders.
4. **T3 Code skills path.** Dropped with question 2.
5. **Shared folder default.** Proposed `%USERPROFILE%\.skills`. Confirm or change.
6. **Hook script runtime.** The Claude Code UserPromptSubmit hook needs a small matcher script. Options: a Rust binary shipped with the app, or a Node script (needs Node on the user's PC). Prefer the Rust binary so no Node dependency is added at runtime.
7. **Update checks.** On by default or off by default? Default proposed on, with a settings toggle.
8. **WSL support.** Real WSL support is a differentiator but a v1.1 item, not v1.0. Confirm the deferral.

## 15. Risks

- Harnesses move their skills folders without notice (Antigravity already did once). Drift detection mitigates it; the registry must be easy to update.
- Windows symlink permissions vary by machine. Junction fallback and plain copy cover the cases, but the UX must explain which mode is active and why.
- Auto-trigger matching quality is the make-or-break feature. If matching is noisy, users turn it off. Keep rules per-skill, editable, and visible.
- The competitor ships weekly and fixes gaps in days. The v0.1–v0.3 milestones must land in order without scope creep, or the gaps close first.
- Memory is about 150-200 MB, not tens of MB, because WebView2 does the rendering. The earlier target in the first draft was wrong.
- Antigravity needs copies, so its deployments can go stale. Content-hash drift checks are mandatory, not optional.
- Developer Mode off was only simulated. Test it for real before v1.0 (needs admin to flip the setting).

## 16. v0.2 build notes (2026-12-08)

Decisions made while building, so the design docs match the code.

- **Link engine** (linker.rs): link, unlink, verify, convert. Junctions use the Win32 reparse API, not mklink, so paths with & or %VAR% are safe. Never overwrites an existing destination. Unlink only removes a link or a folder that holds a SKILL.md. Converting a copy to a link is refused when the copy has local edits.
- **Toggles** (manage.rs): the UI names a skill and a harness; Rust works out every path. Turning off refuses when the harness folder holds the skill's only copy. A harness counts as installed only if its marker folder exists (.claude, .codex, .config/opencode, .gemini); Ferrule never creates that folder.
- **Settings** (settings.rs): %APPDATA%\Ferrule\settings.json, holds shared folder, custom harness folders, link-mode overrides. Invalid settings are rejected and the old file stays.
- **Copy-mode skills scan as separate skills.** The UI treats an identical copy in a harness as "on" by comparing content hashes.
- **Ledger** (ledger.rs): %APPDATA%\Ferrule\deployments.json, `{version, records}`. One record per deployment Ferrule made: skill, harness, destination, mode. Written only by the recorded toggles; a toggle loads the ledger first, so a corrupt file stops the action before any file changes. Paths compare ignoring case, slash direction and trailing slash.
- **Drift** (drift.rs): compares the ledger with disk. Kinds: missing, broken, wrong-target, stale, moved, source-missing, replaced. Detection changes nothing.
  - Repair relinks missing, broken and wrong-target links. A stale copy is refreshed through a temp sibling and swapped in, and the UI asks twice before it overwrites. A moved deployment is linked into the new folder; the old folder goes only if it is provably Ferrule's and unchanged.
  - Source-missing and replaced have no repair. The user can Forget them, which drops the record and touches no files.
  - The UI runs the check after every scan, toggle and repair. A failed check shows in the error banner and never hides the library.
- **Mode conversion** (manage.rs `convert`, `convert_recorded`, command `convert_skill`): a row's "To copy" / "To link" button switches one deployment between a link and a real copy, then updates the ledger. Rules:
  - The deployment is found the same way turning off finds it (shared `locate`), so a hand-renamed link or an identical copy works.
  - A harness set to real copies (Antigravity by default) refuses a link, so its skills never get a button for it. Changing that harness's mode belongs in settings.
  - A copy with local edits is never replaced by a link, and the only copy is never converted. A failed link rolls back to the previous deployment.
  - A deployment made outside Ferrule is recorded the first time it is converted.
  - The UI offers a button only when exactly one deployment exists in that harness (`convertOption`).
- **Settings screen** (SettingsPanel.tsx, settings.ts, command `get_settings_view`): reached from the header. Edits the shared folder, each harness's skills folder, and each harness's sync mode.
  - The backend returns the saved settings next to the built-in defaults, so the form shows effective values and saves only what differs. A blank folder or a path that matches the default (ignoring case and slashes) is not stored.
  - Checks run in the form and again in `save_settings`: full paths only, known harnesses only, no two harnesses on one folder. Nothing is written while a check fails.
  - A mode change applies to skills turned on afterwards. Existing deployments keep theirs; the row's To copy / To link switches one. A folder change shows up as a "Wrong folder" drift item that Repair moves.
  - Setting Antigravity to a link shows a warning, because it ignores junctions.
  - Leaving with unsaved edits asks twice. Saving triggers a rescan.
  - The shared folder is stored but nothing reads it until install lands.
- **Install from a GitHub link** (installer.rs, sources.rs, InstallPanel.tsx; commands `preview_install`, `install_skill`): header Install button, paste a link, Look up, pick a skill, tick harnesses, Install.
  - Accepted links: `https://github.com/owner/repo`, `/tree/<branch>/<folder>`, `/blob/<branch>/<folder>/SKILL.md`, `owner/repo`, `owner/repo@skill`. Anything else is refused with a reason. A branch name with a slash is not supported; paste the repo link and pick from the list.
  - Download is `git clone --depth 1` into a temp folder, then the `.git` folder is dropped. The git on PATH is used, so a private repo works when Git has saved credentials; prompts are switched off so it can never hang. Git may use only https (or `file` in tests), symlinks are not created, and line endings are kept as committed. Timeout is 2 minutes. The temp folder is removed on every path.
  - A repo with several skills lists them and installs only the one picked. Nested folders inside a skill are part of it. Searching goes 5 folders deep and skips `.git` and `node_modules`.
  - The whole skill folder is copied, so `tools/`, references and scripts come along. Limit is 2000 files or 50 MB. The copy is staged next to its destination and renamed, so a failure leaves nothing half-installed.
  - A different skill already under that folder name is never overwritten; the form asks for another name (`name-2` is offered). Installing the same skill again changes nothing and still links any newly ticked harness.
  - At least one harness must be ticked, or the skill would not appear anywhere. A harness that cannot take it (not installed, unknown) is listed in the result while the shared copy and the other harnesses stand. The shared `.agents` folder is selectable but starts unticked.
  - Source link, install time and SKILL.md hash go to `%APPDATA%\Ferrule\sources.json`, never into the skill folder. Nothing reads that file yet; duplicate detection by source is later work.
  - Nothing from the skill is run at any point.
- **Install from a folder or archive on this PC** (same screen and commands; `classify` in installer.rs tells a path from a link): paste a full path, or use Browse folder / Browse zip or .skill (native dialog via `tauri-plugin-dialog`, permission `dialog:allow-open` only).
  - A path is taken only when it is absolute and exists. Quotes from "Copy as path" are stripped. A folder with a SKILL.md is one skill; any other folder is searched like a repo (5 deep, at most 20,000 folders looked at, so pointing at a whole drive cannot hang). The folder is copied from where it is; nothing is changed in it.
  - A `.zip` or `.skill` file is unpacked into a private temp folder, searched the same way, and the temp folder is removed on every path. A skill at the top of an archive is named after the file. Entries starting with `__MACOSX/` are skipped; backslash names from old zip tools are read as folders.
  - Unpacking refuses, and writes nothing outside the temp folder for: `..` or absolute names, drive letters and `:` (data streams), Windows device names, trailing dot or space, `<>"|?*`, symlink entries, a file listed twice, and a zip over the 2000-file / 50 MB limit (counted on the bytes actually written, not the header). Encrypted or damaged archives give a plain message.
  - Source recorded in `sources.json` is the folder path, the archive path, or `archive!/subfolder`.
  - Everything after the search (size check, conflict rename, copy, linking, ledger) is the same code as the GitHub install.
- **Still to build for v0.2:** nothing planned. Duplicate detection from `sources.json` and drag and drop of a folder onto the window are later.
- **Testing without touching real skills:** the release exe honours USERPROFILE, APPDATA and LOCALAPPDATA, so end-to-end tests run it against a throwaway fake home.

## 17. v0.3 build notes (2026-12-08)

Auto-trigger. What is built, and what each harness honestly gets.

- **Per harness.** Claude Code and OpenCode can be switched on. Codex, Antigravity, Paseo and the shared `.agents` folder have no prompt hook Ferrule can use, so the screen says they rely on their own matching. No harness is shown as working when it is not.
- **Matcher** (matcher.rs, pure, no I/O). Per skill: keywords, regex, file globs, and a mute flag. The prompt text is never changed.
  - Explicit rules give a Strong match. A distinctive name (two words, or 7+ characters) is Strong; a short name is Weak.
  - With no rules, the description is matched on stemmed salient terms weighted by how rare they are across the installed skills. Strong needs 3+ terms and score 2.5; Weak needs 2+ terms and 1.6. A skill with explicit rules skips description matching.
  - At most 2 Strong (extras drop to Weak) and 3 Weak. Prompts are cut at 20,000 characters.
- **Hook program** (`ferrule-hook.exe`, second binary, console subsystem so it works through pipes, no Tauri). Reads the prompt JSON on stdin, scans the harness skills folder live, loads Strong skills' SKILL.md (24,000 characters, with a "cut" note) and lists Weak ones as suggestions. It fails open: any problem prints nothing and exits 0, so it can never block a prompt. The release profile is `panic = "abort"`, so the hook code avoids panics rather than catching them.
  - Dedupe: a skill is loaded again in the same session only after 8 prompts. State is pruned at 3 days or 200 sessions.
- **Claude Code settings** (hooks.rs). Ferrule adds one `UserPromptSubmit` entry whose program is `ferrule-hook(.exe)` and nothing else.
  - Other hooks, key order, BOM and CRLF are kept. A one-time `settings.json.ferrule-backup` is made first. A file that does not parse, or has an unexpected shape, is left untouched with an error shown. The `.claude` folder is never created.
  - Switching on twice changes nothing; if the app moved, switching on again rewrites the command in place and collapses duplicates. Switching off removes only what Ferrule added, and only groups it emptied.
  - If `disableAllHooks` is set in settings the screen says so, because nothing would run.
  - Not honoured: the `CLAUDE_CONFIG_DIR` variable. The path is `~/.claude/settings.json`.
- **Files in `%APPDATA%\Ferrule`:** `auto.json` (per harness: enabled, skills folder), `triggers.json` (rules by lowercase skill name), `hook-state.json` (dedupe). Rules live here, never inside a skill folder. Saving rules validates regex, caps at 50 rules of 200 characters, drops duplicates, and removes an entry that is empty and not muted. A corrupt file is never overwritten.
- **Auto screen** (AutoPanel.tsx, auto.ts; commands `get_auto_view`, `set_auto`, `test_auto_prompt`, `get_triggers`, `save_triggers`). Harness cards with Turn on / Turn off / Repair, a "Try a prompt" box that shows what would load or suggest with the saved rules (it works before auto-trigger is on and sends nothing anywhere), and a per-skill rules editor. Looking at the screen writes nothing.
- **Packaging.** With `--no-bundle` the hook sits next to `ferrule.exe`, and the screen refuses to switch on if it is missing. The installer now carries it too (see the v1.0 notes below).
- **Still to build for v0.3:** nothing planned. Description sharpening (below) was the last slice.

### OpenCode plugin (opencode.rs, plugins/opencode-server.js)

Researched against OpenCode 2.4.4 and its published plugin docs. Facts that shaped it:

- OpenCode 2 loads every folder under `<config>/plugins/` by itself. A folder is read through `server.js` (or `index`), whose default export is `{ id, setup(ctx) }`. OpenCode 1 used a different plugin shape and does not run this one.
- `ctx.session.hook("prompt", fn)` sees each user prompt once, at admission. `ctx.session.hook("context", fn)` runs before each model call of the agent loop and may push to `event.system`. Changes affect only the outgoing request, not the saved chat.
- `opencode plugin list` only lists npm-installed plugins, so it cannot show a local one.

What Ferrule does:

- **Switch on** writes `<config>/plugins/ferrule/server.js` and `package.json`, and nothing else. `opencode.json` is never read or changed, other plugins are never touched, and OpenCode's own folder is never created. A folder of that name that Ferrule did not write is refused and left alone. The first line of `server.js` is a marker, and the file is compared to what Ferrule would write to tell "on" from "out of date" (the app moved).
- **Switch off** removes those two files, and the folder if it is then empty. Anything the user added to it stays.
- **The plugin asks `ferrule-hook.exe opencode`** rather than matching in JavaScript, so there is one matcher. It sends only the prompt, with no session id, so the hook's once-per-eight-prompts memory is not used. OpenCode does not keep added system text in the chat, so a matched skill is added on every model call of that prompt, and dropped when the session's next prompt matches nothing.
- **Fail open.** The prompt hook never throws and gives up on the program after 8 seconds. A missing program, bad output or crash adds nothing. The prompt text is never edited.
- **Not covered:** the title-generation request (a different kind of request, so it gets nothing, on purpose); sub-agent sessions are matched like any other prompt; OpenCode 1.

Verified against the real OpenCode 2.4.4 in a fake home (paths overridden, real config untouched): it loaded the plugin, the prompt hook called the hook program with the prompt, and a mock model server received the skill text in the system message of the agent request, with the user message unchanged. Repeat this after an OpenCode update, since the V2 plugin API is still moving. Note that `opencode run` starts a background service; stop it with `opencode service stop` (with the same overridden paths) or it keeps the fake home locked.

### Description sharpening (sharpen.rs, SharpenPanel.tsx, sharpen.ts)

Codex, Antigravity and Paseo have no hook, so they pick a skill by matching the prompt against its `description`. Sharpening adds the keywords the person already saved for a skill to the end of that description. It uses no model and guesses nothing: the only words added are ones the person wrote in Edit rules.

- **The change.** One closing sentence: `Use when the user mentions: acme memo, board paper.` An earlier sentence of this form is replaced, never stacked. Keywords the description already says (whole words, any case) are skipped. The result is capped at 1024 characters (Codex rejects longer); keywords that do not fit are dropped from the end and the preview says which. A skill with no description gets one from its first line of text; a file with no `---` header, an unclosed header, an inline `#` comment, or a quoted description using escapes other than `\"` and `\` is refused and left alone.
- **Quoting.** The sentence contains a colon, which a plain YAML value cannot hold, so a plain description is written in double quotes (the preview says so). Single and double quoted descriptions keep their style. A multi-line block or continued description becomes one line. Everything else in the file, including the BOM, line endings and every other header key, stays byte for byte.
- **Preview first.** `preview_sharpen` reads and computes and writes nothing, not even Ferrule's own folder. It returns the description now and after, the keywords used and left out, and a hash of the file it read.
- **Consent and backup.** `apply_sharpen` takes that hash and refuses if the file changed since the preview. It saves the whole file as `%APPDATA%\Ferrule\backups\sharpen\<folder>-<id>\NNN-SKILL.md` (a new numbered file for every change), writes through a temp file and rename, then records the original description entry in `sharpen.json`. Anything that can fail comes before the file is touched, and if recording fails the file is put back. A corrupt `sharpen.json` is reported and left alone.
- **Undo** puts back the exact original description entry text, or removes the line if sharpening had added it. It refuses if the description was edited after Ferrule wrote it, and says where the earlier file is saved. Edits to the rest of the file are kept. Undo also takes its own backup.
- **Which file.** The skill's real folder, found through links. If Claude Code or OpenCode read the same file through a link they see the new description too, and the preview says so. Skills whose only harnesses are Claude Code or OpenCode are not listed, since those have the hook.
- **Antigravity copies.** A copy Ferrule made (recorded in `deployments.json`, mode copy) that matched its source before the change is refreshed afterwards, so Drift does not report it stale. A copy with edits of its own is left alone and reported.
- **Muted skills** are never sharpened, since muted means the person does not want it firing.
- **Safety.** The commands only act on ids from the scan list (`sharpen::find`), so a request cannot point at an arbitrary file.

Verified: 51 Rust tests for the text rewrite, backup, undo, copies and list; frontend helpers tested; an end-to-end run of the release exe against the fake home. Not verified: that Codex or Antigravity then match the skill more often. Whether they do depends on their own matching, which Ferrule cannot observe.

## 18. v1.0 build notes

Slices, in order: hook in the installer, installer polish, release workflow, npm wrapper, updater, macOS and Linux. Each has a task in Notion.

### Hook in the installer (scripts/, src-tauri/tauri.bundle.conf.json)

- **How.** Tauri copies a sidecar named in `bundle.externalBin` next to the app and drops the target triple from its name, so `binaries/ferrule-hook-x86_64-pc-windows-msvc.exe` becomes `ferrule-hook.exe`. That is the path the app already looks for (`current_exe()` with the file name swapped).
- **Bundle-only config.** `externalBin` lives in `src-tauri/tauri.bundle.conf.json`, merged in by `tauri build --config`. Tauri checks that a sidecar exists whenever it builds, so putting it in `tauri.conf.json` would break `cargo test` and `tauri dev` for anyone who had not built the hook first. A test guards that the everyday config stays free of it.
- **Build.** `pnpm build:app` runs `scripts/prepare-hook.mjs` (release build of the `ferrule-hook` binary, then a copy into the git-ignored `src-tauri/binaries/` under the sidecar name, honouring `CARGO_TARGET_DIR` and `TAURI_ENV_TARGET_TRIPLE`) and then `tauri build`. Pass `--bundles nsis` to skip the MSI.
- **Verified (Windows 11, 2026-12-08).** The NSIS installer is 2.2 MB. Installed silently into a temporary folder it holds `ferrule.exe`, `ferrule-hook.exe` and `uninstall.exe`. The installed hook, run against a fake home with a keyword rule, printed the skill text for a matching prompt. Silent uninstall removed the files, the folder and the per-user uninstall registry entry.
- **Not checked:** the MSI with this change, and the installed app's Auto screen (the hook path logic is the same code as the unbundled build, covered by the existing end-to-end runs).

### Release workflow (.github/workflows/release.yml, scripts/release-version.mjs)

- **Trigger.** Pushing a tag that starts with `v` runs it. It can also be started by hand from the Actions tab, which builds everything and keeps the installer as a workflow artifact but touches no release. That is the way to try the workflow before the first tag.
- **Steps.** One Windows job: check versions, `pnpm install --frozen-lockfile`, frontend tests, type check, `cargo test --lib`, `pnpm build:app --bundles nsis`, then collect the installer with a `SHA256SUMS.txt` and upload it as an artifact. On a tag it also attaches both files to a draft release (created with generated notes if none exists yet, and `--clobber` so a repeated run replaces the files). A person reads the draft and publishes it.
- **Version guard.** `scripts/release-version.mjs` compares `package.json`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json` and `npm/package.json`, and on a tag checks that the tag is `v` plus that version. A mismatch stops the run before any build. The version is still 0.1.0, so a `v1.0.0` tag fails until the bump commit lands. That is intended.
- **Permissions.** The token reads by default. Only the Windows job gets `contents: write`.
- **NSIS only.** The MSI is left out. It has not been rebuilt or checked with the bundled hook, and an earlier uninstall test failed without elevation (error 1603). It can join the release once it passes the same install and uninstall check.
- **macOS and Linux.** No jobs yet. They wait for the platform audit, and when they arrive they get their own jobs so a failure there cannot stop the Windows installer from shipping. The npm publish will run only after the binaries exist.
- **Verified.** 27 vitest checks parse the workflow and test the version rules. The version command line was run for the matching, mismatching and prefix-less cases, and the collect step's PowerShell was run against a dummy installer and its checksum file passed `sha256sum -c`.
- **Not verified:** a real run on GitHub. Nothing has been pushed, so the workflow has never executed on a runner. Action versions, `pnpm` 12 on the runner and the release step are untried.

### Installer polish (src-tauri/tauri.conf.json)

- **Identity.** The bundle now names a publisher (`AK-Lmn`), a copyright line, the MIT license, a developer-tools category and a short and long description. Tests keep the copyright line equal to the one in `LICENSE`, and the license and short description equal to the ones in `Cargo.toml`, so the three cannot drift apart.
- **NSIS settings.** Per-user install is set explicitly, and the language picker is off because the app is English only. `targets` is now `["nsis"]`, so `pnpm build:app` makes only the installer that releases use. The MSI is still available with `--bundles msi`.
- **Verified (Windows 11, 2026-12-08).** A silent install into a temporary folder wrote `ferrule.exe`, `ferrule-hook.exe` and `uninstall.exe`. The uninstall entry shows `Ferrule`, version `0.1.0` and publisher `AK-Lmn`, and the exe's file properties carry the company and copyright. The silent uninstall removed the files, the folder, the registry entry and both shortcuts. A file I placed in `%APPDATA%\Ferrule` survived it, so settings and backups outlive an uninstall (the Tauri uninstaller only offers to remove `%APPDATA%\dev.ferrule.app`, a folder Ferrule does not use). I removed that file and its folder afterwards.
- **Left as is.** The installer adds a desktop shortcut as well as a Start menu one, which is Tauri's default and cannot be switched off from the config. The installer is unsigned, so SmartScreen will warn. The README says so and shows how to check the hash.
- **Icons.** `src-tauri/icons` and `public/favicon.svg` are copies of the kit in `design/logo/kit` (`tauri-icons/` and `web/`). `scripts/bundle-config.test.mjs` checks that they match byte for byte, so change the kit first and copy it over. The new icon was checked on the installer file and on the installed `ferrule.exe`, and `installerIcon` sets the installer to use it. Nothing has been checked in Windows search or the taskbar, and there has been no trademark search yet.


### npm wrapper (npm/, .github/workflows/npm-publish.yml)

- **What it is.** A package named `ferrule` with one command and no dependencies. `ferrule install` downloads `SHA256SUMS.txt` and then `Ferrule_<version>_x64-setup.exe` from the GitHub release tagged `v<version>`, checks the installer's SHA-256, writes it to a temporary folder and runs it. `--silent` passes `/S`, waits, and deletes the file afterwards. `ferrule` with no command starts `%LOCALAPPDATA%\Ferrule\ferrule.exe`, the folder the generated NSIS script uses for a per-user install, and says to run `ferrule install` when it is missing. On anything but Windows it prints a message and exits 1. `--version` works everywhere.
- **Nothing at install time.** The package has no `preinstall`, `install`, `postinstall` or `prepare` script. The download only happens when someone runs `ferrule install`. A test checks this, and another runs `npm pack --dry-run` to make sure the tarball holds only the command, the two library files, the README, the license and `package.json`.
- **Design.** `lib/release.mjs` holds the pure parts (names, URLs, checksum parsing, install path). `lib/cli.mjs` takes every outside call (fetch, disk, process launch, output) as a parameter, so the tests never touch the network or run an installer. `bin/ferrule.mjs` wires in the real calls. The version must be plain `x.y.z` with an optional pre-release suffix before it goes into a URL.
- **Checksum limits.** The checksum list comes from the same release as the installer, so it catches a broken download and nothing more. A release replaced on GitHub would carry a matching list. Signing is the fix for that and belongs to the updater slice.
- **Publishing.** `npm-publish.yml` runs when a GitHub release is published, that is, after a person turns the draft into a real release. It checks out the tag, runs the version guard (which now includes `npm/package.json`), downloads the installer and `SHA256SUMS.txt` from the release and runs `sha256sum -c` on them, installs npm 11, runs the wrapper tests, then runs `npm publish --access public` from `npm/`. A pre-release goes to the `next` tag so `npx ferrule` keeps giving the stable version. A version that is already on npm is skipped with a notice. Started by hand it runs `npm publish --dry-run`.
- **Trusted publishing.** There is no npm token. npm trusts the workflow through GitHub's OIDC token (`id-token: write`) and adds provenance by itself, so `--provenance` is gone. The rules from docs.npmjs.com (read 2026-12-08): npm 11.5.1 or later and Node 22.14.0 or later, a GitHub-hosted runner, and `repository.url` in `npm/package.json` matching the repository exactly. `actions/setup-node` moved to v7. v6 stopped the `always-auth` warning v4 caused, and v7 no longer exports a dummy `NODE_AUTH_TOKEN`.
- **One-time setup, by hand.** The `npm trust` docs say a trusted publisher can only be added to a package that already exists, so the first version is published from a maintainer's machine: `npm publish --access public` in `npm/`, after the GitHub release for that version is public. Then add the trusted publisher on npmjs.com (package Settings, Trusted publishing) or with `npm trust github ferrule --file npm-publish.yml --repo AK-Lmn/ferrule --allow-publish`. Publishers created after 2026-09-03 allow only `npm stage publish` by default, and this workflow runs a plain `npm publish`, so `npm publish` has to be ticked as an allowed action. A new publisher expires if it has no successful publish within 2 days. npm recommends setting the package to require 2FA and disallow tokens afterwards. Staged publishing, where each release waits for a maintainer's 2FA approval, is the stricter option and would mean changing the publish command to `npm stage publish`.
- **Verified.** 35 vitest checks for the wrapper, 19 for the publish workflow, 4 new guard checks. `node npm/bin/ferrule.mjs --version` printed `0.1.0`. With no app installed it said to run `ferrule install` and exited 1. With `LOCALAPPDATA` pointing at a scratch folder holding a stand-in `ferrule.exe`, it started it and exited 0. `ferrule install` against the real GitHub got a 404 for `v0.1.0`, since no release exists, and said the release may not exist yet or may still be a draft. The npm name `ferrule` was free on 2026-12-08.
- **Not verified.** A real install through the wrapper, because there is no published release to download from. A manual dry run passed on GitHub on 2026-12-08 (run 48090683327), before the switch to trusted publishing. A real trusted publish, the release download step, and whether `npm publish --dry-run` behaves the same on npm 11 and setup-node v6 are untried. Nothing has been published to npm.

### In-app updater (src-tauri/src/updater.rs, src/lib/update.ts, src/components/Update.tsx)

- **What it does.** On start, Ferrule asks GitHub for `releases/latest/download/latest.json`. When it lists a newer version, a notice under the header offers Install and Later. Settings has an Updates section with a Check for updates button. Install downloads the new NSIS installer, checks its signature against the public key built into the app, and runs it in passive mode. Ferrule closes while it runs, which is how the Tauri updater works on Windows.
- **Off unless signed.** The updater settings live in `src-tauri/tauri.updater.conf.json`, merged in with `--config` only by the release workflow. `tauri.conf.json` has no `plugins.updater` and no `createUpdaterArtifacts`, so local builds need no key, and a test keeps it that way. At run time `updater::configured` reads the merged config and is true only when it has a non-empty `pubkey` and at least one endpoint. The plugin is registered only then, and the `updater_available` command tells the frontend. A build without it shows "This build cannot update itself" in Settings and never makes a network call. A failed startup check is logged to the console and shows nothing.
- **Release side.** The build step reads `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` from repository secrets and the public key from the overlay. With both it builds with the overlay, which makes `Ferrule_<version>_x64-setup.exe.sig` next to the installer. With neither it builds as before and leaves a workflow warning. With only one it stops, since a signed installer the app cannot check, or an app that expects signatures that never come, would both be broken releases. The collect step copies the `.sig` and runs `scripts/updater-manifest.mjs` to write `latest.json` (version, `pub_date`, and under `windows-x86_64` the signature and the release download URL). Both files go up with the installer and `SHA256SUMS.txt`.
- **Why latest.json works.** `releases/latest/download/` only points at the newest published release, so drafts and pre-releases are never offered. Publishing a draft is the moment an update goes out.
- **One-time setup, by hand.** The maintainer makes the key pair: `pnpm tauri signer generate -w ~/.tauri/ferrule.key`, with a password. The private key and password go into the `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` secrets, and the public key (the text of `ferrule.key.pub`, not its path) goes into `pubkey` in `tauri.updater.conf.json`. Losing the private key means installed copies can never update again, so keep a backup outside the repository.
- **Verified.** 4 Rust tests for `configured` (watched failing on a stub first), 12 vitest checks for the check and progress logic, 7 for the manifest script, 5 more config checks in `bundle-config.test.mjs` and 5 for the signing steps in `release-workflow.test.mjs`. The build step's key logic was run in PowerShell: no key gives the unsigned build, a key without a public key gives the error.
- **Key.** The key pair was generated on 2026-12-08 and the public key is in `tauri.updater.conf.json`. From then on a release run without the `TAURI_SIGNING_PRIVATE_KEY` secret stops at the build step on purpose.
- **Signed build on GitHub (2026-12-08, run 48097843841).** Started by hand on `main`, every step passed with no annotations. The artifact held the installer, `Ferrule_0.1.0_x64-setup.exe.sig`, `latest.json` and `SHA256SUMS.txt`. A local Node check confirmed the signature (prehashed Ed25519, the `ED` minisign type) is valid for the installer under the committed public key, the key IDs match, the trusted comment signature is valid, `latest.json` carries the same signature text, and its URL points at the `v0.1.0` release asset. The checksum matched.
- **Installed build (2026-12-09).** That installer, installed on the maintainer's Windows 11 machine, scanned the real skill folders, and Check for updates in Settings reached the endpoint, so the public key made it into the build. With no published release the plugin returned "Could not fetch a valid release JSON from the remote". `checkErrorText` now turns that, and the usual network failures, into "No update information found. You may be offline, or no release has been published yet." and logs the raw message to the console. Other errors keep their text.
- **Not verified.** An update end to end: no release is published, so nothing has been downloaded or installed through the updater. The update notice and the Settings section have not been seen in the desktop app, only built and type checked.
