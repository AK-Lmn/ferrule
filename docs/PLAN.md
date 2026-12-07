# Ferrule — The 8-Step Senior Plan

Plan for the app, run through Kim's 8-step senior planning method. Status: draft, 2026-12-08. Plan only, no app code built. App name: Ferrule (chosen 2026-12-08; free on npm and no skills-related GitHub project uses it, domains and trademarks not checked). Spikes 1-5 were run on 2026-12-08; results are folded in below and the raw evidence is in `spikes/RESULTS.md`.

Related docs: `SDD.md`, `TDD.md`, competitor teardown at `~/workspace/research_notes/skills-manager-competitor-gaps-20261207-1518/report.md`.

## Step 1 — Understand the problem, not the feature

**Who it is for:** Kim first. She uses Claude Code, Codex, OpenCode, Antigravity, and Paseo on her Windows PC. T3 Code and "Tetracode" were dropped from scope on 2026-12-08: the T3 Code app is no longer installed and nothing called Tetracode exists on the PC. Later, other developers who manage skills across several harnesses.

**The problem:** Skills are installed per harness. Kim finds a link, asks Antigravity to install it, and it drops a copy into one harness's folder. The same skill ends up duplicated across harnesses. And she forgets to trigger skills with slash commands while building, so installed skills sit unused. Auto-use only ever worked in Antigravity.

**What "done" looks like:** One small desktop window showing every skill on the PC in one library. Install a skill once from a GitHub link and every harness sees it. Turn skills on or off per harness. Skills fire automatically where the harness allows it, no slash command to remember. As light as possible. Installable from GitHub with `npm i -g` or `npx`.

**Explicitly out of scope:** a marketplace, cloud sync, skill authoring/editing, accounts, telemetry, replacing any harness.

## Step 2 — List constraints before picking a stack

- **Budget:** zero. Free to build, free for users, MIT license. No paid services. Kim is a student already paying her own AI subscriptions, so nothing in this app may cost money to run.
- **Timeline:** the main competitor ships weekly and fixes reported gaps within days, so speed matters. Milestones are v0.1, v0.2, v0.3, then v1.0, in that order, no scope creep.
- **Build prerequisite:** Windows builds need the Visual Studio 2022 Build Tools (C++ workload). They were missing on Kim's PC and were installed on 2026-12-08.
- **Team:** solo. Kim plus the AI assistants on her PC. No team, no handoff.
- **Users:** Kim on Windows 11 first. The app must be usable without ever opening a terminal.
- **Privacy/security:** no account, no telemetry. Nothing leaves the PC except a GitHub fetch the user asked for. Installing or scanning a skill never runs code from the skill.
- **Non-functional:** lightest possible. Binary a few MB (measured 4.4 MB), startup and scan under about 1 second on her PC (measured 0.28 s window). RAM around 150-200 MB: a hello-world Tauri window measured about 170 MB private memory, because WebView2 does the rendering. The app exe itself is 25 MB. "Tens of MB" is not reachable with a webview. Offline-first: scanning, toggling, and linking work with no network. Windows-first: macOS and Linux follow from the same codebase.

## Step 3 — Design the data first

No database. Disk is the source of truth; skills are read from folders on every scan.

**Entities:**
- **Skill:** id (slug from name), name, description, source (GitHub URL or local path), content hash (sha256 of `SKILL.md`), shared folder path, install date.
- **Harness:** id, display name, skills folder path (auto-detected or custom), hook support (yes / best-effort / no), link mode.
- **Deployment:** skill + harness + mode (symlink / junction / copy) + status (ok / broken / invisible).
- **Settings:** shared folder path, harness path overrides, default link mode, auto-trigger switches, update channel. Stored in one small JSON file.

**Relationships:** one Skill has many Deployments (one per harness). One Harness has many Deployments. Settings is a single record.

**Dedupe keys, strongest first:** same content hash of `SKILL.md`, same name, same install source.

## Step 4 — Sketch flows, including loading, empty, and error states

- **First run:** app auto-detects harness folders, scans, shows the library with duplicates flagged, asks for the shared folder location. Loading: scan progress. Empty: no harnesses found, show "add a folder" state. Error: a folder is unreadable, show which one and skip it, don't crash.
- **Install a skill:** paste a GitHub link, pick target harnesses, install with progress, success shown in the window. Error: bad link, no `SKILL.md` found, or network failure, each with a plain message and nothing half-installed.
- **Toggle a skill:** flip a harness switch, app links or unlinks immediately and verifies. Error: symlink permission denied, explain it and offer junction or copy instead.
- **Resolve a duplicate:** open the duplicate group, pick the copy to keep, app replaces the rest with links to it and verifies each one.
- **Drift repair:** on startup the app checks every link. A broken one shows a banner, "installed but invisible", with a one-click repair button.
- **Auto-trigger:** enable per harness, app writes the hook and shows a test hint. For harnesses without hook support the UI says so plainly instead of pretending it works.

## Step 5 — Pick architecture and write down the tradeoffs

**Decision: Tauri 2 + React + TypeScript + Vite, Rust backend.**
- vs Electron: easier to write (no Rust) but ships a whole Chromium, around 150MB installer and hundreds of MB of RAM. Fails the lightest requirement.
- vs pure Node tool with a local web UI: simpler to ship through npm, but it is a browser tab, not a real desktop window. Kim asked for an actual app.
- vs pure Rust UI (egui/iced): even lighter, but a new UI framework to learn. Not worth it when React is already hers.
- Tradeoff accepted: a small amount of Rust to write and maintain for the filesystem work.

