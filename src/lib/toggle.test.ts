import { describe, expect, it } from "vitest";
import { convertOption, toggleState } from "./toggle";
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

describe("toggleState", () => {
  it("is unavailable when the harness has no global folder", () => {
    const s = skill("C:/lib/a", []);
    expect(toggleState(s, harness("paseo", null), [s])).toBe("unavailable");
  });

  it("is off when the skill is not in the harness", () => {
    const s = skill("C:/lib/a", [dep("codex")]);
    expect(toggleState(s, harness("claude-code"), [s])).toBe("off");
  });

  it("is on when a link points at the skill", () => {
    for (const kind of ["junction", "symlink"] as const) {
      const s = skill("C:/lib/a", [dep("claude-code", { kind })]);
      expect(toggleState(s, harness("claude-code"), [s])).toBe("on");
    }
  });

  it("is home when the skill's own folder sits in the harness", () => {
    const s = skill("C:\\Users\\k\\.claude\\skills\\a", [
      dep("claude-code", { kind: "folder", path: "c:/users/k/.claude/skills/a/" }),
    ]);
    expect(toggleState(s, harness("claude-code"), [s])).toBe("home");
  });

  it("ignores deployments in folders the harness no longer reads", () => {
    const s = skill("C:/lib/a", [dep("antigravity", { legacy: true })]);
    expect(toggleState(s, harness("antigravity"), [s])).toBe("off");
  });

  it("counts an identical copy in the harness as on", () => {
    const shared = skill("C:/lib/a", [dep("claude-code")], "same");
    const copy = skill("C:/h/antigravity/a", [dep("antigravity", { kind: "folder", path: "C:/h/antigravity/a" })], "same");
    expect(toggleState(shared, harness("antigravity"), [shared, copy])).toBe("on");
  });

  it("does not count a copy with different content, or a copy in another harness", () => {
    const shared = skill("C:/lib/a", [], "same");
    const other = skill("C:/h/antigravity/b", [dep("antigravity", { kind: "folder", path: "C:/h/antigravity/b" })], "different");
    const elsewhere = skill("C:/h/codex/a", [dep("codex", { kind: "folder", path: "C:/h/codex/a" })], "same");
    expect(toggleState(shared, harness("antigravity"), [shared, other, elsewhere])).toBe("off");
  });
});

describe("convertOption", () => {
  const withMode = (linkMode: HarnessInfo["linkMode"], id = "claude-code") => ({ ...harness(id), linkMode });

  it("offers a real copy for a skill that is linked in", () => {
    for (const kind of ["junction", "symlink"] as const) {
      const s = skill("C:/lib/a", [dep("claude-code", { kind })]);
      expect(convertOption(s, withMode("junction"), [s])).toEqual({ to: "copy", label: "To copy" });
    }
  });

  it("offers the harness's link mode for an identical copy", () => {
    const shared = skill("C:/lib/a", [], "same");
    const copy = skill("C:/h/claude-code/a", [dep("claude-code", { kind: "folder", path: "C:/h/claude-code/a" })], "same");
    expect(convertOption(shared, withMode("junction"), [shared, copy])).toEqual({ to: "junction", label: "To link" });
    expect(convertOption(shared, withMode("symlink"), [shared, copy])).toEqual({ to: "symlink", label: "To link" });
  });

  it("offers nothing for a copy in a harness that is set to real copies", () => {
    const shared = skill("C:/lib/a", [], "same");
    const copy = skill("C:/h/antigravity/a", [dep("antigravity", { kind: "folder", path: "C:/h/antigravity/a" })], "same");
    expect(convertOption(shared, withMode("copy", "antigravity"), [shared, copy])).toBeUndefined();
  });

  it("still lets a stray link in a copy-only harness become a copy", () => {
    const s = skill("C:/lib/a", [dep("antigravity", { kind: "junction" })]);
    expect(convertOption(s, withMode("copy", "antigravity"), [s])).toEqual({ to: "copy", label: "To copy" });
  });

  it("offers nothing when the skill is off, home, or the harness has no folder", () => {
    const off = skill("C:/lib/a", []);
    expect(convertOption(off, withMode("junction"), [off])).toBeUndefined();
    const home = skill("C:/h/claude-code/a", [dep("claude-code", { kind: "folder", path: "C:/h/claude-code/a" })]);
    expect(convertOption(home, withMode("junction"), [home])).toBeUndefined();
    const linked = skill("C:/lib/a", [dep("paseo")]);
    expect(convertOption(linked, { ...harness("paseo", null), linkMode: "junction" }, [linked])).toBeUndefined();
  });

  it("offers nothing when the skill is both linked and copied, because Ferrule cannot tell which to convert", () => {
    const shared = skill("C:/lib/a", [dep("claude-code")], "same");
    const copy = skill("C:/h/claude-code/a2", [dep("claude-code", { kind: "folder", path: "C:/h/claude-code/a2" })], "same");
    expect(convertOption(shared, withMode("junction"), [shared, copy])).toBeUndefined();
  });
});
