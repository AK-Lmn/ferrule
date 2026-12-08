// Release guard: the four version fields (app, Rust crate, Tauri config, npm wrapper) must agree, and a release tag must be "v" plus that version.
// The pure functions are tested; the bottom of the file is the command line the workflow runs.
import { readFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

/** The `version` of the [package] section in a Cargo.toml, or null. */
export function cargoVersion(text) {
  let inPackage = false;
  for (const line of text.split(/\r?\n/)) {
    const section = line.match(/^\s*\[([^\]]+)\]\s*$/);
    if (section) {
      inPackage = section[1].trim() === "package";
      continue;
    }
    if (inPackage) {
      const m = line.match(/^\s*version\s*=\s*"([^"]+)"/);
      if (m) return m[1];
    }
  }
  return null;
}

/** A list of plain-language problems. Empty means the release can go ahead. */
export function checkVersions({ tag, packageJson, cargoToml, tauriConf, npmPackageJson }) {
  const found = {
    "package.json": packageJson?.version ?? null,
    "src-tauri/Cargo.toml": cargoVersion(cargoToml ?? ""),
    "src-tauri/tauri.conf.json": tauriConf?.version ?? null,
    "npm/package.json": npmPackageJson?.version ?? null,
  };
  const problems = [];
  for (const [file, v] of Object.entries(found)) {
    if (!v) problems.push(`${file} has no version`);
  }
  const present = Object.entries(found).filter(([, v]) => v);
  const counts = new Map();
  for (const [, v] of present) counts.set(v, (counts.get(v) ?? 0) + 1);
  if (counts.size > 1) {
    // Name the files that differ from the most common version.
    const common = [...counts.entries()].sort((a, b) => b[1] - a[1])[0][0];
    for (const [file, v] of present) {
      if (v !== common) problems.push(`${file} says ${v} but the other files say ${common}`);
    }
  }
  if (tag) {
    const name = tag.replace(/^refs\/tags\//, "");
    if (!name.startsWith("v")) {
      problems.push(`tag ${name} must start with v, as in v1.0.0`);
    } else {
      const want = name.slice(1);
      for (const [file, v] of present) {
        if (v !== want) problems.push(`tag ${name} wants version ${want} but ${file} says ${v}`);
      }
    }
  }
  return problems;
}

function main() {
  const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
  const read = (rel) => readFileSync(join(root, rel), "utf8");
  const problems = checkVersions({
    tag: process.argv[2] || undefined,
    packageJson: JSON.parse(read("package.json")),
    cargoToml: read("src-tauri/Cargo.toml"),
    tauriConf: JSON.parse(read("src-tauri/tauri.conf.json")),
    npmPackageJson: JSON.parse(read("npm/package.json")),
  });
  if (problems.length) {
    for (const p of problems) console.error(`version check: ${p}`);
    process.exit(1);
  }
  console.log("version check: ok");
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) main();
