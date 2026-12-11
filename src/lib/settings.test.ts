import { describe, expect, it } from "vitest";
import { addCustom, buildSettings, changedKeys, customId, isAbsolutePath, isDirty, modeWarning, toDraft, validateDraft } from "./settings";
import type { HarnessSetting, SettingsView } from "./types";

const h = (id: string, dir: string | null, mode: HarnessSetting["defaultLinkMode"] = "junction"): HarnessSetting => ({
  id,
  displayName: id,
  defaultSkillsDir: dir,
  defaultLinkMode: mode,
  note: null,
});

const view = (over: Partial<SettingsView["settings"]> = {}): SettingsView => ({
  settings: { sharedDir: "C:\\Users\\k\\.skills", harnessOverrides: {}, linkModeOverrides: {}, customHarnesses: [], ...over },
  defaultSharedDir: "C:\\Users\\k\\.skills",
  harnesses: [
    h("claude-code", "C:\\Users\\k\\.claude\\skills"),
    h("codex", "C:\\Users\\k\\.codex\\skills"),
    h("antigravity", "C:\\Users\\k\\.gemini\\config\\skills", "copy"),
    h("paseo", null),
  ],
});

describe("isAbsolutePath", () => {
  it("accepts drive and UNC paths with either slash", () => {
    for (const p of ["C:\\a", "c:/a", "D:\\", "\\\\server\\share\\a"]) expect(isAbsolutePath(p), p).toBe(true);
  });
  it("rejects relative and empty paths", () => {
    for (const p of ["", "a\\b", ".\\a", "..\\a", "/a", "C:a", "\\\\"]) expect(isAbsolutePath(p), p).toBe(false);
  });
});

describe("toDraft", () => {
  it("starts from the effective values, defaults filled in", () => {
    const d = toDraft(view({ harnessOverrides: { codex: "D:\\codex" } }));
    expect(d.sharedDir).toBe("C:\\Users\\k\\.skills");
    expect(d.harnesses["claude-code"]).toEqual({ dir: "C:\\Users\\k\\.claude\\skills", mode: "junction" });
    expect(d.harnesses.codex.dir).toBe("D:\\codex");
    expect(d.harnesses.antigravity.mode).toBe("copy");
    expect(d.harnesses.paseo).toEqual({ dir: "", mode: "junction" });
  });

  it("uses a saved mode override", () => {
    const d = toDraft(view({ linkModeOverrides: { codex: "copy" } }));
    expect(d.harnesses.codex.mode).toBe("copy");
  });
});

describe("buildSettings", () => {
  it("stores nothing for harnesses left at their defaults", () => {
    const v = view();
    expect(buildSettings(toDraft(v), v)).toEqual({ sharedDir: "C:\\Users\\k\\.skills", harnessOverrides: {}, linkModeOverrides: {}, customHarnesses: [] });
  });

  it("stores only what differs, trimmed", () => {
    const v = view();
    const d = toDraft(v);
    d.sharedDir = "  D:\\store  ";
    d.harnesses.codex.dir = " D:\\my-codex ";
    d.harnesses["claude-code"].mode = "copy";
    d.harnesses.paseo.dir = "E:\\paseo-skills";
    expect(buildSettings(d, v)).toEqual({
      sharedDir: "D:\\store",
      harnessOverrides: { codex: "D:\\my-codex", paseo: "E:\\paseo-skills" },
      linkModeOverrides: { "claude-code": "copy" },
      customHarnesses: [],
    });
  });

  it("treats a path that only differs by case or slashes as the default", () => {
    const v = view();
    const d = toDraft(v);
    d.harnesses.codex.dir = "c:/users/K/.codex/skills/";
    expect(buildSettings(d, v).harnessOverrides).toEqual({});
  });

  it("turns a blank folder back into the default", () => {
    const v = view({ harnessOverrides: { codex: "D:\\codex" } });
    const d = toDraft(v);
    d.harnesses.codex.dir = "   ";
    expect(buildSettings(d, v).harnessOverrides).toEqual({});
  });
});

describe("validateDraft", () => {
  it("passes untouched settings", () => {
    const v = view();
    expect(validateDraft(toDraft(v), v)).toEqual({});
  });

  it("flags a relative shared folder and a blank one", () => {
    const v = view();
    for (const bad of ["skills", "   "]) {
      const d = toDraft(v);
      d.sharedDir = bad;
      expect(validateDraft(d, v).shared, bad).toMatch(/full path/i);
    }
  });

  it("flags a relative harness folder under that harness", () => {
    const v = view();
    const d = toDraft(v);
    d.harnesses.codex.dir = "relative\\skills";
    expect(validateDraft(d, v).codex).toMatch(/full path/i);
    expect(validateDraft(d, v)["claude-code"]).toBeUndefined();
  });

  it("flags two harnesses pointed at one folder, ignoring case and slashes", () => {
    const v = view();
    const d = toDraft(v);
    d.harnesses.codex.dir = "c:/users/k/.claude/skills/";
    const errors = validateDraft(d, v);
    expect(errors.codex).toMatch(/claude-code/);
    expect(errors["claude-code"]).toMatch(/codex/);
  });

  it("allows a harness with no folder to stay blank", () => {
    const v = view();
    expect(validateDraft(toDraft(v), v).paseo).toBeUndefined();
  });
});

