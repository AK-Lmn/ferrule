import { describe, expect, it } from "vitest";
import { driftLabel, repairAction, summarizeDrift } from "./drift";
import type { DriftItem, DriftKind } from "./types";

const item = (kind: DriftKind, over: Partial<DriftItem> = {}): DriftItem => ({
  dest: "C:/h/x",
  skillId: "C:/lib/x",
  skillName: "x",
  harnessId: "claude-code",
  harnessName: "Claude Code",
  mode: "junction",
  kind,
  detail: "d",
  repairable: true,
  destructive: false,
  ...over,
});

describe("driftLabel", () => {
  it("gives every kind a short plain label", () => {
    const kinds: DriftKind[] = ["missing", "broken", "wrong-target", "stale", "moved", "source-missing", "replaced"];
    const labels = kinds.map(driftLabel);
    expect(new Set(labels).size).toBe(kinds.length);
    for (const l of labels) expect(l.length).toBeGreaterThan(2);
  });
});

describe("repairAction", () => {
  it("offers a plain repair for safe items", () => {
    expect(repairAction(item("broken"))).toEqual({ kind: "repair", label: "Repair", confirm: false });
  });

  it("asks before overwriting a stale copy", () => {
    expect(repairAction(item("stale", { destructive: true }))).toEqual({
      kind: "repair",
      label: "Overwrite copy",
      confirm: true,
    });
  });

  it("offers nothing to repair when Ferrule cannot do it safely", () => {
    expect(repairAction(item("replaced", { repairable: false }))).toEqual({ kind: "none" });
    expect(repairAction(item("source-missing", { repairable: false }))).toEqual({ kind: "none" });
  });
});

describe("summarizeDrift", () => {
  it("says everything is fine when there is no drift", () => {
    expect(summarizeDrift([])).toBe("");
  });

  it("counts items with the right plural", () => {
    expect(summarizeDrift([item("missing")])).toBe("1 deployment needs attention");
    expect(summarizeDrift([item("missing"), item("broken")])).toBe("2 deployments need attention");
  });
});
