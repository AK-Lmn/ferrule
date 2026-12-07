# Software Design Document (SDD) — Ferrule

- **Status:** Draft, updated 2026-12-08 with the results of the five spikes (`spikes/RESULTS.md`). Plan only. No app code has been written.
- **App name:** Ferrule (chosen 2026-12-08). Package and command name: `ferrule`.
- **Owner:** Kim (AK-Lmn)
- **Related docs:** `TDD.md` (technical design), `~/workspace/research_notes/skills-manager-competitor-gaps-20261207-1518/report.md` (competitor teardown)

## 1. Purpose

Kim uses many AI coding harnesses (Claude Code, Codex, OpenCode, Antigravity, Paseo, and others) and installs agent skills by finding links on GitHub and social media and asking Antigravity to install them. Each install drops a copy into one harness's own folder, so the same skill ends up duplicated across harnesses, and she forgets to trigger skills with slash commands while building.

This app is one small desktop window that gives her a single shared skills system across all harnesses: one unified library, install once, per-harness toggles, and automatic triggering where the harness allows it.

## 2. Goals

1. One window showing every skill installed on the PC, across every harness.
2. Duplicates detected and resolvable, not silently triple-installed.
3. Install once from a GitHub link: the skill lands in one shared folder and becomes visible to every harness.
4. Enable or disable each skill per harness.
5. Skills fire automatically where the harness supports hooks, with no slash command to remember.
6. As light as possible: small binary, low RAM, fast startup.
7. Publishable on GitHub and installable with `npm i -g ferrule` or `npx ferrule`.

## 3. Non-goals

- Not a marketplace. No store, no payments, no accounts.
- Not a replacement for any harness. The app manages skills; the harnesses still run them.
- Not a cloud sync service in v1. Backup/sync is out of scope until the core works.
- Not a skill authoring tool. Creating or editing skill content is out of scope.
- No telemetry, no account, no server. Everything runs locally.

## 4. Users

Primary user is Kim, on Windows 11, installing skills from GitHub links and working across Claude Code, Codex, OpenCode, Antigravity, and Paseo. Secondary users are other developers who manage skills across several harnesses and want the same install-once behavior. The app must be usable by someone who never opens a terminal.

## 5. Functional requirements

### FR-1 Scan all harness skills folders
On first run and on demand, the app scans the known skills folder of every supported harness and lists every skill found, with its name, description, source folder, and owning harness. Skills installed outside the app (adopted skills) are shown too. Custom harness paths can be added in settings.

Known folders (Windows):
- Claude Code: `%USERPROFILE%\.claude\skills` (verified, hot reloads in a running session)
- Codex: `%USERPROFILE%\.codex\skills` and `%USERPROFILE%\.agents\skills` (verified, it reads both)
- OpenCode: `%USERPROFILE%\.config\opencode\skills` (verified)
- Antigravity: `%USERPROFILE%\.gemini\config\skills` (verified). The old `%USERPROFILE%\.gemini\antigravity\skills` is not read any more; skills left there are invisible and the scanner flags them as legacy.
- Paseo: no global skills folder. It inherits what its provider agents (Codex, Antigravity, Claude) see, and reads project-level `.agents\skills` (verified). Project-level `.claude\skills` is only read through the Claude provider.
- Shared convention: `%USERPROFILE%\.agents\skills` (Codex, Cline, Warp, and others). On Kim's PC this is already a junction into `%USERPROFILE%\.gemini\config\plugins\agent-skills\skills`, so the scanner must follow links and treat a link into an existing store as adopted, not as a duplicate.
- Out of scope: T3 Code and "Tetracode" (dropped 2026-12-08; no skills folder of its own, and the app is not installed).

### FR-2 Unified library view
One list of all skills, grouped or filtered by harness, with search by name and description. Each skill shows which harnesses have it and whether it is enabled in each.

### FR-3 Duplicate detection
The app flags the same skill installed in two or more harnesses. A duplicate is a match on skill name, or on content hash of `SKILL.md`, or on install source (same GitHub repo and path). The user picks which copy becomes the shared copy; the rest are replaced with links to it.

### FR-4 Install once from a GitHub link
The user pastes a GitHub skill link (repo URL, repo subpath, or `owner/repo@skill` slug). The app installs it into the single shared folder, then links it into every harness the user chooses. Auxiliary files (for example a `tools/` directory next to the skill) are preserved, not dropped. Install validates that a `SKILL.md` exists before reporting success. Local folders and `.zip` / `.skill` archives are also accepted.

### FR-5 Per-harness enable / disable
Every skill can be toggled on or off per harness. Disabling removes the link from that harness's folder without deleting the shared copy. Re-enabling restores it.

### FR-6 Auto-trigger
Where a harness supports hooks, the app installs a trigger so the right skill loads without a slash command:
- Claude Code: UserPromptSubmit hook that matches the prompt against skill triggers and injects the skill.
- OpenCode: hook via its plugin/hook system.
- Codex, Antigravity, Paseo: no public hook system is known, so auto-trigger there is best-effort. The app sharpens each skill's description so the harness's own auto-invoke matches it more reliably. The UI must say this honestly per harness instead of implying it works everywhere.

