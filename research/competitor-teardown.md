# Skills-Manager Competitor Gaps — Teardown Report

Researched 2026-12-07 (live web sources; GitHub READMEs, issue trackers, and skillsmanager.dev checked in the research browser the same day). Maintenance-health section added 2026-12-07.

## Summary

The incumbent leader, **xingkongliang/skills-manager** (~8,001 stars, v1.44.0, MIT, Tauri 2 + React), is a strong, fast-moving, completely free tool: 56 built-in agents, central library, per-tool enable/disable, presets, project workspaces, GitHub-backed backup/multi-device sync, and a CLI agents can drive. Its gaps are therefore specific, not structural — and they are documented in its own open issues (210 open). The smaller rivals are all narrower or weaker: **jiweiyeah/Skills-Manager** (1,075 stars, 32 tools, no backup/sync, maintenance paused since Sep 2026), **tylergraydev/claude-code-tool-manager** (382 stars, only 6 editors, MCP-centric, no releases since May 2026), and **SkillDock (wanghuan9/skilldock)** — whose GitHub repo now returns **404 (verified live)**, i.e. effectively dead as a competitor. The single biggest open gap across all four: **no tool makes skills fire automatically** — no proactive trigger engine, no hook/prompt-injection setup. Everything else is incremental.

**Maintenance verdict (see §7): xingkongliang is actively maintained** — code commits as recently as Dec 2–3, 2026, ~weekly releases through Nov 12 — but its **binary releases are currently stalled ~25 days** by a macOS notarization / Apple Developer account problem (self-disclosed in issue #710). The smaller rivals are all going stale: jiweiyeah silent since Sep 10, 2026 (author says "busy with other things"); tylergraydev silent since May 17, 2026; SkillDock's repo is gone.

## Findings

### 1. Feature inventory — xingkongliang/skills-manager

Source: https://github.com/xingkongliang/skills-manager (README, read 2026-12-07) and https://skillsmanager.dev/ (verified live 2026-12-07).

- **Install from GitHub URL: yes.** Git repos (including subpaths, e.g. `skills install https://github.com/foo/bar/tree/main/skills/baz`), local folders, `.zip`/`.skill` archives, and the skills.sh marketplace (with install counts). CLI also accepts `owner/repo@skill` slugs.
- **Dedupe across tools: yes by architecture, no as a named feature.** One central copy in `~/.skills-manager/skills`, deployed to each agent by symlink (default) or copy — so the same skill is never duplicated on disk. Global Workspace lists skills installed outside the app per agent, and `skills adopt` pulls agent-side skills into the library. No content-hash dedupe of independently installed copies is advertised.
- **Enable/disable per tool: yes.** Every skill card shows a per-agent icon badge; click to install/remove for that agent. Presets activate/deactivate skill groups per agent; batch enable/disable, export, delete.
- **Sync/backup: yes, the most complete of the four.** Private GitHub repo (device-flow sign-in, token in OS keychain) or any Git remote; automatic background backup, skill-aware merges, snapshots/restore, conflicts never overwrite (keep mine / use remote / keep both). Skills, tags, presets, per-agent toggles backed up; >100 MB skills excluded.
- **Also has:** custom tools (own skills dir / path override), update tracking for Git-based skills, project workspaces (two-way sync, nested dirs), linked workspaces, in-app updates (macOS/Windows), agent-driven management via bundled `manage-skills` skill + CLI (`~/.skills-manager/bin/skills-manager-cli`), activity log.
- **Notably missing (see §3):** per-tool sync-mode override, drift repair, WSL support, skill rename, direct-URL skill install, marketplace download-count sorting.

### 2. Auto-trigger / auto-invoke — the key gap (all four tools)

**None of the four tools makes skills fire automatically.** Verified against each README/feature list:

- xingkongliang: skills are files an agent "loads when a task calls for them" (skillsmanager.dev FAQ). No hooks, trigger phrases, prompt injection, or matcher. Its `manage-skills` skill lets agents *manage* skills, not auto-invoke them.
- jiweiyeah: no trigger/hook feature listed; skills load per each agent's native discovery.
- tylergraydev: manages Claude Code **hooks** (and a sound-notification wizard) and says skills are "invoked automatically based on context" — but that is Claude Code's native description-matching, not a trigger engine the tool provides. It does not install prompt-injection hooks or score prompts against skills.
- SkillDock (wanghuan9): no auto-trigger in any description; repo now 404 anyway.

**Proof the gap is recognized and fillable:** `dsh-skills-manager`, a third-party DeepSeek Harness plugin, does exactly this — "matches every user turn against available skills; loads strong matches automatically and suggests weaker matches; maps Claude Code-style hook declarations onto DSH host events" (UserPromptSubmit, PreToolUse, PostToolUse, SessionStart). Source: https://socket.dev/npm/package/@existence001100/dsh-skills-manager. Claude Code's native mechanisms (description matching, file-pattern hooks, UserPromptSubmit prompt injection) are documented at https://self.md/guides/auto-activating-skills/ — but **no skills manager automates setting them up**.

### 3. Open issues / user complaints (unmet demand)

**xingkongliang/skills-manager — 210 open issues.** https://github.com/xingkongliang/skills-manager/issues?q=is%3Aissue+is%3Aopen

| Issue | What it shows |
|---|---|
| #723 (Dec 7, 2026) https://github.com/xingkongliang/skills-manager/issues/723 | Per-tool AND per-workspace sync-mode overrides (Follow Default / Symlink / Copy) + one-click conversion of existing deployments. Global setting is one-size-fits-all; Antigravity needed a hardcoded copy fix (#653/#691); Xiaomi Mimo Code rejects symlinks (#714); switching modes leaves existing targets unconverted (#654). |
| #718 (Dec 4, 2026) https://github.com/xingkongliang/skills-manager/issues/718 | **Silent drift bug:** after Antigravity moved its skills dir (`~/.gemini/antigravity/skills` → `~/.gemini/config/skills`, #605), old targets stayed at the legacy path, UI still showed them installed, `deploy` reported `changed_pairs: 0`, agent never saw them. No startup/upgrade migration or drift detection. |
| #714 / #715 / #717 | Xiaomi Mimo Code rejects symlinks; skill rename requested; git pull timeout + lag. |
| #708 https://github.com/xingkongliang/skills-manager/issues/708 | Linux AppImage: links don't open (bundled libs break kde-open/gio). |
| #710 | Next release delayed by macOS notarization / Apple Developer account. |
| #696 | Better support for shared skill dir `~/.agents/skills` (extra read dirs, agent notes, custom grouping). Note Cline and Warp both map to `~/.agents/skills` in the 56-list. |
| #692 | Android app requested. |
| #701 / #700 / #704 | Multiple skill sources per tool; project-workspace preset scoped to a specific agent; preset parent/child grouping + collapsible sidebar. |
| #678 / #673 / #694 | Filter library to only-updatable skills; support direct-download-link skills; quickly add/remove skills from a repo. |
| #682 / #674 / #672 / #724 | "Can't sync skills"; workspace skill-count mismatch / local skills not shown; crashes. |
| #621 https://github.com/xingkongliang/skills-manager/issues/621 | Skill update checks fail on Windows (DNS/network errors). |
| #580 https://github.com/xingkongliang/skills-manager/issues/580 | Marketplace should show download counts and sort by them. |
| #562 https://github.com/xingkongliang/skills-manager/issues/562 | Copy icon next to skill title; drag-and-drop skills onto presets. |
| #471 | Installing a repo with auxiliary code dirs (e.g. `tools/`) drops them — only the skill folder is copied, so installed skills can be broken. |
| #352 https://github.com/xingkongliang/skills-manager/issues/352 | WSL support for Codex/Claude Code/OpenCode skill management, updates, sync. README confirms: Windows app cannot create links inside WSL (copy only); users must run a separate Linux CLI in WSL. |
| #676 / #680 | Qoder CN / Qoder CN IDE support; add 灵畿湛卢Agent. |
| PR #122 (rejected) | Maintainer declined project↔scenario binding: "no one-click way to apply a curated set of skills to a project" is the real gap; a 4th concept would hurt the mental model. |

**jiweiyeah/Skills-Manager — 35 open issues.** https://github.com/jiweiyeah/Skills-Manager/issues?q=is%3Aissue+is%3Aopen — #76 (author: "busy with other things" — maintenance slowed; marketplace downloads do prompt one-click updates), #33 skill security scanning, #32 marketplace GitHub-only / private-repo + enterprise use, #35 Kiro can't read symlinked files, #61 Aider-desk not detected, #67 nested skill dirs not recognized, #39 Superpowers multi-level folders unmanageable, #45 re-install fails, wants update button, #42 Windows junction failures, #41 "fix" wiped all skills, #53 startup crash (FOREIGN KEY, M5 chip), #71 group by tool, #55 one-click Claude/Codex sync, #34 VS Code not detected / custom marketplace sources.

**tylergraydev/claude-code-tool-manager — only 2 open issues** (#252 interface zoom, #250 active-window dashboard). Its own `SUGGESTED_FEATURES.md` (read live 2026-12-07, https://github.com/tylergraydev/claude-code-tool-manager/blob/main/SUGGESTED_FEATURES.md) lists the missing pieces: GitHub token support (marketplace rate-limited to 60 req/hr anonymous), import/export configs as shareable JSON/YAML, MCP health monitoring, project templates, bulk operations, global search, MCP dependency management, config diff view, scheduled sync, keyboard shortcuts, theme toggle, notification center. (Note: README already claims Profiles and Usage Analytics, so the doc is partly stale.)

### 4. Harness coverage — full lists and gaps

**xingkongliang — 56 built-ins (verified live on skillsmanager.dev, "Show all 56 agents", 2026-12-07):** Cursor, Claude Code, OMP Agent, Codex, Grok, OpenCode, **Antigravity** (`~/.gemini/config/skills`), Amp, Kilo Code, Roo Code, Goose, Gemini CLI, GitHub Copilot, GitLab Duo, OpenClaw, Droid, Windsurf, TRAE IDE, Cline, Deep Agents, Firebender, Kimi Code CLI, Replit, Warp, Augment, IBM Bob, CodeBuddy, Command Code, Continue, Cortex Code, Crush, iFlow CLI, Junie, Kiro CLI, Kode, MCPJam, Mistral Vibe, Mux, Neovate, OpenHands, Pi, Pochi, Qoder, Qwen Code, TRAE CN, Zencoder, AdaL, Hermes Agent, QClaw, EasyClaw, AutoClaw, WorkBuddy, WorkBuddy AI, **DeepSeek Harness** (`~/.dsh/skills`), ZCode, MiniMax Code. Any other tool can be added as a custom tool by pointing at its folder — so coverage gaps are "not built-in / not auto-detected", not "impossible".

**Verified NOT built in (live finder search returned "No match. 0 of 56"):** **Paseo**, **Tetracode**, **T3**.
- **Paseo** (getpaseo/paseo, ~24k stars, Apache-2.0): multi-agent orchestrator daemon + desktop/mobile/web/CLI for Claude Code, Codex, Copilot, OpenCode, Pi, Antigravity, Muse Code; skills in `.agents/skills` + `.claude/skills`. Not covered as a built-in.
- **Tetracode:** ambiguous name. TeraCodeAI (teracode.ai) is a cloud PR-review agent platform with no local skills dir; Qualcomm's internal `tetracode` repo is unrelated. The closest real harness is **T3 Code** (pingdotgg/t3code, ~24.6k stars, "agent harness control surface" for Claude Code/Codex/Cursor/Grok/OpenCode/Antigravity via mobile/web/desktop) — also not built in.
- Also absent from the 56: Aider / AiderDesk (jiweiyeah #61), Amazon Q Developer, Zed, Void, PearAI, Devin, Muse Code, Xiaomi Mimo Code (#714), Qoder CN (#676), 灵畿湛卢Agent (#680).

**jiweiyeah — 32 tools** (Claude Code, Codex, Cursor, Gemini CLI, Windsurf, Trae, Cline, Augment, Goose "and many more"; exact list not enumerated in README). Gaps vs leader: 24 fewer built-ins; no Paseo/T3 either (no evidence); Aider-desk, VS Code, Kiro symlink issues reported.

**tylergraydev — 6 editors only:** Claude Code, OpenCode, Codex CLI, GitHub Copilot CLI, Cursor, Gemini CLI. No Windsurf, Antigravity, Pi, Kiro, etc. Skills sync is Claude-Code-centric.

**SkillDock (wanghuan9) — claimed 34 tools** (Claude Code, Cursor, Codex, Windsurf, Gemini CLI, GitHub Copilot "and more"), but the repo is gone (see §5), so its coverage is moot. yen0304/Skill-Dock (VS Code extension) covers Claude/Cursor/Codex formats; yiwen65/SkillDock is an MVP-stage side project.

### 5. Paywall / platform support

- **No paywall anywhere.** All four are free, MIT-licensed (xingkongliang: "Buy me a coffee" donations only; jiweiyeah: sponsors + Ko-fi; tylergraydev: MIT; SkillDock: MIT). No premium tier, no account, no telemetry (xingkongliang). A new entrant cannot differentiate on price — only on capability.
- **xingkongliang platforms:** macOS (Homebrew, .dmg arm64+x64, signed + notarized since v1.29), Windows x64 only (.exe/.msi, Scoop), Linux x64 + arm64 per README — but the website download section says "Linux 64-bit (x86_64) only" (discrepancy; ARM Linux builds may be release-only). Weak spots: **no Windows ARM**, **WSL symlink support missing** (#352), **no mobile** (Android requested, #692), Linux AppImage link bug (#708), macOS notarization fragility (#710).
- **jiweiyeah platforms:** macOS (ad-hoc signed, **not notarized** — Homebrew cask strips quarantine), Windows (junction fallback, no admin), Linux (.deb/.AppImage/.rpm; white-screen workaround `WEBKIT_DISABLE_COMPOSITING_MODE=1`). No backup/sync at all.
- **tylergraydev platforms:** macOS (Intel + Apple Silicon .dmg), Windows (.msi/.exe), Linux (.AppImage/.deb). No ARM builds mentioned.
- **SkillDock (wanghuan9): repo is 404.** Verified live in the research browser 2026-12-07 (GitHub "Page not found") and via index fetch. Last known state (secondary sources): ~611 stars, last updated 2026-10-03, releases v1.0.15 with **Windows + macOS only, no Linux build**. It appears deleted or privatized after Oct 2026 — treat as defunct; do not build a teardown on its README. The name is also fragmented across yen0304/Skill-Dock (VS Code extension), yiwen65/SkillDock (PolyForm Noncommercial, MVP), and chigwell/skilldock.io (registry + Python SDK).

### 6. Top differentiators for a new tool (ranked by apparent user demand)

1. **Proactive auto-trigger engine** — per-skill triggers (keywords/regex, file patterns, events) installed as hooks / prompt-injection so skills fire without slash commands, across tools. No incumbent does it; the DSH plugin proves it works and users of Claude Code already hand-roll it. Highest-leverage, most defensible gap.
2. **Per-tool + per-workspace sync-mode overrides with one-click conversion** — directly requested in #723 (newest issue, Dec 7, 2026), rooted in Antigravity (#653/#691), Xiaomi Mimo (#714), and the unconverted-targets bug (#654). Every new tool that rejects symlinks currently needs a hardcoded fix + release.
3. **Drift detection & auto-migration** — detect stale `skill_targets` when a built-in agent changes its skills path (or a user moves a folder) and repair on startup; show "installed but invisible" warnings. #718 is a silent-data-loss-class bug with no workaround except manual undeploy/redeploy.
4. **First-class Paseo + T3 Code (+ Aider, Amazon Q, Zed, Muse Code) support** — Paseo (~24k stars) and T3 Code (~24.6k stars) are the two fastest-growing harnesses and neither is a built-in in any of the four managers (verified 0/56). Paseo's shared `.agents/skills` dir also ties into #696.
5. **Real WSL support** — manage/symlink skills inside WSL from the Windows app (or a first-class WSL bridge), not "run a separate Linux CLI" (#352). Windows is where the symlink/junction pain concentrates (#621, #42, #714).
6. **Skill trust & marketplace quality signals** — security scanning of skill contents before install (jiweiyeah #33), download counts / ratings / sort in the marketplace (xingkongliang #580), verified publishers. Nobody does trust today; skills are arbitrary markdown + scripts.
7. **Team & enterprise sharing** — shared team libraries, private-repo marketplaces, role-based distribution (jiweiyeah #32); xingkongliang's sync is single-user GitHub-only. Also: scheduled/auto-update of skills (jiweiyeah #76) and an "update available" filter (#678).
8. **Install fidelity + mobile/headless** — preserve auxiliary files (`tools/`, scripts) on Git install (#471, currently breaks skills), direct-URL skill install (#673), skill rename (#715), multiple sources per tool (#701), and an Android companion / remote management (#692). tylergraydev's own list adds: config import/export, scheduled sync, MCP health checks.

### 7. Maintenance health — is the competitor actively maintained? (added 2026-12-07)

| Project | Verdict | Latest commit | Latest release | Release cadence (recent) | Issue responsiveness |
|---|---|---|---|---|---|
| **xingkongliang/skills-manager** | **Actively maintained** — code moving weekly; releases temporarily stalled | Dec 3, 2026 (docs); Dec 2, 2026 (code fixes #609, #711, #655) | **v1.44.0, Nov 12, 2026** (25 days ago) | 6 releases in 23 days: v1.43.0 Oct 21 → v1.43.1 Oct 27 → v1.43.2 Nov 1 → v1.43.3 Nov 3 → v1.43.4 Nov 10 → v1.44.0 Nov 12; 93 releases total | Median ~3.1 days (GitGenius, Nov 25 data); 77% of issues get a reply; 15 closed in 7 days. Concrete: #718 opened Dec 4 → fix PR #719 linked within 3 days (verified live). 210 open issues, 27 open PRs — large backlog, but triage is fast. |
| **jiweiyeah/Skills-Manager** | **Stalled / paused** | Sep 10, 2026 (docs only; last code Aug 25) | **v2.2.0, Aug 25, 2026** (~3.5 months ago) | Active Jul–Aug 2026 (v2.1.7 Jul 25 → v2.1.8 Aug 9 → v2.1.9 Aug 17 → v2.2.0 Aug 25), then stopped | Author replied Nov 2 to #76 (opened Oct 21): "最近一段时间在忙其他的" — "busy with other things lately". ~12-day reply there, but no code in ~88 days. |
| **tylergraydev/claude-code-tool-manager** | **Stale since May 2026** | May 17, 2026 (HEAD = v3.10.0 tag commit) | **v3.10.0, May 17, 2026** (~6.5 months ago) | Very active Mar–May 2026 (v3.6.0 Mar 23 → v3.7.1 Mar 31 → v3.7.2 Apr 3 → v3.8.0 Apr 9 → v3.8.2 Apr 13 → v3.8.3 Apr 15 → v3.8.4 Apr 20 → v3.9.0 May 4 → v3.9.1/v3.10.0 May 17), then stopped | Only 2 open issues, both filed after the last release (#250 Jun 8, #252 Jun 20, 2026). 14 open PRs. |
| **SkillDock (wanghuan9/skilldock)** | **Gone** | Last known Oct 3, 2026 | v1.0.15 (last known) | n/a | Repo returns GitHub 404 (verified live twice). |

**xingkongliang detail — why "active but release-stalled":**
- Commits: https://github.com/xingkongliang/skills-manager/commits/main — code commits Dec 2, 2026; Nov 22 (Antigravity copy fix #653/#691, sync-mode conversion #685, custom-agent icons #444); Nov 21, 14, 12, 10, 9, 3. Commits in every week of the last month.
- Releases: https://github.com/xingkongliang/skills-manager/releases — v1.44.0 (Nov 12) is latest, but a `chore: bump version to 1.45.0` commit landed Nov 14 with no matching release. The maintainer disclosed the reason in issue #710 (Dec 1, 2026), "Release notice: next release temporarily delayed (macOS notarization / Apple Developer account)". So the stall is a signing/account problem, not abandonment — but it is a real, current weakness: users have had no new binary for 25 days despite fixes landing (e.g. #718's fix PR #719), and macOS distribution depends on one person's Apple Developer account.
- Community health: multiple external contributors with merged PRs (ZhuYichuan, akushonkamen, vtxyer, haringuyendev, zhirogo, GoodScholar, Carlo1911, HengYangDS, drkraft, huaqian0226, huoguojun123, 12dxc) — not a single-contributor codebase, though releases hinge on the owner.

**Implication for a new entrant:** the main competitor is *not* going stale — it ships weekly and triages issues in days — so "out-maintain them" is not a viable differentiator on its own. The opening is narrower: (a) its release pipeline has a single point of failure (Apple notarization, #710); (b) all three smaller rivals *are* going stale (jiweiyeah paused, tylergraydev silent 6.5 months, SkillDock deleted), so their users are up for grabs; (c) the feature gaps in §6 are the real attack surface, and several already have fix PRs in flight (#719), so speed matters.

## Could not verify

- The remaining ~31 of xingkongliang's 56 agents beyond the README's named 25 were verified via the live website list (done above), but whether Paseo/T3 exist as *custom-tool presets* or in docs was not exhaustively searched — the live finder returned 0/56 for both, which is the operative test.
- wanghuan9/skilldock's exact fate (deleted vs. privatized vs. renamed) — only the 404 is verified; no redirect or announcement was found.
- jiweiyeah's exact 32-tool list — README does not enumerate it; only the headline tools are confirmed.
- Whether any incumbent has an *unadvertised* auto-trigger feature — none appears in any README, feature list, or issue; the claim rests on absence from those sources plus the DSH counter-example.
- tylergraydev "no commits since May 17" rests on repo HEAD == v3.10.0 tag commit (63b54d6) plus the releases page; the commits-page fetch did not render dates, so it was not independently confirmed from that page.

## Sources

- https://github.com/xingkongliang/skills-manager (README, issues) — read 2026-12-07, index + live
- https://skillsmanager.dev/ — verified live in research browser 2026-12-07 (full 56-agent list; Paseo/Tetracode/T3 searches → 0/56)
- https://github.com/xingkongliang/skills-manager/issues/723, /issues/718, /issues/708, /issues/352, /issues/621, /issues/580, /issues/562 — open issues
- https://github.com/xingkongliang/skills-manager/commits/main and /releases — read 2026-12-07 (maintenance check)
- https://github.com/xingkongliang/skills-manager/issues/710 (release delay notice)
- https://www.gitgenius.co/repos/xingkongliang/skills-manager (median response 3.1 days, 77% replied — secondary, data Nov 25, 2026)
- https://github.com/jiweiyeah/Skills-Manager (README + open issues, incl. #76) — read 2026-12-07
- https://github.com/jiweiyeah/Skills-Manager/commits/main and /releases/tag/v2.2.0 (verified live: released Aug 25, 2026)
- https://github.com/tylergraydev/claude-code-tool-manager (README + SUGGESTED_FEATURES.md, read live 2026-12-07; releases page verified live: v3.10.0 May 17, 2026)
- https://github.com/wanghuan9/skilldock — HTTP 404, verified live in research browser 2026-12-07
- https://socket.dev/npm/package/@existence001100/dsh-skills-manager (proactive activation counter-example)
- https://self.md/guides/auto-activating-skills/ (native trigger mechanisms)
- Paseo: https://github.com/getpaseo/paseo (via search results); T3 Code: pingdotgg/t3code (via search results)
- Notes files: notes/sources-01-06.md, notes/source-07-maintenance.md
