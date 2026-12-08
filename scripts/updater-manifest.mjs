// Writes latest.json, the file the in-app updater reads from the newest GitHub release.
// Usage: node scripts/updater-manifest.mjs <version> <path to setup.exe.sig> <output path> [notes]
import { readFileSync, writeFileSync } from "node:fs";
import { pathToFileURL } from "node:url";

const REPO = "AK-Lmn/ferrule";
const SEMVER = /^\d+\.\d+\.\d+(?:-[0-9A-Za-z.]+)?$/;

/** The updater manifest for one Windows x64 NSIS release. */
export function buildManifest({ version, signature, pubDate = new Date(), notes }) {
  if (!SEMVER.test(version ?? "")) throw new Error(`not a SemVer version: ${JSON.stringify(version)}`);
  const sig = (signature ?? "").trim();
  if (!sig) throw new Error("the signature is empty; the .sig file from the signed build is needed");
  const manifest = { version };
  if (notes) manifest.notes = notes;
  manifest.pub_date = pubDate.toISOString();
  manifest.platforms = {
    "windows-x86_64": {
      signature: sig,
      url: `https://github.com/${REPO}/releases/download/v${version}/Ferrule_${version}_x64-setup.exe`,
    },
  };
  return manifest;
}

function main() {
  const [version, sigPath, out, notes] = process.argv.slice(2);
  if (!version || !sigPath || !out) {
    console.error("usage: node scripts/updater-manifest.mjs <version> <setup.exe.sig> <latest.json> [notes]");
    process.exit(2);
  }
  const manifest = buildManifest({ version, signature: readFileSync(sigPath, "utf8"), notes });
  writeFileSync(out, `${JSON.stringify(manifest, null, 2)}\n`);
  console.log(`wrote ${out} for ${version}`);
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) main();
