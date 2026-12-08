<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="design/logo/kit/ferrule-horizontal-reversed.svg">
    <img src="design/logo/kit/ferrule-horizontal.svg" alt="Ferrule" width="320">
  </picture>
</p>

# Ferrule

Ferrule is a Windows desktop app that lists every AI agent skill on your PC in one window and manages them across Claude Code, Codex, OpenCode, Antigravity and Paseo.

Each harness keeps skills in its own folder. Install a skill from a GitHub link a few times and you end up with the same folder copied into three places, with no way to tell which copy is current. Ferrule keeps one shared copy, links it into the harnesses you pick, and tells you when a link or copy has gone wrong.

It is built with Tauri 2, React and Rust. The release executable is about 7 MB, and everything runs locally with no account and no telemetry.

## What it does

- Scans every harness's skills folder and shows one library. Links are followed, so a skill linked into several harnesses appears once.
- Flags duplicates by name or by the hash of `SKILL.md`.
- Turns a skill on or off per harness. Turning it off removes the link and leaves the shared copy alone.
- Installs a skill from a GitHub link, a local folder, or a `.zip` or `.skill` archive. Files next to `SKILL.md` come along. The skill is checked for a `SKILL.md` before the install is reported as done.
- Chooses a link type per harness (junction, symlink or real copy) and converts between them. Antigravity ignores junctions, so it gets real copies by default.
- Checks every deployment Ferrule made against what is on disk, and repairs missing, broken, moved or stale ones. Repairs that overwrite files ask first.
- Loads the right skill without a slash command. See the next section.

## Auto-trigger

Harnesses differ in what they let an outside program do, so Ferrule treats them differently and says so on the Auto screen.

| Harness | Skills folder | What Ferrule can do |
| --- | --- | --- |
| Claude Code | `~/.claude/skills` | Adds one `UserPromptSubmit` hook to `~/.claude/settings.json`. A strong match loads the skill's text; a weaker one is only suggested. |
| OpenCode | `~/.config/opencode/skills` | Adds a small plugin to `~/.config/opencode/plugins/ferrule/`. It needs OpenCode 2. |
| Codex | `~/.codex/skills` and `~/.agents/skills` | No hook is available. Ferrule can add your keywords to a skill's description so Codex's own matching has more to work with. |
| Antigravity | `~/.gemini/config/skills` | Same as Codex. |
| Paseo | `.agents/skills` inside each project | Same as Codex. Paseo has no global folder, so it uses the shared `~/.agents/skills`. |

Matching is done by one small program, `ferrule-hook.exe`, so Claude Code and OpenCode behave the same way. You can write keywords, regular expressions and file patterns for each skill, mute a skill, and try a prompt on the Auto screen to see what would load. The hook never changes your prompt text, and if anything goes wrong it prints nothing and exits, so it cannot block a prompt.

Description sharpening edits a `SKILL.md` file, so it shows you the change first, saves a backup before writing, and can put the old description back. It uses only the keywords you wrote yourself.

## What Ferrule writes

Nothing happens until you ask for it. Scanning and previewing only read files. When you do ask, these are the places it writes:

- Skill folders: the links or copies you create by turning a skill on, converting it or installing it.
- `%APPDATA%\Ferrule`: settings, the record of deployments, trigger rules, sharpening records and backups.
- `~/.claude/settings.json`: one hook entry, with a `.ferrule-backup` made first. Your other hooks are not touched.
- `~/.config/opencode/plugins/ferrule/`: the plugin files, only when you switch OpenCode on.
- The `description` line of a `SKILL.md`, only when you apply a sharpening.

The only network use is fetching a skill when you install from a GitHub link.

## Status

Ferrule is at version 0.3 and has no release yet. It has only been run on Windows 11. The first three milestones are done: seeing your skills, managing them, and auto-trigger. Installers, an npm package and macOS and Linux builds come next.

You can build it from source today.

## Build and run

You need Node.js, pnpm, a Rust toolchain, and the Visual Studio 2022 Build Tools with the C++ workload.