### FR-7 Sync-mode overrides
Linking mode (symlink, junction, or copy) can be set per harness and per workspace, with one-click conversion of existing deployments. Default is symlink where the system allows it, junction on Windows where symlinks need privileges, copy as fallback. The registry sets a per-harness default: Antigravity defaults to copy, because spike 4 showed it ignores junctions everywhere and ignores symlinks at project level. Copy-mode deployments are re-copied on skill update and drift is detected by content hash.

### FR-8 Drift detection
On startup the app verifies that every linked skill still resolves to a real folder the harness reads. If a harness moved its skills directory, or a link is broken, the app warns "installed but invisible" and offers one-click repair (re-link to the new path).

### FR-9 Settings
One small JSON settings file stores: shared folder location, harness paths (auto-detected plus custom), default link mode, and auto-trigger preferences. No database.

### FR-10 Distribution
- Native binaries on GitHub Releases: `.msi` / `.exe` for Windows, `.dmg` for macOS, `.AppImage` / `.deb` for Linux.
- A thin npm wrapper package so the app installs with `npm i -g ferrule`, `pnpm add -g ferrule`, or runs once with `npx ferrule` / `pnpm dlx ferrule`. The wrapper only downloads the right binary from GitHub Releases and launches it.
- Primary Windows installer is the NSIS `-setup.exe`: per-user, no admin prompt, uninstalls cleanly (tested). The `.msi` is secondary; its uninstall needed admin in testing.
- Plain `.exe` / `.msi` download from GitHub Releases for people without Node.

## 6. Non-functional requirements

- **Lightest possible:** binary a few MB (measured 4.4 MB), startup under ~1 second on Kim's PC (measured 0.28 s to a visible window). Memory: about 150-200 MB, not tens of MB. A hello-world Tauri window measured about 170 MB private memory because WebView2 renders it; the app process alone is 25 MB. Still well below an Electron app. Tauri, not Electron.
- **Windows-first:** Windows 11 is the primary platform. macOS and Linux follow from the same codebase.
- **Offline-first:** scanning, toggling, linking, and auto-trigger setup all work with no network. Network is needed only for installing from a GitHub link and for update checks.
- **No account, no telemetry.** Nothing leaves the PC except a GitHub fetch the user asked for.
- **Safe by default:** installing a skill never runs code from the skill. A security scan of skill contents before install is a v1.1 goal, not v1.0.

## 7. Architecture overview

```
+------------------------------+
|  React + TypeScript + Vite   |  Frontend: window, library view,
|  (Tauri webview UI)          |  toggles, install form, settings
+-------------+----------------+
              | Tauri commands (invoke)
+-------------v----------------+
|  Rust backend (Tauri 2)      |  Filesystem work: scan folders,
|  scanner / linker / installer|  symlink/junction/copy, git clone,
|  hook manager / settings     |  hook setup, drift check
+-------------+----------------+
              |
     Local disk only: skills folders,
     shared folder, settings JSON
```

- Frontend and backend communicate only through Tauri commands. No HTTP server, no local web UI.
- The backend owns all filesystem access. The frontend never touches disk directly.
- State is derived from disk on every scan. The settings JSON is the only persisted app state besides the shared skills folder itself.

## 8. Components

| Component | Job |
|---|---|
| Scanner | Walks each harness skills folder, parses `SKILL.md` (name, description), hashes content, returns the skill list. |
| Library store | Merges scan results into one deduplicated list; tracks which harness has which skill and whether it is enabled. |
| Installer | Fetches a skill from GitHub (shallow clone, subpath aware), zip, or local folder; validates `SKILL.md`; preserves auxiliary files; writes into the shared folder. |
| Linker | Creates or removes symlink / junction / copy deployments per harness, per the configured mode; converts modes on request. |
| Hook manager | Writes and removes auto-trigger hooks per harness (Claude Code, OpenCode); reports honestly where hooks are unsupported. |
| Drift checker | Verifies every deployment still resolves; flags stale paths; repairs by re-linking. |
| Settings | Reads and writes the JSON settings file; manages custom harness paths. |
| Updater | Checks GitHub Releases for a new version; downloads and installs it. |

## 9. Data model

- **Skill:** id (derived from name), name, description, source (GitHub URL or local path), content hash, install date, shared folder path.
- **Harness:** id, display name, skills folder path (auto-detected or custom), supports hooks (yes/no/best-effort), link mode.
- **Deployment:** skill id + harness id + mode (symlink/junction/copy) + status (ok, broken, invisible).
- **Settings:** shared folder path, harness path overrides, default link mode, auto-trigger on/off per harness, update channel.

## 10. Key user flows

