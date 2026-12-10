import { describe, expect, it } from "vitest";
import { formatSize, sourceLine, stripFrontmatter } from "./detail";

describe("formatSize", () => {
  it("uses bytes, then KB and MB with one decimal", () => {
    expect(formatSize(43)).toBe("43 B");
    expect(formatSize(1536)).toBe("1.5 KB");
    expect(formatSize(3 * 1024 * 1024)).toBe("3.0 MB");
  });
});

describe("sourceLine", () => {
  const rec = { skillId: "x", source: "https://github.com/o/r/tree/main/pdf", installedAt: "2026-12-01T10:00:00Z", contentHash: "h" };
  it("names the link and the install date", () => {
    expect(sourceLine(rec)).toBe("Installed from https://github.com/o/r/tree/main/pdf on 2026-12-01");
  });
  it("adds the last update", () => {
    expect(sourceLine({ ...rec, updatedAt: "2026-12-09T08:00:00Z" })).toBe(
      "Installed from https://github.com/o/r/tree/main/pdf on 2026-12-01, updated 2026-12-09",
    );
  });
  it("says when Ferrule did not install it", () => {
    expect(sourceLine(null)).toBe("Not installed by Ferrule, so its source is unknown");
  });
});

describe("stripFrontmatter", () => {
  it("drops the frontmatter block so the body reads first", () => {
    expect(stripFrontmatter("---\nname: pdf\n---\n\n# PDF\nText\n")).toBe("# PDF\nText\n");
  });
  it("leaves text without frontmatter alone", () => {
    expect(stripFrontmatter("# PDF\n")).toBe("# PDF\n");
  });
});
