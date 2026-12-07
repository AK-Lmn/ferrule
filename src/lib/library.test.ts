import { describe, expect, it } from "vitest";
import { filterSkills, libraryStats, skillState, duplicateGroupFor } from "./library";
import type { DuplicateGroup, HarnessInfo, ScanResult, Skill } from "./types";

const dep = (harnessId: string, legacy = false) => ({
  harnessId,
  path: `C:/h/${harnessId}/x`,
  kind: "folder" as const,
  legacy,
});

const skill = (name: string, description: string, deployments = [dep("claude-code")]): Skill => ({
  id: `C:/store/${name}`,
  name,
  description,
  contentHash: `hash-${name}`,
  deployments,
});

const harness = (id: string, detected = true): HarnessInfo => ({
  id,
  displayName: id,
  skillsDir: `C:/h/${id}`,
  legacyDirs: [],
  detected,
  supportsHooks: "best-effort",
  linkMode: "symlink",
  skillCount: 0,
  error: null,
  note: null,
});

describe("filterSkills", () => {
  const skills = [
    skill("pdf-review", "Review PDF files"),
    skill("caveman", "Terse voice", [dep("codex")]),
    skill("graphify", "Dependency graphs of a codebase", [dep("claude-code"), dep("codex")]),
  ];

  it("matches the query against name and description, case-insensitively", () => {
    expect(filterSkills(skills, { query: "PDF" }).map((s) => s.name)).toEqual(["pdf-review"]);
    expect(filterSkills(skills, { query: "codebase" }).map((s) => s.name)).toEqual(["graphify"]);
  });

  it("trims the query and treats blank as no filter", () => {
    expect(filterSkills(skills, { query: "   " })).toHaveLength(3);
  });

  it("keeps only skills deployed to the chosen harness", () => {
    expect(filterSkills(skills, { harnessId: "codex" }).map((s) => s.name)).toEqual(["caveman", "graphify"]);
  });

  it("combines query and harness filters", () => {
    expect(filterSkills(skills, { query: "graph", harnessId: "claude-code" }).map((s) => s.name)).toEqual(["graphify"]);
  });

  it("can show only skills that belong to a duplicate group", () => {
    const dupIds = new Set([skills[0].id]);
    expect(filterSkills(skills, { onlyDuplicates: true, duplicateIds: dupIds }).map((s) => s.name)).toEqual(["pdf-review"]);
  });

  it("sorts by name, case-insensitively", () => {
    const out = filterSkills([skill("b-skill", ""), skill("A-skill", "")], {});
    expect(out.map((s) => s.name)).toEqual(["A-skill", "b-skill"]);
  });
});

describe("skillState", () => {
  it("is visible when at least one deployment is in a live folder", () => {
    expect(skillState(skill("a", "", [dep("x", true), dep("y")]))).toBe("visible");
  });

  it("is invisible when every deployment is in a legacy folder", () => {
    expect(skillState(skill("a", "", [dep("x", true)]))).toBe("invisible");
  });
});

describe("libraryStats", () => {
  const dupes: DuplicateGroup[] = [{ id: 1, matchedBy: ["hash"], skillIds: ["a", "b"] }];
  const scan: ScanResult = {
    harnesses: [harness("claude-code"), harness("codex"), harness("paseo", false)],
    skills: [skill("one", ""), skill("two", "", [dep("x", true)])],
    duplicates: dupes,
    problems: [],
    scanMs: 12,
  };

  it("counts skills, connected harnesses, duplicate groups and invisible skills", () => {
    expect(libraryStats(scan)).toEqual({ skills: 2, harnesses: 2, duplicateGroups: 1, invisible: 1 });
  });
});

describe("duplicateGroupFor", () => {
  it("finds the group that holds a skill", () => {
    const groups: DuplicateGroup[] = [{ id: 7, matchedBy: ["name"], skillIds: ["p", "q"] }];
    expect(duplicateGroupFor("q", groups)?.id).toBe(7);
    expect(duplicateGroupFor("z", groups)).toBeUndefined();
  });
});