**Decision: one shared folder, linked into each harness (symlink, junction, or copy).**
- vs copying into each harness: copies are simple but drift apart on update. Links keep one copy.
- Tradeoff accepted: Windows symlinks need Developer Mode or admin rights. Junctions are the fallback that need neither, copy is the last resort.

**Decision: link mode is chosen per harness, and Antigravity gets real copies.**
- Spike 4 showed Antigravity ignores junctions everywhere and also ignores symlinks at project level (Paseo's Antigravity provider). Codex, OpenCode and Claude Code follow symlinks and junctions.
- So the registry carries a default link mode per harness: junction or symlink for most, copy for Antigravity. The app re-copies on skill update for copy-mode harnesses.
- Tradeoff accepted: copy-mode harnesses can drift, so drift detection compares content hashes, not only link targets.

**Decision: ship the NSIS setup as the primary Windows installer, MSI as secondary.**
- NSIS installs per-user with no admin prompt and uninstalls cleanly. An MSI installed with an elevated prompt would not uninstall without admin (error 1603).
- Tradeoff accepted: two Windows artifacts to publish.

**Decision: no database, disk is the source of truth.**
- Tradeoff accepted: every scan walks the folders again, and there is no query history. Worth it for zero setup and zero state to corrupt.

**Decision: GitHub Releases plus a thin npm wrapper.**
- The wrapper only downloads the right binary and launches it, which enables `npm i -g` and `npx`.
- Tradeoff accepted: an extra packaging step, and the wrapper must publish only after the binaries exist.

**Decision: hook matcher ships as a Rust binary, not a Node script.**
- Tradeoff accepted: more build complexity, but no Node runtime dependency on the user's PC at trigger time.

## Step 6 — De-risk unknowns with small spikes first

Do these before building the real thing. Each spike is a quick experiment, not a feature.

1. **Harness paths. PASS.** Claude Code (`~/.claude/skills`, hot reloads), Codex (`~/.codex/skills` and `~/.agents/skills`), OpenCode (`~/.config/opencode/skills`) and Antigravity (`~/.gemini/config/skills`) all saw a test skill. Antigravity's old `~/.gemini/antigravity/skills` is invisible and still holds 11 stale skills. Paseo has no global skills folder: it inherits what its provider agents see and reads project-level `.agents/skills`. T3 Code and Tetracode skipped (see Step 1).
2. **Symlink vs junction on her Windows 11. PASS, with a gap.** Developer Mode is on and she is not elevated: symlinks and junctions both work from PowerShell and Node. Creating a symlink without the unprivileged flag fails with error 1314, which simulates Developer Mode off, so the junction fallback is needed. Removing a link with `rmdir` leaves the target intact. Not tested: Developer Mode actually off (needs admin to flip).
3. **Claude Code hook prototype. PASS.** A project-level UserPromptSubmit hook running a matcher script returned the skill body as `additionalContext`; the model quoted a word that exists only in the skill body for a matching prompt and not for a control prompt. Real settings untouched.
4. **Antigravity and Paseo link test. FAIL for Antigravity.** Global: symlink and copy visible, junction not (3 runs). Paseo project level via its Antigravity provider: only a real copy is visible. Codex and OpenCode see all three. Antigravity needs copies, which drove the per-harness link-mode decision above.
5. **Tauri build on Windows. PASS after installing the Build Tools.** Cold release build 6m15s. Outputs: 4.41 MB exe, 2.11 MB MSI, 1.44 MB NSIS setup. NSIS installed per-user in 5 s with no admin, launched, uninstalled cleanly. The MSI also installed and launched; its uninstall failed without elevation and worked with it.

## Step 7 — Break work into vertical end-to-end slices, MVP first

Each slice is usable on its own. No slice starts until the one before it works.

- **v0.1 See:** scan all harness folders, unified library, duplicate detection. No install, no toggles yet.
- **v0.2 Manage:** install once from a GitHub link, per-harness toggles, sync-mode overrides, drift detection and repair.
- **v0.3 Auto:** auto-trigger engine for Claude Code and OpenCode, description sharpening for the rest.
- **v1.0 Ship:** GitHub Releases for Windows, macOS, and Linux, npm wrapper, in-app updater, Windows installer polish.
- **v1.1 Trust:** security scan before install, marketplace quality signals like download counts and verified publishers.

## Step 8 — Plan quality in

**Testing:**
- Rust unit tests: scanner parsing, hash dedupe, link-mode conversion, hook config merge. `cargo test`.
- Frontend unit tests: duplicate grouping, filter/search, settings validation. Vitest.
- Integration tests: fake harness folders in temp directories, run scan/install/link/unlink, assert on-disk results. No real harness installs needed.
- Manual QA on Kim's Windows PC: real harness folders, Developer Mode off and on, install from a real GitHub skill link, verify the harness actually sees the skill.

**Deploys:**
- GitHub Actions matrix build: Windows x64, macOS arm64 + x64, Linux x64.
- Windows-first release order. macOS notarization is fragile (the competitor is stalled 25 days on an Apple account problem right now), so a macOS signing failure must never block a Windows release.
- npm wrapper publishes only on version tags, after the binaries exist, so `npm i -g` never points at a missing binary.

**Knowing when it breaks:**
- Drift checker runs on startup and flags "installed but invisible" deployments.
- Every link operation is verified by reading back the link target and confirming a readable `SKILL.md` through it.
- In-app activity log records installs, toggles, and repairs so a bad state can be traced.
