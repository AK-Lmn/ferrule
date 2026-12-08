# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

Ferrule is a Tauri 2 desktop app. Its interface is a React web view inside a native Windows window, so web conventions apply, plus desktop expectations: keyboard use, a resizable window, no hover-only controls.

## Users

Developers who run several AI coding agents ("harnesses") on one Windows PC: Claude Code, Codex, OpenCode, Antigravity and Paseo. The maintainer has around 250 skills spread over five harnesses. They open Ferrule mostly to see what they have: browse and search the whole library, then act on what they find.

## Product Purpose

Each harness keeps agent skills in its own folder, so the same skill ends up copied in several places with no way to tell which copy is current. Ferrule shows every skill on the PC in one library, keeps one shared copy, links it into the harnesses the user picks, and reports when a link or copy has gone wrong. Success is the user trusting the library view as the true picture of their skills.

## Positioning

One local library across every harness, with real links (junction, symlink or copy) chosen per harness, drift checks against what is on disk, and auto-trigger hooks for harnesses that allow them. No account, no telemetry, no cloud.

## Operating Context

Opened occasionally, often after installing skills from GitHub links or noticing an agent loading the wrong thing. A session is browsing and searching the library, spotting duplicates and invisible skills, toggling a skill on or off per harness, and sometimes installing, setting up auto-trigger rules, sharpening descriptions or repairing drift.

## Capabilities and Constraints

- Screens: library (stats, harness filter, search, duplicates filter, skill rows with per-harness toggles and link conversion), drift repair, install, auto-trigger, description sharpening, settings, updates.
- Terms: harness, skill, shared folder, link mode (junction, symlink, real copy), duplicate, invisible, drift, deployment.
- A skill row must show its name, description, duplicate and invisible state, and its state in every harness at once.
- Scanning and previewing only read. Anything that writes is an explicit user action.
- Windows 11 only so far; macOS and Linux are planned.

## Brand Commitments

- Name: Ferrule.
- Logo kit in `design/logo/kit` (symbol, wordmark, lockups, app icons). The logo's brass `#C9801E` is not binding for the app UI; the user left the UI colour open.
- Voice: plain, factual, short. Says exactly what it will write and where.

## Evidence on Hand

Real data on the maintainer's machine: 251 skills, 5 harnesses, 49 duplicate groups, 11 invisible skills. No testimonials, customers or benchmarks exist; none may be invented.

## Product Principles

- The library is the truth: what the screen shows must match what is on disk.
- Reading is free, writing is explicit: every change says what it touches before it happens.
- Every harness at a glance: a skill's state across all harnesses is visible without opening anything.
- Local and quiet: no account, no telemetry, no network beyond installs and update checks.

## Accessibility & Inclusion

Keyboard operable throughout, visible focus, contrast that holds for long reading sessions, nothing conveyed by colour alone.
