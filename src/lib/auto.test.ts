import { describe, expect, it } from "vitest";
import { actionFor, filterNames, hasRules, joinLines, parseKeywords, parseLines, resultTally, rulesSummary, statusFor, switchableHarnesses, uniqueSkillNames } from "./auto";
import type { HarnessAutoView, Skill, Triggers } from "./types";

const view = (over: Partial<HarnessAutoView> = {}): HarnessAutoView => ({
  id: "claude-code",
  displayName: "Claude Code",
  support: "yes",
  switchable: true,
  enabled: false,
  canEnable: true,
  blocker: null,
  explain: "Runs a hook.",
  outOfDate: false,
  hooksDisabled: false,
  error: null,
  ...over,
});

const rules = (over: Partial<Triggers> = {}): Triggers => ({ keywords: [], regex: [], globs: [], muted: false, ...over });

describe("parseLines and parseKeywords", () => {
  it("splits on new lines and drops blanks and padding", () => {
    expect(parseLines("  a \n\n b\r\n c  ")).toEqual(["a", "b", "c"]);
    expect(parseLines("")).toEqual([]);
  });

  it("keeps commas inside a line for patterns, which may contain them", () => {
    expect(parseLines("a{1,3}\nb")).toEqual(["a{1,3}", "b"]);
  });

  it("lets keywords be separated by commas or new lines", () => {
    expect(parseKeywords("pdf, acrobat\nreader ,, ")).toEqual(["pdf", "acrobat", "reader"]);
  });

  it("joins a list back into lines", () => {
    expect(joinLines(["a", "b"])).toBe("a\nb");
    expect(joinLines([])).toBe("");
  });
});

describe("rulesSummary", () => {
  it("says what is set, in plain words", () => {
    expect(rulesSummary(undefined)).toBe("Uses its description");
    expect(rulesSummary(rules())).toBe("Uses its description");
    expect(rulesSummary(rules({ keywords: ["a"] }))).toBe("1 keyword");
    expect(rulesSummary(rules({ keywords: ["a", "b"], regex: ["x"], globs: ["*.py", "*.md"] }))).toBe("2 keywords, 1 pattern, 2 file patterns");
    expect(rulesSummary(rules({ muted: true }))).toBe("Muted");
    expect(rulesSummary(rules({ muted: true, keywords: ["a"] }))).toBe("Muted (1 keyword saved)");
  });
});

describe("statusFor", () => {
  it("says on and off", () => {
    expect(statusFor(view({ enabled: true }))).toEqual({ label: "On", tone: "on" });
    expect(statusFor(view())).toEqual({ label: "Off", tone: "off" });
  });

  it("calls out an old hook location and a global off switch", () => {
    expect(statusFor(view({ enabled: true, outOfDate: true })).tone).toBe("warn");
    expect(statusFor(view({ enabled: true, outOfDate: true })).label).toMatch(/old location/i);
    const s = statusFor(view({ enabled: true, hooksDisabled: true }));
    expect(s.tone).toBe("warn");
    expect(s.label).toMatch(/all hooks/i);
  });

  it("shows a blocker and a read error instead of an On/Off", () => {
    expect(statusFor(view({ canEnable: false, blocker: "Claude Code does not look installed." }))).toEqual({
      label: "Cannot switch on",
      tone: "blocked",
    });
    expect(statusFor(view({ error: "bad json" })).tone).toBe("blocked");
  });

  it("is honest about harnesses that cannot have a hook", () => {
    expect(statusFor(view({ id: "codex", support: "best-effort", switchable: false, canEnable: false })).label).toBe("Uses its own matching");
    expect(statusFor(view({ id: "antigravity", support: "no", switchable: false, canEnable: false })).label).toBe("Uses its own matching");
  });

  it("treats OpenCode like Claude Code once Ferrule can switch it on, whatever its hook support says", () => {
    const open = (over = {}) => view({ id: "opencode", support: "best-effort", ...over });
    expect(statusFor(open())).toEqual({ label: "Off", tone: "off" });
    expect(statusFor(open({ enabled: true }))).toEqual({ label: "On", tone: "on" });
    expect(actionFor(open())).toEqual({ label: "Turn on", on: true });
    expect(actionFor(open({ enabled: true }))).toEqual({ label: "Turn off", on: false });
    expect(statusFor(open({ canEnable: false, blocker: "OpenCode does not look installed." })).label).toBe("Cannot switch on");
  });
});

