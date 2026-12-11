import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { parse } from "yaml";

const text = readFileSync(new URL("../.github/workflows/release.yml", import.meta.url), "utf8");
const wf = parse(text);
const job = wf.jobs.windows;
const steps = job.steps;
const runs = steps.map((s) => s.run ?? "");
const at = (re) => runs.findIndex((r) => re.test(r));

describe("release workflow triggers", () => {
  it("runs on version tags", () => {
    expect(wf.on.push.tags).toEqual(["v*"]);
  });
  it("can be started by hand for a dry run", () => {
    expect(wf.on).toHaveProperty("workflow_dispatch");
  });
  it("gives the token read access by default", () => {
    expect(wf.permissions).toEqual({ contents: "read" });
  });
});

describe("windows job", () => {
  it("runs on a Windows runner and only this job exists for now", () => {
    expect(job["runs-on"]).toBe("windows-latest");
    expect(Object.keys(wf.jobs)).toEqual(["windows"]);
  });
  it("needs write access only to attach files to a release", () => {
    expect(job.permissions).toEqual({ contents: "write" });
  });
  it("pins every action to a version", () => {
    const uses = steps.map((s) => s.uses).filter(Boolean);
    expect(uses.length).toBeGreaterThan(3);
    for (const u of uses) expect(u).toMatch(/@\S+$/);
  });
  it("installs from the lockfile", () => {
    expect(at(/pnpm install --frozen-lockfile/)).toBeGreaterThanOrEqual(0);
  });
  it("checks the tag against every version file before building", () => {
    const check = at(/scripts\/release-version\.mjs/);
    expect(check).toBeGreaterThanOrEqual(0);
    expect(check).toBeLessThan(at(/pnpm build:app/));
  });
  it("runs the frontend and Rust tests before building", () => {
    const build = at(/pnpm build:app/);
    for (const re of [/pnpm test/, /pnpm typecheck/, /cargo test --lib/]) {
      const i = at(re);
      expect(i, String(re)).toBeGreaterThanOrEqual(0);
      expect(i, String(re)).toBeLessThan(build);
    }
  });
  it("type checks through pnpm, whose typecheck script runs tsc", () => {
    const pkg = JSON.parse(readFileSync(new URL("../package.json", import.meta.url), "utf8"));
    expect(pkg.scripts.typecheck).toBe("tsc --noEmit");
    // npx stopped resolving pnpm's tsc shim on the Windows runner with npm 11.21.
    expect(runs.some((r) => /\bnpx\b/.test(r))).toBe(false);
  });
  it("builds only the per-user NSIS installer", () => {
    const build = runs[at(/pnpm build:app/)];
    expect(build).toMatch(/--bundles nsis/);
    expect(build).not.toMatch(/msi/);
  });
  it("writes a SHA-256 checksum file for the installer", () => {
    expect(at(/Get-FileHash[^\n]*SHA256/)).toBeGreaterThanOrEqual(0);
    expect(text).toMatch(/SHA256SUMS/);
  });
});

describe("publishing", () => {
  const release = steps.find((s) => /gh release/.test(s.run ?? ""));
  it("makes a draft release, so a person looks before it goes public", () => {
    expect(release).toBeDefined();
    expect(release.run).toMatch(/--draft/);
  });
  it("only touches a release for a tag, never for a manual run", () => {
    expect(release.if).toMatch(/refs\/tags\/v/);
  });
  it("re-uploads over an existing draft when a run is repeated", () => {
    expect(release.run).toMatch(/--clobber/);
  });
  it("keeps the installer as a workflow artifact for manual runs", () => {
    const up = steps.find((s) => (s.uses ?? "").startsWith("actions/upload-artifact"));
    expect(up).toBeDefined();
  });
});

describe("updater signing", () => {
  const buildStep = steps[at(/pnpm build:app/)];
  const collect = steps[at(/SHA256SUMS/)];

  it("hands the signing key and its password to the build from repository secrets", () => {
    expect(buildStep.env.TAURI_SIGNING_PRIVATE_KEY).toBe("${{ secrets.TAURI_SIGNING_PRIVATE_KEY }}");
    expect(buildStep.env.TAURI_SIGNING_PRIVATE_KEY_PASSWORD).toBe("${{ secrets.TAURI_SIGNING_PRIVATE_KEY_PASSWORD }}");
  });
  it("adds the updater config only when there is a key to sign with", () => {
    expect(buildStep.run).toMatch(/--config src-tauri\/tauri\.updater\.conf\.json/);
    expect(buildStep.run).toMatch(/\$env:TAURI_SIGNING_PRIVATE_KEY/);
  });
  it("stops when the key and the public key in the overlay disagree", () => {
    expect(buildStep.run).toMatch(/pubkey/);
    expect(buildStep.run).toMatch(/throw/);
  });
  it("warns, and still builds, when no signing key is set up", () => {
    expect(buildStep.run).toMatch(/::warning::/);
  });
  it("collects the signature and writes latest.json from it", () => {
    expect(collect.run).toMatch(/setup\.exe\.sig/);
    expect(collect.run).toMatch(/scripts\/updater-manifest\.mjs/);
    expect(collect.run).toMatch(/latest\.json/);
  });
});
