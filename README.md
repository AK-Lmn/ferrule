<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="design/logo/kit/ferrule-horizontal-reversed.svg">
    <img src="design/logo/kit/ferrule-horizontal.svg" alt="Ferrule" width="320">
  </picture>
</p>

# Ferrule

Ferrule is a Windows desktop app that shows every AI agent skill on your PC in one window and manages them across Claude Code, Codex, OpenCode, Antigravity and Paseo.

![The Ferrule library: 30 skills in one list, with a column per harness showing where each skill is linked, copied or turned off](docs/library.png)

Each harness keeps skills in its own folder. Install the same skill a few times and you end up with copies in three places and no way to tell which one is current. Ferrule keeps one shared copy, links it into the harnesses you choose, and tells you when a link or copy has gone wrong.

Everything runs locally, with no account and no telemetry. The app is built with Tauri 2, React and Rust and is about 7 MB. So far it has only been run on Windows 11.

## Install

Download `Ferrule_<version>_x64-setup.exe` from [Releases](https://github.com/AK-Lmn/ferrule/releases) and run it, or use npm:

```powershell
npx @aklmnz/ferrule install
```

That downloads the installer from the matching GitHub release, checks it against the release's `SHA256SUMS.txt` and runs it. Afterwards `npx @aklmnz/ferrule` starts the app. The npm package holds no app code and runs nothing at install time.

The installer sets Ferrule up for the current user and needs no admin rights. It is not code signed yet, so Windows SmartScreen will probably warn you the first time. Choose More info, then Run anyway, if you trust the download. To check the file first, compare its hash with the one in `SHA256SUMS.txt`:

```powershell
Get-FileHash .\Ferrule_1.0.0_x64-setup.exe -Algorithm SHA256
```

Ferrule checks for a newer version when it starts, and Settings has a Check for updates button. Updates are signed, and the app checks the signature against a public key built into it before running the new installer. Only published releases are offered.

Uninstalling removes the program and leaves `%APPDATA%\Ferrule` alone, so your settings and backups survive a reinstall.

## What it does

- Scans every harness's skills folder and shows one library. Links are followed, so a skill linked into several harnesses appears once.
- Flags duplicates by name or by the hash of `SKILL.md`.
- Turns a skill on or off per harness. Turning it off removes the link and leaves the shared copy alone.
- Installs a skill from a GitHub link, a local folder, or a `.zip` or `.skill` archive. Files next to `SKILL.md` come along, and the install only counts as done once the `SKILL.md` is in place.
- Chooses a link type per harness (junction, symlink or real copy) and converts between them. Antigravity ignores junctions, so it gets real copies by default.
- Checks every deployment Ferrule made against what is on disk, and repairs missing, broken, moved or stale ones. Repairs that would overwrite files ask first.
- Loads the right skill without a slash command, as described below.

## Auto-trigger

Harnesses differ in what they let an outside program do, so Ferrule handles each one differently and says so on the Auto screen.

| Harness | Skills folder | What Ferrule can do |
| --- | --- | --- |
| Claude Code | `~/.claude/skills` | Adds one `UserPromptSubmit` hook to `~/.claude/settings.json`. A strong match loads the skill's text; a weaker one is only suggested. |
| OpenCode | `~/.config/opencode/skills` | Adds a small plugin to `~/.config/opencode/plugins/ferrule/`. It needs OpenCode 2. |
| Codex | `~/.codex/skills` and `~/.agents/skills` | No hook is available. Ferrule can add your keywords to a skill's description so Codex's own matching has more to work with. |
| Antigravity | `~/.gemini/config/skills` | Same as Codex. |
| Paseo | `.agents/skills` inside each project | Same as Codex. Paseo has no global folder, so it uses the shared `~/.agents/skills`. |

One small program, `ferrule-hook.exe`, does the matching for both Claude Code and OpenCode, so they behave the same way. You can give each skill keywords, regular expressions and file patterns, mute a skill, and try a prompt on the Auto screen to see what would load. The hook never changes your prompt. If anything goes wrong it prints nothing and exits, so it cannot block a prompt.

Description sharpening edits a `SKILL.md`, so it shows you the change first, saves a backup before writing, and can put the old description back. It only uses keywords you wrote yourself.

## Command line

The installer also puts `ferrule-cli.exe` next to the app, so you or an agent can manage skills from a terminal:

```powershell
ferrule-cli scan            # each harness, whether it is on this PC, and how many skills it has
ferrule-cli list            # every skill and the harnesses it is on
ferrule-cli list --harness codex
ferrule-cli doctor          # broken deployments, duplicate skills and unreadable folders
ferrule-cli enable pdf --harness claude-code --dry-run
ferrule-cli disable pdf --harness claude-code
ferrule-cli install owner/repo --skill skills/pdf --harness claude-code --harness codex
```

`enable`, `disable` and `install` go through the same checks as the app. They will not overwrite a different skill with the same name, turn off a skill whose only copy sits in that harness, or create a harness folder for a tool that is not installed. Add `--dry-run` to run those checks and see what would change without changing anything. A skill can be named as in `list`, or by its full folder path when two skills share a name.

The repo also holds an agent skill, [`skills/ferrule`](skills/ferrule/SKILL.md), that teaches Claude Code, Codex and other agents to use `ferrule-cli`: read first, dry-run every change, and ask before making it. Install it with Ferrule:

```powershell
ferrule-cli install AK-Lmn/ferrule --harness claude-code
```

Add `--json` for output a script can parse. Every JSON reply has `"schema": 1`, and fields are only ever added to it. Exit codes:

| Code | Meaning |
| --- | --- |
| 0 | Done, nothing wrong. |
| 1 | `doctor` found something to fix, or `install` (or its dry run) could not turn the skill on in every harness you named. |
| 2 | The command line was wrong. |
| 3 | Ferrule could not run, for example because its settings file is not valid JSON. |
| 4 | The change was refused or failed. The message says why, and what if anything changed. |

## What Ferrule writes

Nothing changes until you ask. Scanning and previewing only read files. When you do ask, Ferrule writes to these places:

- Skill folders: the links or copies you create by turning a skill on, converting it or installing it.
- `%APPDATA%\Ferrule`: settings, the record of deployments, trigger rules, sharpening records and backups.
- `~/.claude/settings.json`: one hook entry, after making a `.ferrule-backup` copy. Your other hooks are left alone.
- `~/.config/opencode/plugins/ferrule/`: the plugin files, only when you switch OpenCode on.
- The `description` line of a `SKILL.md`, only when you apply a sharpening.

Ferrule goes online for two things: fetching a skill when you install from a GitHub link, and asking GitHub whether a newer release exists.

## Build from source

You need Node.js, pnpm, a Rust toolchain, and the Visual Studio 2022 Build Tools with the C++ workload.

```powershell
pnpm install
pnpm tauri dev
```

To build the executables:

```powershell
pnpm tauri build --no-bundle
```

This writes `ferrule.exe`, `ferrule-hook.exe` and `ferrule-cli.exe` to `src-tauri/target/release`. Keep them in the same folder, because the Auto screen refuses to switch anything on if it cannot find the hook next to the app. A cold release build takes several minutes.

To build the Windows installer, which carries the hook:

```powershell
pnpm build:app
```

The installer goes to `src-tauri/target/release/bundle/nsis`. Add `--bundles msi` for an MSI, which is not part of releases yet. A build made this way has no updater key, so it cannot update itself.

## Tests

```powershell
pnpm test
npx tsc --noEmit
cd src-tauri
cargo test --lib
```

The Rust tests build fake harness folders in temporary directories, so they never touch your real skills. To try the whole app without touching them either, start the release exe with `USERPROFILE`, `APPDATA` and `LOCALAPPDATA` pointed at a throwaway folder. Ferrule reads all three, so it stays inside that folder.

## Releasing

Pushing a tag such as `v1.0.0` builds the Windows installer on GitHub and attaches it to a draft release with `SHA256SUMS.txt`, the updater signature and `latest.json`. The tag has to match the version in `package.json`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json` and `npm/package.json`, or the run stops before building. Running the workflow by hand from the Actions tab builds everything without touching a release.

Publishing the draft is what ships it. Installed copies start offering the update, because they read `latest.json` from the newest published release, and the npm workflow publishes the `ferrule` package for the same version.

The build signs the installer with the `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` repository secrets. The matching public key is in `src-tauri/tauri.updater.conf.json`. If only one side is set up, the run stops instead of shipping an installer the app cannot check. Keep a backup of the private key and its password outside the repository: without them, installed copies can never update again.

The npm package is published with npm trusted publishing, so there is no npm token in the repository. npm only lets a trusted publisher be added to a package that already exists, so the first version has to be published by hand with `npm publish --access public` in `npm/`, after that version's GitHub release is public. Then add the trusted publisher on npmjs.com with the workflow file `npm-publish.yml`, and tick `npm publish` as an allowed action. After that the workflow skips any version already on npm, sends pre-releases to the `next` tag, and does a dry run when started by hand.

## Roadmap

- 0.1 See: scan, library and duplicates. Done.
- 0.2 Manage: install, per-harness toggles, link modes, drift detection. Done.
- 0.3 Auto: auto-trigger for Claude Code and OpenCode, description sharpening for the rest. Done.
- 1.0 Ship: in progress. The Windows installer with the hook bundled, the npm package and the updater are built. macOS and Linux builds come next.
- 1.1 Trust: a security scan before install, and quality signals for skills found online.

## License

MIT. See [`LICENSE`](LICENSE).
