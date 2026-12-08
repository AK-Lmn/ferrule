import { describe, expect, it } from "vitest";
import { defaultTargets, filterPreview, folderNameProblem, installSummary, looksLikeLink, suggestFolder } from "./install";
import type { HarnessInfo, InstallResult, PreviewSkill } from "./types";

const harness = (id: string, over: Partial<HarnessInfo> = {}): HarnessInfo => ({
  id,
  displayName: id === "claude-code" ? "Claude Code" : id,
  skillsDir: `C:/h/${id}`,
  legacyDirs: [],
  detected: true,
  supportsHooks: "no",
  linkMode: "junction",
  skillCount: 0,
  error: null,
  note: null,
  ...over,
});

describe("looksLikeLink", () => {
  it("accepts GitHub links and owner/repo shorthands", () => {
    for (const t of [
      "https://github.com/acme/tools",
      "  github.com/acme/tools/tree/main/skills/pdf  ",
      "acme/tools",
      "acme/tools@pdf-review",
    ]) {
      expect(looksLikeLink(t), t).toBe(true);
    }
  });

  it("accepts full paths on this PC, quoted or not", () => {
    for (const t of ["C:\\Users\\me\\skill", "C:/Users/me/skill.zip", '"C:\\Users\\me\\my skill"', "\\\\server\\share\\skills"]) {
      expect(looksLikeLink(t), t).toBe(true);
    }
  });

  it("rejects empty text and things that are plainly not links", () => {
    for (const t of ["", "   ", "pdf-review", "just some words", "skill\\sub", "./skill", "C:"]) {
      expect(looksLikeLink(t), t).toBe(false);
    }
  });
});

describe("defaultTargets", () => {
  it("preselects harnesses that are installed and have a global folder", () => {
    const hs = [
      harness("claude-code"),
      harness("codex", { detected: false }),
      harness("paseo", { skillsDir: null }),
      harness("antigravity"),
    ];
    expect(defaultTargets(hs)).toEqual(["claude-code", "antigravity"]);
  });

  it("leaves the shared .agents folder unticked, though it stays selectable", () => {
    expect(defaultTargets([harness("claude-code"), harness("agents")])).toEqual(["claude-code"]);
  });
});

describe("suggestFolder", () => {
  it("keeps the folder name unless it is taken by a different skill", () => {
    expect(suggestFolder("pdf", "fresh")).toBe("pdf");
    expect(suggestFolder("pdf", "installed")).toBe("pdf");
    expect(suggestFolder("pdf", "conflict")).toBe("pdf-2");
  });
});

describe("folderNameProblem", () => {
  it("passes ordinary names", () => {
    for (const n of ["pdf", "pdf-2", "My_skill.v2"]) expect(folderNameProblem(n), n).toBeUndefined();
  });

  it("explains what is wrong with unusable ones", () => {
    for (const n of ["", "  ", "a/b", "a\\b", "..", ".hidden", "con", "a:b"]) {
      expect(folderNameProblem(n), JSON.stringify(n)).toMatch(/\S/);
    }
  });
});

describe("installSummary", () => {
  const result = (over: Partial<InstallResult> = {}): InstallResult => ({
    skillId: "C:/s/pdf",
    name: "pdf",
    folder: "pdf",
    alreadyInstalled: false,
    harnesses: [
      { harnessId: "claude-code", ok: true, error: null },
      { harnessId: "codex", ok: true, error: null },
    ],
    ...over,
  });
  const names = [harness("claude-code"), harness("codex")];

  it("says where the skill went when everything worked", () => {
    expect(installSummary(result(), names)).toEqual({
      ok: true,
      text: "Installed pdf and turned it on in Claude Code and codex.",
      problems: [],
    });
  });

  it("says so when the shared folder already had it", () => {
    expect(installSummary(result({ alreadyInstalled: true }), names).text).toMatch(/already in the shared folder/i);
  });

  it("keeps the success and lists each harness that failed", () => {
    const s = installSummary(
      result({
        harnesses: [
          { harnessId: "claude-code", ok: true, error: null },
          { harnessId: "codex", ok: false, error: "Codex does not look installed" },
        ],
      }),
      names,
    );
    expect(s.ok).toBe(false);
    expect(s.text).toMatch(/installed pdf/i);
    expect(s.text).toMatch(/turned it on in Claude Code/);
    expect(s.problems).toEqual(["codex: Codex does not look installed"]);
  });

  it("falls back to the id for a harness it does not know", () => {
    const s = installSummary(result({ harnesses: [{ harnessId: "ghost", ok: false, error: "unknown harness" }] }), names);
    expect(s.problems).toEqual(["ghost: unknown harness"]);
  });
});

describe("filterPreview", () => {
  const s = (name: string, description: string, subpath: string): PreviewSkill => ({ name, description, subpath, folder: name, status: "fresh" });
  const skills = [s("pdf", "Read and fill PDF forms", "skills/pdf"), s("docx", "Write Word files", "skills/docx"), s("xlsx", "Spreadsheets", "office/xlsx")];
  it("keeps every skill, with its index, for a blank query", () => {
    expect(filterPreview(skills, " ").map((x) => x.index)).toEqual([0, 1, 2]);
  });
  it("matches name, description or folder, ignoring case", () => {
    expect(filterPreview(skills, "WORD").map((x) => x.skill.name)).toEqual(["docx"]);
    expect(filterPreview(skills, "office").map((x) => x.index)).toEqual([2]);
    expect(filterPreview(skills, "pdf").map((x) => x.index)).toEqual([0]);
  });
});