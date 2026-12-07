# Spike results (2026-12-08)

## Spike 1 - harness paths (Windows 11)
| Harness | Skills dir | Sees test skill? | How verified |
|---|---|---|---|
| Claude Code | ~/.claude/skills | PASS, hot-reloaded in running session | skill appeared in session skill list |
| Codex 0.174 | ~/.codex/skills (also ~/.agents/skills) | PASS | `codex debug prompt-input` lists it (model answered NONE: model error, not a path error) |
| OpenCode 2.4.4 | ~/.config/opencode/skills | PASS | `opencode run` returned the code word |
| Antigravity CLI (agy 1.5.25) | ~/.gemini/config/skills | PASS | `agy -p` returned code word |
| Antigravity legacy | ~/.gemini/antigravity/skills | FAIL (invisible) | agy returned NONE; 11 skills still sit here, stale |
| Paseo 0.19.2 | no global dir; project .agents/skills | PASS (project level) | `paseo run` antigravity + codex providers saw it; project .claude/skills not seen |
| T3 Code / Tetracode | skipped per user | - | app binary missing, no Tetracode trace |

## Spike 2 - links (Dev Mode ON, not elevated)
symlink OK, junction OK (PowerShell, Node). Win32 CreateSymbolicLink without the unprivileged flag fails 1314 (simulates Dev Mode OFF): junction fallback required. rmdir on a link leaves the target intact.
Dev Mode OFF not tested directly (system setting, needs admin).

## Spike 3 - Claude Code hook (PASS)
Isolated project, project-level UserPromptSubmit hook (Node matcher), bundled claude.exe 2.1.335 with `-p --setting-sources project`.
Matching prompt ("quokka") returned the body-only code word; control prompt returned UNKNOWN; hook.log showed matched=1 / matched=0.
Real ~/.claude/settings.json untouched. npm `claude` on PATH is broken (missing native win32-x64 package).

## Spike 4 - links in Antigravity / Paseo (FAIL for Antigravity junctions)
| Where | symlink | junction | copy |
|---|---|---|---|
| agy global (~/.gemini/config/skills) | OK | **NOT seen** (3 runs) | OK |
| Paseo project .agents/skills via antigravity provider | **NOT seen** | **NOT seen** | OK |
| Paseo project .agents/skills via codex provider | OK | OK | OK |
| Codex global (prompt-input) | OK | OK | OK |
| OpenCode global | OK | OK | OK |
Antigravity needs real copies (or global symlinks only). Same trap as competitor #653/#691.

## Spike 5 - Tauri build (PASS after installing VS 2022 Build Tools 17.14 + C++ workload via winget)
Initial failure: `link.exe` missing. After install: trivial cargo build links and runs.
Throwaway Tauri 2.13 + React/TS app: `pnpm tauri build` OK in 6m15s cold (423s total incl. WiX/NSIS downloads).
Outputs: app exe 4.41 MB, .msi 2.11 MiB, NSIS setup 1.44 MiB.
Runtime (hello-world): window visible in 0.28s. RAM: app exe 25 MB, but WebView2 children bring total to ~170 MB private / ~350 MB working set.
=> "RAM in the tens of MB" in the plan is not achievable with WebView2; realistic target is ~150-200 MB, still well under Electron.
NOT tested: installing the .msi (per-machine, needs UAC) on this PC. NSIS setup could be tested per-user with no admin.

### Spike 5 addendum - installers tested (PASS)
NSIS setup: silent /S install in 5s, per-user, no UAC, to %LOCALAPPDATA%\tauri-probe (4.4 MB exe + uninstall.exe), Start Menu shortcut + HKCU uninstall entry, app launched with window, uninstall left only the WebView2 data dir (com.spike.probe), removed.
MSI: installed with elevated msiexec (UAC), exit 0, to %LOCALAPPDATA%\tauri-probe, app launched with window. Non-elevated `msiexec /x` FAILED with 1603 and left files + registry + Start Menu entries; the same uninstall run elevated succeeded and left nothing. Not tested: a non-elevated MSI install. Takeaway: the MSI uninstall needs admin when installed elevated; NSIS per-user is the smoother Windows path.
Test app and installers deleted afterwards (scratch only).

