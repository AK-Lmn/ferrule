import { describe, expect, it } from "vitest";
import { harnessLogo } from "./logos";

describe("harnessLogo", () => {
  it("has a one-colour mark for every known harness", () => {
    for (const id of ["claude-code", "codex", "opencode", "antigravity", "paseo", "agents"]) {
      const logo = harnessLogo(id);
      expect(logo, id).toBeDefined();
      expect(logo?.viewBox).toMatch(/^0 0 \d+ \d+$/);
      expect(logo?.d.length).toBeGreaterThan(20);
    }
  });

  it("has none for a harness it does not know, so the letters show instead", () => {
    expect(harnessLogo("zed")).toBeUndefined();
  });
});
