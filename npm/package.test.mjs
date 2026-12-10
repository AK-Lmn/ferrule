import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const here = (rel) => new URL(rel, import.meta.url);
const read = (rel) => readFileSync(here(rel), "utf8");
const pkg = JSON.parse(read("./package.json"));

describe("npm package manifest", () => {
  it("is published as @aklmnz/ferrule with a ferrule command", () => {
    // npm refuses the bare name "ferrule" as too close to "rrule", so the package lives under the owner's scope.
    expect(pkg.name).toBe("@aklmnz/ferrule");
    expect(pkg.private).toBeUndefined();
    expect(pkg.bin).toEqual({ ferrule: "bin/ferrule.mjs" });
  });
  it("is public, since a scoped package is private unless it says otherwise", () => {
    expect(pkg.publishConfig?.access).toBe("public");
  });
  it("starts the command with a node shebang", () => {
    expect(read("./bin/ferrule.mjs").split(/\r?\n/)[0]).toBe("#!/usr/bin/env node");
  });
  it("runs nothing at install time and pulls in no dependencies", () => {
    for (const hook of ["preinstall", "install", "postinstall", "prepare"]) {
      expect(pkg.scripts?.[hook], hook).toBeUndefined();
    }
    expect(pkg.dependencies ?? {}).toEqual({});
  });
  it("needs a Node with fetch built in", () => {
    expect(pkg.engines?.node).toBe(">=18");
  });
  it("carries the same license as the repository", () => {
    expect(pkg.license).toBe("MIT");
    expect(read("./LICENSE")).toBe(read("../LICENSE"));
  });
  it("points back at the repository", () => {
    expect(pkg.repository).toEqual({ type: "git", url: "git+https://github.com/AK-Lmn/ferrule.git", directory: "npm" });
  });
});

describe("packed tarball", () => {
  it("contains the command, the library and the docs, and leaves the tests out", () => {
    const out = execFileSync("npm", ["pack", "--dry-run", "--json"], {
      cwd: here("./"),
      encoding: "utf8",
      shell: process.platform === "win32",
    });
    const files = JSON.parse(out)[0].files.map((f) => f.path).sort();
    expect(files).toEqual(["LICENSE", "README.md", "bin/ferrule.mjs", "lib/cli.mjs", "lib/release.mjs", "package.json"]);
  }, 30000);
});
