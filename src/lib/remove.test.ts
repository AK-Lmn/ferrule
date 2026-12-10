import { describe, expect, it } from "vitest";
import { removedSummary, resolvedSummary, restoredSummary } from "./remove";

const r = (removed: number, leftAlone: number) => ({
  name: "pdf",
  backupId: "1-pdf",
  removed: Array.from({ length: removed }, (_, i) => `C:/h${i}/pdf`),
  leftAlone: Array.from({ length: leftAlone }, (_, i) => `C:/c${i}/pdf`),
});

describe("removedSummary", () => {
  it("counts the harness folders it was removed from", () => {
    expect(removedSummary(r(2, 0))).toBe("Removed pdf and its 2 deployments.");
    expect(removedSummary(r(1, 0))).toBe("Removed pdf and its 1 deployment.");
  });
  it("says so when it was not deployed anywhere", () => {
    expect(removedSummary(r(0, 0))).toBe("Removed pdf.");
  });
  it("mentions edited copies that stayed", () => {
    expect(removedSummary(r(1, 1))).toBe("Removed pdf and its 1 deployment. 1 copy with local edits was left alone.");
    expect(removedSummary(r(0, 2))).toBe("Removed pdf. 2 copies with local edits were left alone.");
  });
});

describe("restoredSummary", () => {
  it("names what came back and what could not", () => {
    expect(restoredSummary("pdf", { skillId: "x", restored: ["a", "b"], skipped: [] })).toBe("Put pdf back with 2 deployments.");
    expect(restoredSummary("pdf", { skillId: "x", restored: [], skipped: ["C:/h/pdf"] })).toBe(
      "Put pdf back. 1 deployment could not be restored because something else is there now: C:/h/pdf",
    );
  });
});

describe("resolvedSummary", () => {
  it("says how many copies went and where the kept one was linked", () => {
    const removed = [r(1, 0), r(0, 0)];
    expect(resolvedSummary("pdf", { kept: "C:/s/pdf", removed, linked: ["codex"] }, ["Codex"])).toBe(
      "Kept pdf and removed 2 other copies. Linked it into Codex.",
    );
    expect(resolvedSummary("pdf", { kept: "C:/s/pdf", removed: [r(1, 0)], linked: [] }, [])).toBe("Kept pdf and removed 1 other copy.");
  });
});
