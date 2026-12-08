import { describe, expect, it } from "vitest";
import { cargoVersion, checkVersions } from "./release-version.mjs";

const ok = {
  packageJson: { version: "1.0.0" },
  cargoToml: '[package]\nname = "ferrule"\nversion = "1.0.0"\n\n[dependencies]\nserde = { version = "1" }\n',
  tauriConf: { version: "1.0.0" },
};

describe("cargoVersion", () => {
  it("reads the version of the [package] section", () => {
    expect(cargoVersion(ok.cargoToml)).toBe("1.0.0");
  });
  it("ignores dependency versions that come before or after", () => {
    const text = '[build-dependencies]\ntauri-build = { version = "2" }\n\n[package]\nname = "x"\nversion = "0.3.1"\n';
    expect(cargoVersion(text)).toBe("0.3.1");
  });
  it("handles CRLF", () => {
    expect(cargoVersion('[package]\r\nname = "x"\r\nversion = "2.0.0"\r\n')).toBe("2.0.0");
  });
  it("returns null when there is no package version", () => {
    expect(cargoVersion('[dependencies]\nserde = "1"\n')).toBeNull();
  });
});

describe("checkVersions", () => {
  it("accepts three matching files with no tag", () => {
    expect(checkVersions(ok)).toEqual([]);
  });
  it("accepts a tag that is v plus the version", () => {
    expect(checkVersions({ ...ok, tag: "v1.0.0" })).toEqual([]);
  });
  it("accepts a prerelease tag", () => {
    const pre = {
      packageJson: { version: "1.0.0-rc.1" },
      cargoToml: '[package]\nversion = "1.0.0-rc.1"\n',
      tauriConf: { version: "1.0.0-rc.1" },
    };
    expect(checkVersions({ ...pre, tag: "v1.0.0-rc.1" })).toEqual([]);
  });
  it("also accepts a full ref name such as refs/tags/v1.0.0", () => {
    expect(checkVersions({ ...ok, tag: "refs/tags/v1.0.0" })).toEqual([]);
  });
  it("names the file whose version differs from the others", () => {
    const problems = checkVersions({ ...ok, tauriConf: { version: "0.9.0" } });
    expect(problems).toHaveLength(1);
    expect(problems[0]).toMatch(/tauri\.conf\.json/);
    expect(problems[0]).toMatch(/0\.9\.0/);
  });
  it("reports a tag that does not match the version", () => {
    const problems = checkVersions({ ...ok, tag: "v1.0.1" });
    expect(problems.join(" ")).toMatch(/v1\.0\.1/);
    expect(problems.join(" ")).toMatch(/1\.0\.0/);
  });
  it("rejects a tag without the v prefix", () => {
    expect(checkVersions({ ...ok, tag: "1.0.0" }).join(" ")).toMatch(/start with v/);
  });
  it("says so when Cargo.toml has no version", () => {
    const problems = checkVersions({ ...ok, cargoToml: "[package]\nname = \"x\"\n" });
    expect(problems.join(" ")).toMatch(/Cargo\.toml/);
  });
});
