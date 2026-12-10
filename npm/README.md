# @aklmnz/ferrule

This package installs and starts [Ferrule](https://github.com/AK-Lmn/ferrule), a Windows desktop app that lists the AI agent skills installed for Claude Code, Codex, OpenCode, Antigravity and Paseo in one library.

The app itself is not in this package. The package downloads the Windows installer from the GitHub release that matches its own version.

## Use

```
npx @aklmnz/ferrule install
npx @aklmnz/ferrule
```

If you install the package globally with `npm install -g @aklmnz/ferrule`, the command is plain `ferrule`, so `ferrule install` and `ferrule` do the same as the lines above.

`install` downloads `Ferrule_<version>_x64-setup.exe` and `SHA256SUMS.txt` from the release tagged `v<version>`, checks the installer against the list, and runs it. Add `--silent` to install with no installer window. The installer is per user and needs no admin rights.

With no command, it starts the installed app from `%LOCALAPPDATA%\Ferrule`, the installer's default folder. If the app is not there, it tells you to run `install` first. If you chose another folder during setup, start Ferrule from the Start menu instead.

`--version` prints the version and `--help` lists the commands.

## What to know

Ferrule runs on Windows 11 only. On other systems the command prints a message and exits.

The checksum list comes from the same GitHub release as the installer. It catches a broken or truncated download. It does not protect against a release that was replaced on GitHub.

The installer is not code signed yet, so Windows SmartScreen may warn the first time it runs.

Nothing runs when you install this package. The download only happens when you run `install`.

The package is published under a scope because npm does not accept the bare name `ferrule`, which it considers too close to an existing package.

## License

MIT
