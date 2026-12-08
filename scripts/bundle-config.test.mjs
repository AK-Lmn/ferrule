import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const read = (rel) => readFileSync(new URL(rel, import.meta.url), "utf8");
const conf = JSON.parse(read("../src-tauri/tauri.conf.json"));
const bundle = conf.bundle;
const cargo = read("../src-tauri/Cargo.toml");
const license = read("../LICENSE");
const cargoField = (name) => cargo.match(new RegExp(`^${name}\\s*=\\s*"([^"]*)"`, "m"))?.[1];

describe("installer identity", () => {
  it("names a publisher, so Add or remove programs does not show a blank", () => {
    expect(bundle.publisher).toBe("AK-Lmn");
  });
  it("carries the same copyright line as the LICENSE file", () => {
    const line = license.split(/\r?\n/).find((l) => l.startsWith("Copyright"));
    expect(bundle.copyright).toBe(line);
  });
  it("declares the license that Cargo.toml and the LICENSE file declare", () => {
    expect(bundle.license).toBe(cargoField("license"));
    expect(license).toMatch(/^MIT License/);
  });
  it("describes itself in the words Cargo.toml uses", () => {
    expect(bundle.shortDescription).toBe(cargoField("description"));
  });
  it("has a longer description that says what the app changes on disk", () => {
    expect(bundle.longDescription.length).toBeGreaterThan(bundle.shortDescription.length);
    expect(bundle.longDescription).toMatch(/skills/i);
  });
  it("is filed as a developer tool", () => {
    expect(bundle.category).toBe("DeveloperTool");
  });
});

describe("Windows installer", () => {
  const nsis = bundle.windows?.nsis;
  it("builds the NSIS installer by default, and leaves the MSI to an explicit --bundles msi", () => {
    expect(bundle.targets).toEqual(["nsis"]);
  });
  it("installs for the current user, so no admin prompt", () => {
    expect(nsis.installMode).toBe("currentUser");
  });
  it("skips the language picker, since the app is English only", () => {
    expect(nsis.displayLanguageSelector).toBe(false);
    expect(nsis.languages).toEqual(["English"]);
  });
  it("keeps the identifier the app and hook already use for their data", () => {
    expect(conf.identifier).toBe("dev.ferrule.app");
    expect(conf.productName).toBe("Ferrule");
  });
});
