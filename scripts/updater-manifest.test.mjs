import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { buildManifest } from "./updater-manifest.mjs";

const sig = "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIHRhdXJpIHNlY3JldCBrZXkK";
const when = new Date("2026-12-08T15:00:00Z");

describe("updater manifest (latest.json)", () => {
  it("points the Windows x64 entry at the installer on the release for that version", () => {
    const m = buildManifest({ version: "1.0.0", signature: sig, pubDate: when });
    expect(m.version).toBe("1.0.0");
    expect(Object.keys(m.platforms)).toEqual(["windows-x86_64"]);
    expect(m.platforms["windows-x86_64"]).toEqual({
      signature: sig,
      url: "https://github.com/AK-Lmn/ferrule/releases/download/v1.0.0/Ferrule_1.0.0_x64-setup.exe",
    });
  });
  it("uses the .sig file's content, with the trailing newline trimmed", () => {
    const m = buildManifest({ version: "1.0.0", signature: `${sig}\r\n`, pubDate: when });
    expect(m.platforms["windows-x86_64"].signature).toBe(sig);
  });
  it("writes pub_date in RFC 3339", () => {
    expect(buildManifest({ version: "1.0.0", signature: sig, pubDate: when }).pub_date).toBe("2026-12-08T15:00:00.000Z");
  });
  it("includes notes only when given", () => {
    expect(buildManifest({ version: "1.0.0", signature: sig, pubDate: when })).not.toHaveProperty("notes");
    expect(buildManifest({ version: "1.0.0", signature: sig, pubDate: when, notes: "Fixes" }).notes).toBe("Fixes");
  });
  it("refuses an empty signature, since the app would reject the update anyway", () => {
    expect(() => buildManifest({ version: "1.0.0", signature: " \n", pubDate: when })).toThrow(/signature/);
  });
  it("refuses a version that is not SemVer", () => {
    for (const bad of ["1.0", "v1.0.0", "1.0.0/x", ""]) {
      expect(() => buildManifest({ version: bad, signature: sig, pubDate: when }), bad).toThrow(/version/);
    }
  });
});

describe("command line", () => {
  it("reads the .sig file and writes latest.json", () => {
    const dir = mkdtempSync(join(tmpdir(), "ferrule-manifest-"));
    const sigPath = join(dir, "Ferrule_1.2.3_x64-setup.exe.sig");
    const out = join(dir, "latest.json");
    writeFileSync(sigPath, `${sig}\n`);
    execFileSync(process.execPath, ["scripts/updater-manifest.mjs", "1.2.3", sigPath, out]);
    const m = JSON.parse(readFileSync(out, "utf8"));
    expect(m.version).toBe("1.2.3");
    expect(m.platforms["windows-x86_64"].signature).toBe(sig);
    expect(m.platforms["windows-x86_64"].url).toMatch(/\/v1\.2\.3\/Ferrule_1\.2\.3_x64-setup\.exe$/);
    expect(Number.isNaN(Date.parse(m.pub_date))).toBe(false);
  });
});
