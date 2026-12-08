import { readdirSync, readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { parse } from "yaml";

// The lowest major of each action that runs on Node 24, checked against each action's action.yml on 2026-12-08.
// GitHub warns about actions still on Node 20. A new action has to be added here, which forces that check.
const NODE24_FROM = {
  "actions/checkout": 5,
  "actions/setup-node": 6,
  "actions/upload-artifact": 6,
  "pnpm/action-setup": 5,
  "Swatinem/rust-cache": 2,
};
// Composite actions run no Node code of their own.
const COMPOSITE = new Set(["dtolnay/rust-toolchain"]);

const dir = new URL("../.github/workflows/", import.meta.url);
const uses = readdirSync(dir)
  .filter((f) => /\.ya?ml$/.test(f))
  .flatMap((f) => {
    const wf = parse(readFileSync(new URL(f, dir), "utf8"));
    return Object.values(wf.jobs).flatMap((job) => job.steps.filter((s) => s.uses).map((s) => ({ file: f, uses: s.uses })));
  });

describe("workflow actions", () => {
  it("finds the actions in every workflow", () => {
    expect(uses.length).toBeGreaterThan(5);
  });
  for (const { file, uses: ref } of uses) {
    const [name, version] = ref.split("@");
    it(`${file}: ${ref} runs on Node 24`, () => {
      if (COMPOSITE.has(name)) return;
      expect(Object.keys(NODE24_FROM), `${name} is not reviewed yet`).toContain(name);
      const major = Number(version.match(/^v(\d+)/)?.[1]);
      expect(major, ref).toBeGreaterThanOrEqual(NODE24_FROM[name]);
    });
  }
  it("uses one version of each action across workflows", () => {
    const seen = new Map();
    for (const { uses: ref } of uses) {
      const [name, version] = ref.split("@");
      seen.set(name, new Set([...(seen.get(name) ?? []), version]));
    }
    for (const [name, versions] of seen) expect([...versions], name).toHaveLength(1);
  });
});
