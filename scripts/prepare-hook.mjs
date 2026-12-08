// Builds ferrule-hook in release mode and copies it where Tauri expects a sidecar, so the installer
// carries it and puts ferrule-hook(.exe) next to ferrule(.exe). Run before `tauri build` (see package.json).
import { execFileSync } from "node:child_process";
import { copyFileSync, mkdirSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { builtHookName, hostTriple, sidecarName } from "./sidecar.mjs";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const manifest = join(root, "src-tauri", "Cargo.toml");
const run = (cmd, args) => execFileSync(cmd, args, { encoding: "utf8", stdio: ["ignore", "pipe", "inherit"] });

const triple = process.env.TAURI_ENV_TARGET_TRIPLE || hostTriple(run("rustc", ["-vV"]));
const buildArgs = ["build", "--release", "--bin", "ferrule-hook", "--manifest-path", manifest];
if (process.env.TAURI_ENV_TARGET_TRIPLE) buildArgs.push("--target", triple);
execFileSync("cargo", buildArgs, { stdio: "inherit" });

// Cargo's target folder can be moved with CARGO_TARGET_DIR, so ask it where it is.
const targetDir = JSON.parse(run("cargo", ["metadata", "--format-version", "1", "--no-deps", "--manifest-path", manifest])).target_directory;
const built = join(targetDir, ...(process.env.TAURI_ENV_TARGET_TRIPLE ? [triple] : []), "release", builtHookName(triple));

const out = join(root, "src-tauri", "binaries");
mkdirSync(out, { recursive: true });
const dest = join(out, sidecarName(triple));
copyFileSync(built, dest);
console.log(`ferrule-hook ready for bundling: ${dest}`);
