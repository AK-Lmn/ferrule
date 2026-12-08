import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { parse } from "yaml";

const text = readFileSync(new URL("../.github/workflows/npm-publish.yml", import.meta.url), "utf8");
const wf = parse(text);
const job = wf.jobs.publish;
const steps = job.steps;
const runs = steps.map((s) => s.run ?? "");
const at = (re) => runs.findIndex((r) => re.test(r));
const stepAt = (re) => steps[at(re)];

describe("npm publish triggers", () => {
  it("runs when a GitHub release is published, which is after the installer is attached", () => {
    expect(wf.on.release.types).toEqual(["published"]);
  });
  it("can be started by hand, and then only does a dry run", () => {
    expect(wf.on).toHaveProperty("workflow_dispatch");
    const publish = stepAt(/npm publish/);
    expect(publish.run).toMatch(/--dry-run/);
    expect(publish.run).toMatch(/github\.event_name|EVENT/);
  });
  it("reads the repository and nothing more by default", () => {
    expect(wf.permissions).toEqual({ contents: "read" });
  });
  it("never runs two publishes for the same release at once", () => {
    expect(wf.concurrency["cancel-in-progress"]).toBe(false);
  });
});

describe("publish job", () => {
  it("is the only job", () => {
    expect(Object.keys(wf.jobs)).toEqual(["publish"]);
  });
  it("may mint an OIDC token for npm provenance, and only reads the repository", () => {
    expect(job.permissions).toEqual({ contents: "read", "id-token": "write" });
  });
  it("pins every action to a version", () => {
    const uses = steps.map((s) => s.uses).filter(Boolean);
    expect(uses.length).toBeGreaterThan(1);
    for (const u of uses) expect(u).toMatch(/@\S+$/);
  });
  it("checks out the release tag, not whatever main is now", () => {
    const checkout = steps.find((s) => s.uses?.startsWith("actions/checkout@"));
    expect(checkout.with.ref).toMatch(/github\.event\.release\.tag_name/);
  });
  it("sets up Node against the public npm registry", () => {
    const node = steps.find((s) => s.uses?.startsWith("actions/setup-node@"));
    expect(node.with["registry-url"]).toBe("https://registry.npmjs.org");
  });
  it("checks every version file against the release tag", () => {
    expect(at(/release-version\.mjs/)).toBeGreaterThanOrEqual(0);
  });
  it("refuses to publish unless the release carries the installer and the checksum list", () => {
    const i = at(/SHA256SUMS\.txt/);
    expect(i).toBeGreaterThanOrEqual(0);
    expect(runs[i]).toMatch(/_x64-setup\.exe/);
    expect(i).toBeLessThan(at(/npm publish/));
  });
  it("runs the wrapper's tests before publishing", () => {
    const t = at(/vitest run npm/);
    expect(t).toBeGreaterThanOrEqual(0);
    expect(t).toBeLessThan(at(/npm publish/));
  });
  it("publishes from the npm folder with provenance, public access and the token secret", () => {
    const publish = stepAt(/npm publish/);
    expect(publish["working-directory"]).toBe("npm");
    expect(publish.run).toMatch(/--provenance/);
    expect(publish.run).toMatch(/--access public/);
    expect(publish.env.NODE_AUTH_TOKEN).toBe("${{ secrets.NPM_TOKEN }}");
  });
  it("puts a pre-release under the next tag, so npx ferrule keeps giving the stable version", () => {
    const publish = stepAt(/npm publish/);
    expect(publish.run).toMatch(/--tag next/);
    expect(publish.run).toMatch(/PRERELEASE/);
    expect(publish.env.PRERELEASE).toMatch(/github\.event\.release\.prerelease/);
  });
  it("fails with a clear message when the NPM_TOKEN secret is missing on a real release", () => {
    expect(text).toMatch(/NPM_TOKEN/);
    expect(runs.join("\n")).toMatch(/NPM_TOKEN is not set/);
  });
});