describe("switchableHarnesses", () => {
  it("keeps only the harnesses Ferrule can switch on, in order", () => {
    const all = [view(), view({ id: "codex", switchable: false }), view({ id: "opencode" })];
    expect(switchableHarnesses({ harnesses: all, hookExe: "x", hookExeFound: true }).map((h) => h.id)).toEqual(["claude-code", "opencode"]);
    expect(switchableHarnesses(undefined)).toEqual([]);
  });
});

describe("actionFor", () => {
  it("offers Turn on, Turn off or Repair, and nothing where there is no hook", () => {
    expect(actionFor(view())).toEqual({ label: "Turn on", on: true });
    expect(actionFor(view({ enabled: true }))).toEqual({ label: "Turn off", on: false });
    expect(actionFor(view({ enabled: true, outOfDate: true }))).toEqual({ label: "Repair", on: true });
    expect(actionFor(view({ canEnable: false, blocker: "x" }))).toBeUndefined();
    expect(actionFor(view({ id: "codex", support: "best-effort", switchable: false, canEnable: false }))).toBeUndefined();
  });

  it("still lets a person turn it off when the app moved and the hook cannot be re-added", () => {
    expect(actionFor(view({ enabled: true, canEnable: false, blocker: "ferrule-hook.exe is missing" }))).toEqual({ label: "Turn off", on: false });
  });
});

describe("uniqueSkillNames", () => {
  const skill = (name: string, harness: string): Skill => ({
    id: `${harness}/${name}`,
    name,
    description: "",
    contentHash: "",
    deployments: [],
  });

  it("lists each name once, sorted, ignoring case", () => {
    expect(uniqueSkillNames([skill("pdf", "a"), skill("Docx", "a"), skill("PDF", "b"), skill("alpha", "a")])).toEqual(["alpha", "Docx", "pdf"]);
  });
});

describe("filterNames", () => {
  const names = ["pdf", "docx-writer", "PDF-forms", "xlsx"];
  it("keeps every name for a blank query", () => {
    expect(filterNames(names, "  ")).toEqual(names);
  });
  it("matches anywhere in the name, ignoring case and spaces around the query", () => {
    expect(filterNames(names, " pdf ")).toEqual(["pdf", "PDF-forms"]);
    expect(filterNames(names, "WRIT")).toEqual(["docx-writer"]);
  });
});

describe("hasRules", () => {
  it("is false with no saved entry or an empty one", () => {
    expect(hasRules(undefined)).toBe(false);
    expect(hasRules({ keywords: [], regex: [], globs: [], muted: false })).toBe(false);
  });
  it("is true with any keyword, pattern, file pattern or mute", () => {
    expect(hasRules({ keywords: ["pdf"], regex: [], globs: [], muted: false })).toBe(true);
    expect(hasRules({ keywords: [], regex: [], globs: [], muted: true })).toBe(true);
  });
});

describe("resultTally", () => {
  const m = (action: "load" | "suggest") => ({ name: action, action, reason: "", score: 1 });
  it("counts loads and suggestions", () => {
    expect(resultTally([m("load"), m("suggest"), m("suggest")])).toBe("1 would load, 2 suggested");
  });
  it("leaves out a side with none", () => {
    expect(resultTally([m("load"), m("load")])).toBe("2 would load");
    expect(resultTally([m("suggest")])).toBe("1 suggested");
  });
});