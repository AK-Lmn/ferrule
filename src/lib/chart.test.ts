import { describe, expect, it } from "vitest";
import { cellKind, cellLabel, chartColumns, gridStep, harnessMark, placements } from "./chart";
import type { Deployment, HarnessInfo, Skill } from "./types";

const harness = (id: string, skillsDir: string | null = `C:/h/${id}`): HarnessInfo => ({
  id,
  displayName: id,
  skillsDir,
  legacyDirs: [],
  detected: true,
  supportsHooks: "no",
  linkMode: "junction",
  skillCount: 0,
  error: null,
  note: null,
});

const dep = (harnessId: string, over: Partial<Deployment> = {}): Deployment => ({
  harnessId,
  path: `C:/h/${harnessId}/x`,
  kind: "junction",
  legacy: false,
  ...over,
});

const skill = (id: string, deployments: Deployment[], contentHash = `hash-${id}`): Skill => ({
  id,
  name: id,
  description: "",
  contentHash,
  deployments,
});

describe("harnessMark", () => {
  it("gives each known harness its own symbol and family", () => {
    expect(harnessMark("claude-code", "Claude Code")).toEqual({ symbol: "Cc", tone: "cc" });
    expect(harnessMark("codex", "Codex")).toEqual({ symbol: "Cx", tone: "cx" });
    expect(harnessMark("opencode", "OpenCode")).toEqual({ symbol: "Oc", tone: "oc" });
    expect(harnessMark("antigravity", "Antigravity")).toEqual({ symbol: "Ag", tone: "ag" });
    expect(harnessMark("paseo", "Paseo")).toEqual({ symbol: "Pa", tone: "pa" });
    expect(harnessMark("agents", "Shared")).toEqual({ symbol: "Sh", tone: "sh" });
  });

  it("builds a symbol from the name of a harness it does not know", () => {
    expect(harnessMark("windsurf", "Windsurf")).toEqual({ symbol: "Wi", tone: "other" });
    expect(harnessMark("x", "  9 lives")).toEqual({ symbol: "Li", tone: "other" });
  });

  it("falls back to the id when the name has no letters", () => {
    expect(harnessMark("zed", "123")).toEqual({ symbol: "Ze", tone: "other" });
  });
});

describe("cellKind", () => {
  it("is unavailable when the harness has no global folder", () => {
    const s = skill("C:/lib/a", []);
    expect(cellKind(s, harness("paseo", null), [s])).toBe("unavailable");
  });

  it("is link when a junction or symlink points at the skill", () => {
    for (const kind of ["junction", "symlink"] as const) {
      const s = skill("C:/lib/a", [dep("claude-code", { kind })]);
      expect(cellKind(s, harness("claude-code"), [s])).toBe("link");
    }
  });

  it("is copy when an identical copy sits in the harness", () => {
    const shared = skill("C:/lib/a", [], "same");
    const copy = skill("C:/h/antigravity/a", [dep("antigravity", { kind: "folder", path: "C:/h/antigravity/a" })], "same");
    expect(cellKind(shared, harness("antigravity"), [shared, copy])).toBe("copy");
  });

  it("is home when the skill's own folder lives in the harness", () => {
    const s = skill("C:/h/claude-code/a", [dep("claude-code", { kind: "folder", path: "C:/h/claude-code/a" })]);
    expect(cellKind(s, harness("claude-code"), [s])).toBe("home");
  });

  it("is legacy when the only copy there sits in a folder the harness no longer reads", () => {
    const s = skill("C:/lib/a", [dep("antigravity", { legacy: true })]);
    expect(cellKind(s, harness("antigravity"), [s])).toBe("legacy");
  });

  it("prefers a live deployment over a legacy one", () => {
    const s = skill("C:/lib/a", [dep("antigravity", { legacy: true }), dep("antigravity")]);
    expect(cellKind(s, harness("antigravity"), [s])).toBe("link");
  });

  it("is off when the skill is not there at all", () => {
    const s = skill("C:/lib/a", [dep("codex")]);
    expect(cellKind(s, harness("claude-code"), [s])).toBe("off");
  });
});