describe("isDirty", () => {
  it("is false until something changes, and false again when it is changed back", () => {
    const v = view();
    const d = toDraft(v);
    expect(isDirty(d, v)).toBe(false);
    d.harnesses.codex.mode = "copy";
    expect(isDirty(d, v)).toBe(true);
    d.harnesses.codex.mode = "junction";
    expect(isDirty(d, v)).toBe(false);
  });

  it("ignores a typed-over default that means the same thing", () => {
    const v = view();
    const d = toDraft(v);
    d.sharedDir = "c:/users/K/.skills/";
    expect(isDirty(d, v)).toBe(false);
  });
});

describe("modeWarning", () => {
  it("warns when a harness that needs copies is set to a link", () => {
    expect(modeWarning(h("antigravity", "C:\\x", "copy"), "junction")).toMatch(/real copies/i);
  });
  it("says nothing otherwise", () => {
    expect(modeWarning(h("antigravity", "C:\\x", "copy"), "copy")).toBeUndefined();
    expect(modeWarning(h("claude-code", "C:\\x", "junction"), "copy")).toBeUndefined();
  });
});

describe("changedKeys", () => {
  it("names each harness, and the shared folder, whose saved value would change", () => {
    const v = view();
    const d = toDraft(v);
    d.sharedDir = "D:\\skills";
    d.harnesses.codex.mode = "copy";
    d.harnesses["claude-code"].dir = "C:/Users/k/.claude/skills/";
    expect([...changedKeys(d, v)].sort()).toEqual(["codex", "shared"]);
  });

  it("treats a cleared folder as the default, so it is not a change", () => {
    const v = view();
    const d = toDraft(v);
    d.harnesses.codex.dir = "  ";
    expect(changedKeys(d, v).size).toBe(0);
  });

  it("sees a folder change on a harness with no default", () => {
    const v = view();
    const d = toDraft(v);
    d.harnesses.paseo.dir = "D:\\paseo";
    expect([...changedKeys(d, v)]).toEqual(["paseo"]);
  });
});
describe("harnesses you add", () => {
  const zed = { id: "custom-zed", displayName: "Zed", skillsDir: "D:\\zed\\skills", linkMode: "junction" as const };

  it("makes an id from the name that cannot clash with a built-in one", () => {
    expect(customId("Zed Editor", [])).toBe("custom-zed-editor");
    expect(customId("  ", [])).toBe("custom-harness");
    expect(customId("Zed", ["custom-zed"])).toBe("custom-zed-2");
    expect(customId("Ünïcode!", [])).toBe("custom-unicode");
  });

  it("starts from the saved ones and saves them back unchanged", () => {
    const v = view({ customHarnesses: [zed] });
    const d = toDraft(v);
    expect(d.custom).toEqual([zed]);
    expect(buildSettings(d, v).customHarnesses).toEqual([zed]);
    expect(isDirty(d, v)).toBe(false);
  });

  it("a new one gets its id from its name when saved", () => {
    const v = view();
    const d = addCustom(toDraft(v));
    d.custom[0] = { ...d.custom[0], displayName: " My Tool ", skillsDir: " D:\\tool\\skills " };
    expect(buildSettings(d, v).customHarnesses).toEqual([
      { id: "custom-my-tool", displayName: "My Tool", skillsDir: "D:\\tool\\skills", linkMode: "junction" },
    ]);
    expect(isDirty(d, v)).toBe(true);
    expect(changedKeys(d, v).has("custom")).toBe(true);
  });

  it("a saved one keeps its id when renamed, so its records still match", () => {
    const v = view({ customHarnesses: [zed] });
    const d = toDraft(v);
    d.custom[0] = { ...d.custom[0], displayName: "Zed Preview" };
    expect(buildSettings(d, v).customHarnesses[0].id).toBe("custom-zed");
  });

  it("removing one is a change", () => {
    const v = view({ customHarnesses: [zed] });
    expect(isDirty({ ...toDraft(v), custom: [] }, v)).toBe(true);
  });

  it("needs a name and a full folder path", () => {
    const v = view();
    const d = addCustom(toDraft(v));
    const errors = validateDraft(d, v);
    expect(errors["custom:0:name"]).toMatch(/name/i);
    expect(errors["custom:0:dir"]).toMatch(/full path/i);
  });

  it("refuses a folder another harness or the shared copy already uses", () => {
    const v = view();
    for (const taken of ["C:\\Users\\k\\.claude\\skills", "c:/users/k/.skills/", "D:\\zed\\skills"]) {
      const d = { ...toDraft(v), custom: [zed, { ...zed, id: "", displayName: "Other", skillsDir: taken }] };
      expect(validateDraft(d, v)["custom:1:dir"], taken).toMatch(/same folder/i);
    }
  });
});
