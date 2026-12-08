// Pure helpers for the Ferrule npm wrapper: where a release lives, how to check a download, where the app is installed.
import { createHash } from "node:crypto";
import { win32 } from "node:path";

export const REPO = "AK-Lmn/ferrule";
const VERSION = /^\d+\.\d+\.\d+(?:-[0-9A-Za-z.]+)?$/;

function checkVersion(version) {
  if (typeof version !== "string" || !VERSION.test(version)) {
    throw new Error(`not a usable version: ${JSON.stringify(version)}`);
  }
  return version;
}

/** The file name Tauri gives the NSIS installer. */
export function installerName(version) {
  return `Ferrule_${checkVersion(version)}_x64-setup.exe`;
}

/** Download links for the installer and its checksum list on the release tagged v<version>. */
export function releaseUrls(version) {
  const base = `https://github.com/${REPO}/releases/download/v${checkVersion(version)}`;
  return { installer: `${base}/${installerName(version)}`, sums: `${base}/SHA256SUMS.txt` };
}

/** `sha256sum` output as a Map of file name to lowercase hash. Lines that are not checksums are skipped. */
export function parseSums(text) {
  const sums = new Map();
  for (const line of text.split(/\r?\n/)) {
    const m = line.match(/^([0-9a-fA-F]{64}) [ *](.+)$/);
    if (m) sums.set(m[2].trim(), m[1].toLowerCase());
  }
  return sums;
}

export function sha256Hex(bytes) {
  return createHash("sha256").update(bytes).digest("hex");
}

/** Compare a download with the checksum list. `{ ok: true }` or `{ ok: false, reason }`. */
export function verifyDownload(bytes, name, sums) {
  const want = sums.get(name);
  if (!want) return { ok: false, reason: `the checksum list has no checksum for ${name}` };
  const got = sha256Hex(bytes);
  if (got !== want) {
    return { ok: false, reason: `the download does not match its checksum (expected ${want}, got ${got})` };
  }
  return { ok: true };
}

/** Where the per-user installer puts ferrule.exe, or null when the profile folders are unknown. */
export function installedExe(env) {
  const local = env.LOCALAPPDATA || (env.USERPROFILE ? win32.join(env.USERPROFILE, "AppData", "Local") : null);
  return local ? win32.join(local, "Ferrule", "ferrule.exe") : null;
}
