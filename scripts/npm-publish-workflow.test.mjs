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
  it("may mint an OIDC token for trusted publishing, and only reads the repository", () => {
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
  it("publishes from the npm folder with public access", () => {
    const publish = stepAt(/npm publish/);
    expect(publish["working-directory"]).toBe("npm");
    expect(publish.run).toMatch(/--access public/);
  });
  it("uses npm trusted publishing, so no npm token is stored or passed anywhere", () => {
    expect(text).not.toMatch(/NPM_TOKEN/);
    expect(text).not.toMatch(/NODE_AUTH_TOKEN/);
    expect(job.permissions["id-token"]).toBe("write");
  });
  it("runs on a GitHub-hosted runner, the only kind trusted publishing accepts", () => {
    expect(job["runs-on"]).toBe("ubuntu-latest");
  });
  it("makes sure npm is new enough for trusted publishing (11.5.1 or later)", () => {
    const i = at(/npm install -g npm@11/);
    expect(i).toBeGreaterThanOrEqual(0);
    expect(i).toBeLessThan(at(/npm publish/));
  });
  it("uses a setup-node that no longer writes the always-auth setting npm warns about", () => {
    const node = steps.find((s) => s.uses?.startsWith("actions/setup-node@"));
    expect(node.uses).toBe("actions/setup-node@v7");
  });
  it("skips a version that is already on npm, so the hand-made first publish and reruns do not fail", () => {
    const publish = stepAt(/npm publish/);
    expect(publish.run).toMatch(/npm view/);
    expect(publish.run.indexOf("npm view")).toBeLessThan(publish.run.lastIndexOf("npm publish"));
  });
  it("puts a pre-release under the next tag, so npx @aklmnz/ferrule keeps giving the stable version", () => {
    const publish = stepAt(/npm publish/);
    expect(publish.run).toMatch(/--tag next/);
    expect(publish.run).toMatch(/PRERELEASE/);
    expect(publish.env.PRERELEASE).toMatch(/github\.event\.release\.prerelease/);
  });
});
