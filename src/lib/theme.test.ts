import { describe, expect, it } from "vitest";
import html from "../../index.html?raw";
import { APPEARANCE_KEY, applyTheme, readAppearance, resolveTheme, writeAppearance, type ThemeTarget } from "./theme";
import type { KeyValue } from "./updatePrefs";

function memory(initial: Record<string, string> = {}): KeyValue & { data: Record<string, string> } {
  const data = { ...initial };
  return {
    data,
    getItem: (k) => (k in data ? data[k] : null),
    setItem: (k, v) => {
      data[k] = v;
    },
  };
}

function target(): ThemeTarget {
  return { dataset: {}, style: { colorScheme: "" } };
}

describe("readAppearance", () => {
  it("follows Windows when nothing is saved", () => {
    expect(readAppearance(memory())).toBe("system");
  });
  it("reads a saved choice", () => {
    expect(readAppearance(memory({ [APPEARANCE_KEY]: "dark" }))).toBe("dark");
    expect(readAppearance(memory({ [APPEARANCE_KEY]: "light" }))).toBe("light");
  });
  it("falls back to following Windows when the saved value is not one of the three", () => {
    expect(readAppearance(memory({ [APPEARANCE_KEY]: "sepia" }))).toBe("system");
  });
  it("falls back to following Windows when storage throws", () => {
    const broken: KeyValue = {
      getItem: () => {
        throw new Error("denied");
      },
      setItem: () => {},
    };
    expect(readAppearance(broken)).toBe("system");
  });
});

describe("writeAppearance", () => {
  it("saves the choice so readAppearance returns it", () => {
    const store = memory();
    writeAppearance(store, "light");
    expect(readAppearance(store)).toBe("light");
  });
  it("ignores a storage failure", () => {
    const full: KeyValue = {
      getItem: () => null,
      setItem: () => {
        throw new Error("full");
      },
    };
    expect(() => writeAppearance(full, "dark")).not.toThrow();
  });
});

describe("resolveTheme", () => {
  it("follows Windows for system", () => {
    expect(resolveTheme("system", true)).toBe("dark");
    expect(resolveTheme("system", false)).toBe("light");
  });
  it("keeps an explicit choice whatever Windows says", () => {
    expect(resolveTheme("light", true)).toBe("light");
    expect(resolveTheme("dark", false)).toBe("dark");
  });
});

describe("applyTheme", () => {
  it("marks the root and tells the webview which scheme its own controls should use", () => {
    const root = target();
    applyTheme(root, "dark");
    expect(root.dataset.theme).toBe("dark");
    expect(root.style.colorScheme).toBe("dark");
    applyTheme(root, "light");
    expect(root.dataset.theme).toBe("light");
    expect(root.style.colorScheme).toBe("light");
  });
});

// index.html sets the theme before the first paint, so a dark window never flashes white.
// It cannot import this module, so run it and check it agrees with resolveTheme.
describe("the startup script in index.html", () => {
  const script = /<script>([\s\S]*?)<\/script>/.exec(html)?.[1] ?? "";

  const run = (saved: string | null, systemDark: boolean) => {
    const root = target();
    const win = {
      localStorage: { getItem: (k: string) => (k === APPEARANCE_KEY ? saved : null) },
      matchMedia: (q: string) => ({ matches: q === "(prefers-color-scheme: dark)" && systemDark }),
    };
    new Function("window", "document", script)(win, { documentElement: root });
    return root;
  };

  it("sits in the head, before the app's module script", () => {
    expect(script).not.toBe("");
    expect(html.indexOf(script)).toBeLessThan(html.indexOf("</head>"));
  });

  it.each([
    [null, false],
    [null, true],
    ["system", true],
    ["light", true],
    ["dark", false],
    ["sepia", true],
  ])("with %s saved and Windows dark = %s it matches resolveTheme", (saved, systemDark) => {
    const root = run(saved, systemDark);
    const expected = resolveTheme(readAppearance(memory(saved === null ? {} : { [APPEARANCE_KEY]: saved })), systemDark);
    expect(root.dataset.theme).toBe(expected);
    expect(root.style.colorScheme).toBe(expected);
  });

  it("still paints light when storage throws", () => {
    const root = target();
    const win = {
      localStorage: {
        getItem: () => {
          throw new Error("denied");
        },
      },
      matchMedia: () => ({ matches: false }),
    };
    new Function("window", "document", script)(win, { documentElement: root });
    expect(root.dataset.theme).toBe("light");
  });
});
