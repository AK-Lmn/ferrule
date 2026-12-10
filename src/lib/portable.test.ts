import { describe, expect, it } from "vitest";
import { actionLabel, importSummary, planSummary } from "./portable";
import type { PlanItem } from "./types";

const item = (folder: string, action: PlanItem["action"], over: Partial<PlanItem> = {}): PlanItem => ({
  name: folder,
  folder,
  source: null,
  action,
  harnesses: [],
  notHere: [],
  ...over,
});

describe("planSummary", () => {
  it("counts each kind of change", () => {
    const plan = [item("a", "install"), item("b", "install"), item("c", "link"), item("d", "present"), item("e", "missing")];
    expect(planSummary(plan)).toBe("2 to install from GitHub, 1 to link, 1 already set up, 1 not available here");
  });
  it("handles an empty file", () => {
    expect(planSummary([])).toBe("The file lists no skills.");
  });
});

describe("actionLabel", () => {
  it("names the harnesses it will touch", () => {
    expect(actionLabel(item("a", "link", { harnesses: ["codex"] }), (id) => id.toUpperCase())).toBe("Link into CODEX");
    expect(actionLabel(item("a", "install", { harnesses: ["codex", "claude-code"] }), (id) => id)).toBe("Install into codex, claude-code");
    expect(actionLabel(item("a", "present"), (id) => id)).toBe("Already set up");
    expect(actionLabel(item("a", "missing"), (id) => id)).toBe("Not available here");
  });
});

describe("importSummary", () => {
  it("reports problems and added rules", () => {
    expect(importSummary({ items: [{ folder: "a", ok: true, message: "" }, { folder: "b", ok: false, message: "" }], rulesAdded: 2 })).toBe(
      "Imported 1 of 2 skills. Added auto-trigger rules for 2 skills.",
    );
    expect(importSummary({ items: [{ folder: "a", ok: true, message: "" }], rulesAdded: 0 })).toBe("Imported 1 of 1 skill.");
  });
});