describe("placements", () => {
  const named = (id: string, displayName: string) => ({ ...harness(id), displayName });

  it("lists every place the skill sits, in harness order, with how it got there", () => {
    const s = skill("C:/h/claude-code/a", [
      dep("claude-code", { kind: "folder", path: "C:/h/claude-code/a" }),
      dep("codex", { kind: "symlink", path: "C:/h/codex/a" }),
      dep("antigravity", { kind: "junction", path: "C:/old/ag/a", legacy: true }),
    ]);
    const hs = [named("claude-code", "Claude Code"), named("codex", "Codex"), named("antigravity", "Antigravity")];
    expect(placements(s, hs, [s])).toEqual([
      { harnessId: "claude-code", harnessName: "Claude Code", how: "Own folder", path: "C:/h/claude-code/a" },
      { harnessId: "codex", harnessName: "Codex", how: "Symlink", path: "C:/h/codex/a" },
      { harnessId: "antigravity", harnessName: "Antigravity", how: "Old folder, not read", path: "C:/old/ag/a" },
    ]);
  });

  it("includes identical copies that scan as separate skills", () => {
    const shared = skill("C:/lib/a", [dep("opencode", { kind: "junction", path: "C:/h/opencode/a" })], "same");
    const copy = skill("C:/h/antigravity/a", [dep("antigravity", { kind: "folder", path: "C:/h/antigravity/a" })], "same");
    const hs = [named("opencode", "OpenCode"), named("antigravity", "Antigravity")];
    expect(placements(shared, hs, [shared, copy])).toEqual([
      { harnessId: "opencode", harnessName: "OpenCode", how: "Junction", path: "C:/h/opencode/a" },
      { harnessId: "antigravity", harnessName: "Antigravity", how: "Real copy", path: "C:/h/antigravity/a" },
    ]);
  });
});

describe("gridStep", () => {
  const size = { rows: 3, cols: 4 };

  it("moves one cell with the arrow keys", () => {
    expect(gridStep({ r: 1, c: 1 }, "ArrowRight", size)).toEqual({ r: 1, c: 2 });
    expect(gridStep({ r: 1, c: 1 }, "ArrowLeft", size)).toEqual({ r: 1, c: 0 });
    expect(gridStep({ r: 1, c: 1 }, "ArrowDown", size)).toEqual({ r: 2, c: 1 });
    expect(gridStep({ r: 1, c: 1 }, "ArrowUp", size)).toEqual({ r: 0, c: 1 });
  });

  it("jumps to the row ends with Home and End, and the chart ends with Ctrl", () => {
    expect(gridStep({ r: 1, c: 2 }, "Home", size)).toEqual({ r: 1, c: 0 });
    expect(gridStep({ r: 1, c: 2 }, "End", size)).toEqual({ r: 1, c: 3 });
    expect(gridStep({ r: 1, c: 2 }, "Home", size, true)).toEqual({ r: 0, c: 0 });
    expect(gridStep({ r: 1, c: 2 }, "End", size, true)).toEqual({ r: 2, c: 3 });
  });

  it("stops at the edges and ignores other keys", () => {
    expect(gridStep({ r: 0, c: 0 }, "ArrowUp", size)).toBeUndefined();
    expect(gridStep({ r: 2, c: 3 }, "ArrowRight", size)).toBeUndefined();
    expect(gridStep({ r: 1, c: 1 }, "Enter", size)).toBeUndefined();
  });
});

describe("cellLabel", () => {
  it("says what the cell means and what a click does", () => {
    expect(cellLabel("link", "Codex")).toBe("Linked in Codex. Click to turn off.");
    expect(cellLabel("copy", "Codex")).toBe("Copied into Codex. Click to turn off.");
    expect(cellLabel("off", "Codex", "junction")).toBe("Off in Codex. Click to turn on as a junction.");
    expect(cellLabel("off", "Codex", "copy")).toBe("Off in Codex. Click to turn on as a real copy.");
    expect(cellLabel("legacy", "Codex", "symlink")).toBe(
      "Only in an old Codex folder it no longer reads. Click to turn on as a symlink.",
    );
    expect(cellLabel("home", "Codex")).toBe("This skill's own folder is in Codex, so it cannot be turned off here.");
    expect(cellLabel("unavailable", "Paseo")).toBe("Paseo has no global skills folder.");
  });
});

describe("chartColumns", () => {
  const missing = (id: string): HarnessInfo => ({ ...harness(id), detected: false });

  it("keeps installed harnesses in their order", () => {
    const hs = [harness("a"), harness("b")];
    expect(chartColumns(hs, []).map((h) => h.id)).toEqual(["a", "b"]);
  });

  it("drops a harness that is not on this PC and holds no skills", () => {
    const hs = [harness("a"), missing("cursor"), harness("b")];
    expect(chartColumns(hs, []).map((h) => h.id)).toEqual(["a", "b"]);
  });

  it("keeps a missing harness that still has a skill in it, so nothing on disk is hidden", () => {
    const hs = [harness("a"), missing("cursor")];
    const skills = [skill("pdf", [dep("cursor", { legacy: true })])];
    expect(chartColumns(hs, skills).map((h) => h.id)).toEqual(["a", "cursor"]);
  });
});