```powershell
pnpm install
pnpm tauri dev
```

To build the executables:

```powershell
pnpm tauri build --no-bundle
```

This produces `ferrule.exe` and `ferrule-hook.exe` in `src-tauri/target/release`. Keep them in the same folder: the Auto screen refuses to switch anything on if it cannot find the hook next to the app. A cold release build takes several minutes.

To build the Windows installer, which carries the hook:

```powershell
pnpm build:app
```

The installer is written to `src-tauri/target/release/bundle/nsis`. It installs for the current user and needs no admin rights. Uninstalling removes the program and leaves `%APPDATA%\Ferrule` alone, so your settings and backups survive a reinstall. For an MSI instead, add `--bundles msi`. The MSI is not part of releases yet.

## Releases

Pushing a tag such as `v1.0.0` builds the Windows installer on GitHub and attaches it, with a checksum file, to a draft release. The tag has to match the version in `package.json`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json` and `npm/package.json`, or the run stops before building. You can also run the workflow by hand from the Actions tab to build without releasing.

The installer is not code signed, because there is no certificate yet. Windows SmartScreen will likely say it protected your PC the first time you run it. Choose More info, then Run anyway, if you trust the download. To check the file first, compare its hash with the one in `SHA256SUMS.txt` from the same release:

```powershell
Get-FileHash .\Ferrule_1.0.0_x64-setup.exe -Algorithm SHA256
```

Ferrule checks for updates when it starts, and you can check by hand in Settings. An update is a newer installer, signed with the project's updater key and checked against the public key inside the app before it runs. Only published releases are offered. A build without the updater key, such as one you make yourself, says it cannot update itself. To turn signing on for releases, generate a key pair with `pnpm tauri signer generate -w ~/.tauri/ferrule.key`, store the private key and its password as the `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` repository secrets, and put the public key in `src-tauri/tauri.updater.conf.json`. The release workflow then also uploads a `.sig` file and `latest.json`.

Publishing the draft release also publishes the `ferrule` npm package for the same version, from `npm/`. The package holds no app. `npx ferrule install` downloads the installer from that release, checks it against `SHA256SUMS.txt` and runs it, and `npx ferrule` starts the installed app. The publish job uses npm trusted publishing, so no npm token is stored in the repository, and it stops if the release is missing the installer or the checksum file. npm only lets a trusted publisher be added to a package that already exists, so the first version has to be published by hand. After that, add the trusted publisher on npmjs.com with the workflow file `npm-publish.yml` and tick `npm publish` as an allowed action. The job skips any version that is already on npm. Running it by hand from the Actions tab does a dry run.

## Tests

```powershell
pnpm test
npx tsc --noEmit
cd src-tauri
cargo test --lib
```

The Rust tests build fake harness folders in temporary directories, so they never touch your real skills. For a full run of the app, start the release exe with `USERPROFILE`, `APPDATA` and `LOCALAPPDATA` pointed at a throwaway folder. Ferrule reads all three, so it works entirely inside that folder.

## Design docs

- [`docs/PLAN.md`](docs/PLAN.md): the plan, step by step, and the spikes that settled the open questions.
- [`docs/SDD.md`](docs/SDD.md): what the app must do.
- [`docs/TDD.md`](docs/TDD.md): how it is built, with notes on each milestone.
- [`spikes/RESULTS.md`](spikes/RESULTS.md): the raw results of the five spikes.
- [`research/competitor-teardown.md`](research/competitor-teardown.md): how Ferrule differs from existing skill managers.

## Roadmap

- 0.1 See: scan, library and duplicates. Done.
- 0.2 Manage: install, per-harness toggles, link modes, drift detection. Done.
- 0.3 Auto: auto-trigger for Claude Code and OpenCode, description sharpening for the rest. Done.
- 1.0 Ship: GitHub Releases for Windows, macOS and Linux, an npm package, an updater, and the hook bundled into the installer.
- 1.1 Trust: a security scan before install, and quality signals for skills found online.

## License

MIT. See [`LICENSE`](LICENSE).
