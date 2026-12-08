import { describe, expect, it } from "vitest";
import { createHash } from "node:crypto";
import { installedExe, installerName, parseSums, releaseUrls, sha256Hex, verifyDownload } from "./release.mjs";

const bytes = Buffer.from("not really an installer");
const hash = createHash("sha256").update(bytes).digest("hex");

describe("release names", () => {
  it("names the installer the way Tauri does", () => {
    expect(installerName("1.0.0")).toBe("Ferrule_1.0.0_x64-setup.exe");
  });
  it("points at the GitHub release for the tag v plus the version", () => {
    expect(releaseUrls("1.0.0")).toEqual({
      installer: "https://github.com/AK-Lmn/ferrule/releases/download/v1.0.0/Ferrule_1.0.0_x64-setup.exe",
      sums: "https://github.com/AK-Lmn/ferrule/releases/download/v1.0.0/SHA256SUMS.txt",
    });
  });
  it("refuses a version that is not plain numbers, so a URL cannot be bent", () => {
    for (const bad of ["", "1.0", "v1.0.0", "1.0.0/../x", "1.0.0 ", "1.0.0-beta.1\n"]) {
      expect(() => releaseUrls(bad), JSON.stringify(bad)).toThrow(/version/i);
    }
  });
  it("accepts a pre-release suffix", () => {
    expect(releaseUrls("1.2.3-rc.1").installer).toContain("/v1.2.3-rc.1/Ferrule_1.2.3-rc.1_x64-setup.exe");
  });
});

describe("checksums", () => {
  it("reads sha256sum style lines, with CRLF and the binary marker", () => {
    const text = `${hash}  Ferrule_1.0.0_x64-setup.exe\r\n${"a".repeat(64)} *other.zip\r\n\r\n`;
    const sums = parseSums(text);
    expect(sums.get("Ferrule_1.0.0_x64-setup.exe")).toBe(hash);
    expect(sums.get("other.zip")).toBe("a".repeat(64));
  });
  it("lowercases hashes and ignores lines that are not checksums", () => {
    const sums = parseSums(`${hash.toUpperCase()}  a.exe\nnot a checksum line\n`);
    expect(sums.get("a.exe")).toBe(hash);
    expect(sums.size).toBe(1);
  });
  it("hashes bytes with SHA-256", () => {
    expect(sha256Hex(bytes)).toBe(hash);
  });
  it("passes when the hash matches", () => {
    expect(verifyDownload(bytes, "a.exe", new Map([["a.exe", hash]]))).toEqual({ ok: true });
  });
  it("fails and says why when the hash differs", () => {
    const r = verifyDownload(bytes, "a.exe", new Map([["a.exe", "b".repeat(64)]]));
    expect(r.ok).toBe(false);
    expect(r.reason).toMatch(/does not match/);
  });
  it("fails when the checksum file has no line for the installer", () => {
    const r = verifyDownload(bytes, "a.exe", new Map([["other.exe", hash]]));
    expect(r.ok).toBe(false);
    expect(r.reason).toMatch(/no checksum/);
  });
});

describe("where the app lives", () => {
  it("is Ferrule under LOCALAPPDATA, which is where the per-user installer puts it", () => {
    expect(installedExe({ LOCALAPPDATA: String.raw`C:\Users\a\AppData\Local` })).toBe(String.raw`C:\Users\a\AppData\Local\Ferrule\ferrule.exe`);
  });
  it("falls back to the profile folder when LOCALAPPDATA is unset", () => {
    expect(installedExe({ USERPROFILE: String.raw`C:\Users\a` })).toBe(String.raw`C:\Users\a\AppData\Local\Ferrule\ferrule.exe`);
  });
  it("returns null when neither is known", () => {
    expect(installedExe({})).toBeNull();
  });
});
