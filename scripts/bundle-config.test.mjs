import { readdirSync, readFileSync } from "node:fs";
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
  it("brands the installer file with the Ferrule icon instead of the NSIS default", () => {
    expect(nsis.installerIcon).toBe("icons/icon.ico");
    expect(bundle.icon).toContain(nsis.installerIcon);
  });
  it("keeps the identifier the app and hook already use for their data", () => {
    expect(conf.identifier).toBe("dev.ferrule.app");
    expect(conf.productName).toBe("Ferrule");
  });
});

describe("app icons", () => {
  const rel = (p) => new URL(`../${p}`, import.meta.url);
  const bytes = (p) => readFileSync(rel(p));
  const kitIcons = "design/logo/kit/tauri-icons";
  const appIcons = "src-tauri/icons";

  it("lists icon files that all exist", () => {
    for (const f of bundle.icon) expect(() => bytes(`src-tauri/${f}`), f).not.toThrow();
  });
  it("ships the kit's desktop icons, byte for byte", () => {
    for (const f of readdirSync(rel(appIcons))) {
      expect(bytes(`${appIcons}/${f}`).equals(bytes(`${kitIcons}/${f}`)), f).toBe(true);
    }
  });
  it("has an .ico with every size Windows asks for", () => {
    const ico = bytes(`${appIcons}/icon.ico`);
    const count = ico.readUInt16LE(4);
    const sizes = Array.from({ length: count }, (_, i) => ico[6 + 16 * i] || 256);
    for (const s of [16, 24, 32, 48, 256]) expect(sizes).toContain(s);
  });
  it("points the browser tab at the Ferrule favicon, not the Vite one", () => {
    const html = readFileSync(rel("index.html"), "utf8");
    expect(html).not.toMatch(/vite\.svg/);
    const href = html.match(/<link rel="icon"[^>]*href="([^"]+)"/)?.[1];
    expect(href).toBe("/favicon.svg");
    expect(bytes("public/favicon.svg").equals(bytes("design/logo/kit/web/favicon.svg"))).toBe(true);
  });
});

describe("README logo", () => {
  const readme = read("../README.md");
  it("shows the logo from files that exist, with a reversed version for dark mode", () => {
    const srcs = [...readme.matchAll(/(?:src|srcset)="([^"]+\.svg)"/g)].map((m) => m[1]);
    expect(srcs).toContain("design/logo/kit/ferrule-horizontal.svg");
    expect(srcs).toContain("design/logo/kit/ferrule-horizontal-reversed.svg");
    for (const s of srcs) expect(() => read(`../${s}`), s).not.toThrow();
  });
  it("gives the logo alt text", () => {
    expect(readme).toMatch(/<img [^>]*alt="Ferrule"/);
  });
});

describe("updater config", () => {
  const overlay = () => JSON.parse(read("../src-tauri/tauri.updater.conf.json"));
  const latest = "https://github.com/AK-Lmn/ferrule/releases/latest/download/latest.json";

  it("keeps updater settings out of the main config, so local builds need no signing key", () => {
    expect(conf.plugins?.updater).toBeUndefined();
    expect(bundle.createUpdaterArtifacts).toBeUndefined();
  });
  it("has an overlay that signs the installer and reads latest.json from the newest published release", () => {
    const o = overlay();
    expect(o.bundle.createUpdaterArtifacts).toBe(true);
    expect(o.plugins.updater.endpoints).toEqual([latest]);
  });
  it("installs updates with the passive installer window", () => {
    expect(overlay().plugins.updater.windows.installMode).toBe("passive");
  });
  it("holds the public key as text, empty until the signing key exists", () => {
    const key = overlay().plugins.updater.pubkey;
    expect(typeof key).toBe("string");
    if (key) expect(key).toMatch(/^[A-Za-z0-9+/=]+$/);
  });
  it("lets the window use the updater", () => {
    const cap = JSON.parse(read("../src-tauri/capabilities/default.json"));
    expect(cap.permissions).toContain("updater:default");
  });
});
