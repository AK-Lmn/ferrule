import { describe, expect, it } from "vitest";
import { nameFor, summarizeUpdates, updatableTogether, updateRows } from "./updates";
import type { Skill, UpdateStatus } from "./types";

const st = (skillId: string, state: UpdateStatus["state"], over: Partial<UpdateStatus> = {}): UpdateStatus => ({
  skillId,
  source: `https://github.com/acme/tools/tree/HEAD/skills/${skillId.split("/").pop()}`,
  state,
  localChanges: false,
  message: null,
  ...over,
});

const skill = (id: string, name: string): Skill => ({ id, name, description: "", contentHash: "", deployments: [] });

describe("nameFor", () => {
  it("uses the library name, matching the path the way Windows does", () => {
    expect(nameFor("C:/Users/demo/.skills/pdf", [skill("c:\\users\\demo\\.skills\\pdf", "PDF reader")])).toBe("PDF reader");
  });
  it("falls back to the folder name", () => {
    expect(nameFor("C:\\Users\\demo\\.skills\\pdf", [])).toBe("pdf");
  });
});

describe("updateRows", () => {
  it("keeps only what needs a look, updates first", () => {
    const rows = updateRows([st("C:/s/a", "up-to-date"), st("C:/s/b", "unavailable", { message: "gone" }), st("C:/s/c", "available")]);
    expect(rows.map((r) => r.skillId)).toEqual(["C:/s/c", "C:/s/b"]);
  });
});

describe("summarizeUpdates", () => {
  it("says nothing before a check", () => {
    expect(summarizeUpdates(undefined)).toBe("");
  });
  it("says when nothing is installed from GitHub", () => {
    expect(summarizeUpdates([])).toBe("No skills were installed from GitHub, so there is nothing to check.");
  });
  it("says when everything is current", () => {
    expect(summarizeUpdates([st("C:/s/a", "up-to-date"), st("C:/s/b", "up-to-date")])).toBe("All 2 skills from GitHub are up to date.");
    expect(summarizeUpdates([st("C:/s/a", "up-to-date")])).toBe("The 1 skill from GitHub is up to date.");
  });
  it("counts updates and failures", () => {
    expect(summarizeUpdates([st("C:/s/a", "available"), st("C:/s/b", "up-to-date")])).toBe("1 update available");
    expect(summarizeUpdates([st("C:/s/a", "available"), st("C:/s/b", "available"), st("C:/s/c", "unavailable")])).toBe(
      "2 updates available, 1 could not be checked",
    );
    expect(summarizeUpdates([st("C:/s/c", "unavailable")])).toBe("1 skill could not be checked");
  });
});

describe("updatableTogether", () => {
  const st = (skillId: string, state: UpdateStatus["state"], localChanges = false): UpdateStatus => ({ skillId, source: "s", state, localChanges, message: null });
  it("takes available updates without local edits, in order", () => {
    const list = [st("a", "available"), st("b", "available", true), st("c", "up-to-date"), st("d", "unavailable"), st("e", "available")];
    expect(updatableTogether(list).map((s) => s.skillId)).toEqual(["a", "e"]);
  });
  it("is empty before a check", () => {
    expect(updatableTogether(undefined)).toEqual([]);
  });
});
