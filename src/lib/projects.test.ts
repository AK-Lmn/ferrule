import { describe, expect, it } from "vitest";
import { projectSummary } from "./projects";
import type { ProjectScan } from "./types";

const proj = (n: number, error: string | null = null): ProjectScan => ({
  dir: "C:/p",
  name: "p",
  error,
  skills: Array.from({ length: n }, (_, i) => ({ name: `s${i}`, description: "", path: `C:/p/${i}`, place: ".claude/skills", harnesses: ["Claude Code"] })),
});

describe("projectSummary", () => {
  it("counts skills across projects", () => {
    expect(projectSummary([proj(3), proj(1)])).toBe("4 skills in 2 projects");
    expect(projectSummary([proj(1)])).toBe("1 skill in 1 project");
  });
  it("invites adding a project when there are none", () => {
    expect(projectSummary([])).toBe("Add a project folder to see the skills that live inside it.");
  });
});
