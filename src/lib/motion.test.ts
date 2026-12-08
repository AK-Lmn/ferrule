import { describe, expect, it } from "vitest";
import { countAt } from "./motion";

describe("countAt", () => {
  it("starts at the old figure and lands exactly on the new one", () => {
    expect(countAt(0, 251, 0)).toBe(0);
    expect(countAt(0, 251, 1)).toBe(251);
  });

  it("eases out, so most of the distance is covered early", () => {
    expect(countAt(0, 100, 0.5)).toBeGreaterThan(50);
    expect(countAt(0, 100, 0.5)).toBeLessThan(100);
  });

  it("counts down as well as up, and always shows whole numbers", () => {
    const mid = countAt(49, 12, 0.3);
    expect(Number.isInteger(mid)).toBe(true);
    expect(mid).toBeLessThan(49);
    expect(mid).toBeGreaterThan(12);
  });

  it("clamps progress outside 0 to 1", () => {
    expect(countAt(5, 10, -1)).toBe(5);
    expect(countAt(5, 10, 2)).toBe(10);
  });
});
