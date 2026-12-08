import { describe, expect, it } from "vitest";
import { appliedSummary, canPreview, canUndo, sharedNote, sharpenStatus } from "./sharpen";
import type { SharpenApplied, SharpenItem } from "./types";

const item = (over: Partial<SharpenItem> = {}): SharpenItem => ({
  id: "C:/s/docx",
  name: "docx",
  description: "Edits Word documents.",
  matchedBy: ["Codex"],
  usedBy: ["Codex"],
  keywords: 2,
  muted: false,
  state: "plain",
  ...over,
});

describe("sharpenStatus", () => {
  it("is Ready with keywords and untouched", () => {
    expect(sharpenStatus(item())).toEqual({ label: "Ready", tone: "off" });
  });
  it("says when there are no keywords yet", () => {
    expect(sharpenStatus(item({ keywords: 0 }))).toEqual({ label: "No keywords yet", tone: "off" });
  });
  it("shows a sharpened skill as done", () => {
    expect(sharpenStatus(item({ state: "sharpened" }))).toEqual({ label: "Sharpened", tone: "on" });
  });
  it("flags a description edited since", () => {
    expect(sharpenStatus(item({ state: "edited" }))).toEqual({ label: "Edited since", tone: "warn" });
  });
  it("a muted skill is left alone, whatever else is true", () => {
    expect(sharpenStatus(item({ muted: true, state: "sharpened" }))).toEqual({ label: "Muted", tone: "off" });
  });
});

describe("canPreview and canUndo", () => {
  it("preview is off only for a muted skill", () => {
    expect(canPreview(item())).toBe(true);
    expect(canPreview(item({ keywords: 0 }))).toBe(true);
    expect(canPreview(item({ muted: true }))).toBe(false);
  });
  it("undo is offered only while the description is still the one Ferrule wrote", () => {
    expect(canUndo(item({ state: "sharpened" }))).toBe(true);
    expect(canUndo(item({ state: "edited" }))).toBe(false);
    expect(canUndo(item())).toBe(false);
  });
});

describe("sharedNote", () => {
  it("is empty when only the matching harnesses have it", () => {
    expect(sharedNote(item())).toBeUndefined();
  });
  it("names the other harnesses that will see the new description", () => {
    const note = sharedNote(item({ usedBy: ["Codex", "Claude Code", "OpenCode"] }));
    expect(note).toContain("Claude Code and OpenCode");
    expect(note).toContain("same file");
  });
  it("does not repeat a harness that matches it", () => {
    expect(sharedNote(item({ matchedBy: ["Codex", "Antigravity"], usedBy: ["Codex", "Antigravity", "Claude Code"] }))).toContain("Claude Code");
    expect(sharedNote(item({ matchedBy: ["Codex", "Antigravity"], usedBy: ["Codex", "Antigravity"] }))).toBeUndefined();
  });
});

describe("appliedSummary", () => {
  const done = (over: Partial<SharpenApplied> = {}): SharpenApplied => ({ backup: "C:/F/backups/001-SKILL.md", refreshed: [], skippedCopies: [], ...over });
  it("names the backup", () => {
    expect(appliedSummary(done())).toBe("Done. The file from before is saved at C:/F/backups/001-SKILL.md.");
  });
  it("counts refreshed copies", () => {
    expect(appliedSummary(done({ refreshed: ["a"] }))).toContain("1 copy brought up to date");
    expect(appliedSummary(done({ refreshed: ["a", "b"] }))).toContain("2 copies brought up to date");
  });
  it("warns about copies it left alone", () => {
    const text = appliedSummary(done({ skippedCopies: ["C:/g/docx"] }));
    expect(text).toContain("1 copy left as it was");
    expect(text).toContain("Drift");
  });
});