1. **First run:** app auto-detects harness folders, scans, shows the unified library with duplicates flagged. User picks the shared folder location (default `%USERPROFILE%\.skills`).
2. **Resolve a duplicate:** user opens the duplicate group, picks the copy to keep, app replaces the others with links to it.
3. **Install a skill:** user pastes a GitHub link, picks target harnesses, app clones into the shared folder and links it out. Progress and success are shown in the window.
4. **Toggle a skill:** user flips a harness switch on a skill card. App links or unlinks immediately.
5. **Turn on auto-trigger:** user enables it for Claude Code and OpenCode. App writes the hook config and shows a test hint. For other harnesses the UI explains the limit.
6. **Drift repair:** on startup the app flags a broken deployment. User clicks repair; the app re-links to the harness's current folder.

## 11. UI outline

- **Library (main screen):** search box, harness filter, skill cards showing name, description, harness badges, and per-harness toggle switches. Duplicate groups are visually marked.
- **Install:** paste-link field, source preview, target harness checkboxes, install button with progress.
- **Skill detail:** description, source link, content hash, deployments table (harness, mode, status), enable/disable controls.
- **Settings:** shared folder picker, harness paths, default link mode, auto-trigger switches, update check.
- **Warnings:** a visible banner for drift or broken deployments with a repair button.

### Design direction — Talos inspo (Kim, 8 Dec 2026)

Reference: "Talos in Framer, a website for an AI agent platform" by Riccardo Marconato, https://dribbble.com/shots/27943896-Talos-in-Framer-a-website-for-an-AI-agent-platform. Dark instrument-panel aesthetic, not a bright SaaS look. What transfers to this app:

- Palette: near-black `#050506`, graphite panels, pale steel text `#D5DAE2`, one signal accent used sparingly (Talos uses bright red `#D81D14` for live/running states).
- Type by role: a wide grotesk (Talos uses Mona Sans) for headings, JetBrains Mono for every label, readout, breadcrumb, and number, uppercase, tiny, letter-spaced.
- Panels: flat graphite panels with 1px hairline borders and square corners, not soft rounded shadowed cards. Corner ticks on key panels.
- Buttons: small, sharp-cornered, mono uppercase. Solid white primary, thin-outlined dark secondary.
- Stat strips: mono label above a large value (skills count, harnesses connected, duplicates found, enabled count).
- Live status dots for enabled/running states.
- What does NOT transfer: Talos is a marketing website, airy with huge headlines and orbital diagrams. The app window stays dense, using the competitor's layout (sidebar + card grid) with Talos's visual language on top.

## 12. Competitor position

Main competitor is xingkongliang/skills-manager (~8,000 stars, Tauri 2 + React, 56 built-in agents, free, MIT, actively maintained). It already does central library, per-tool toggles, and GitHub sync. This app does not compete on breadth or maintenance. It wins on the gaps the teardown found: auto-trigger engine (nobody has one), per-tool/per-workspace sync-mode overrides, drift detection and repair, first-class Paseo support, real WSL support, and Windows symlink/junction polish. Speed matters: the competitor's maintainer fixes reported gaps within days.

## 13. Risks and open questions

- Resolved: "Tetracode" does not exist on Kim's PC and T3 Code is no longer installed, so both are out of scope.
- Resolved: Paseo has no global skills folder; it reads project-level `.agents/skills` and inherits its provider agents' folders.
- Antigravity ignores junctions everywhere and symlinks at project level. The app must default it to copy mode and detect link capability per harness, not per OS.
- Windows symlinks need Developer Mode or admin rights. Junctions avoid this but behave differently. The app must detect capability and fall back gracefully. Tested with Developer Mode on; "off" was only simulated (a symlink created without the unprivileged flag fails with error 1314).
- Antigravity moved its skills folder once already (`~/.gemini/antigravity/skills` to `~/.gemini/config/skills`). Confirmed on Kim's PC: 11 skills still sit in the old folder and the Antigravity CLI cannot see them. Harnesses move paths; drift detection is what saves the user from silent breakage.
- Windows builds need the Visual Studio 2022 Build Tools (C++ workload). They were missing and were installed on 2026-12-08; contributors need them too.
- Auto-trigger quality depends on trigger matching. Bad matching means skills fire at the wrong time or not at all. Matching rules must be per-skill, editable, and testable.
- macOS releases depend on Apple notarization. The competitor is currently stalled 25 days on exactly this. Windows-first release order avoids blocking Windows users on an Apple account problem.

## 14. Milestones

- **v0.1 — See:** scan all harness folders, unified library, duplicate detection. No install, no toggles yet.
- **v0.2 — Manage:** install once from a GitHub link, per-harness toggles, sync-mode overrides, drift detection and repair.
- **v0.3 — Auto:** auto-trigger engine for Claude Code and OpenCode, description sharpening for the rest.
- **v1.0 — Ship:** GitHub Releases for Windows/macOS/Linux, npm wrapper (`npm i -g`, `npx`), updater, Windows installer polish.
- **v1.1 — Trust:** security scan before install, marketplace quality signals (download counts, verified publishers).
