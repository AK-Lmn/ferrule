// Light or dark. The choice is kept in the webview's localStorage so index.html can read it
// before the first paint; "system" follows the Windows app mode and changes with it.

import type { KeyValue } from "./updatePrefs";

export type Appearance = "system" | "light" | "dark";
export type Theme = "light" | "dark";

// index.html reads this key too. Keep the two in step; theme.test.ts runs that script.
export const APPEARANCE_KEY = "ferrule.appearance";

/** The parts of <html> that applyTheme sets, so tests can pass a plain object. */
export type ThemeTarget = { dataset: Record<string, string | undefined>; style: { colorScheme: string } };

export function readAppearance(store: Pick<KeyValue, "getItem">): Appearance {
  try {
    const v = store.getItem(APPEARANCE_KEY);
    return v === "light" || v === "dark" ? v : "system";
  } catch {
    return "system";
  }
}

/** Saves the choice. A storage failure is ignored: the choice then lasts until Ferrule closes. */
export function writeAppearance(store: KeyValue, appearance: Appearance): void {
  try {
    store.setItem(APPEARANCE_KEY, appearance);
  } catch {
    // Nothing useful to tell the user.
  }
}

export function resolveTheme(appearance: Appearance, systemDark: boolean): Theme {
  return appearance === "system" ? (systemDark ? "dark" : "light") : appearance;
}

export function applyTheme(root: ThemeTarget, theme: Theme): void {
  root.dataset.theme = theme;
  // Scrollbars, the date picker and other webview controls follow this.
  root.style.colorScheme = theme;
}

const DARK_QUERY = "(prefers-color-scheme: dark)";

// The Windows title bar is drawn by the OS. Tell it the choice, or null to follow Windows.
async function setWindowTheme(appearance: Appearance): Promise<void> {
  if (!("__TAURI_INTERNALS__" in window)) return;
  try {
    const { getCurrentWindow } = await import("@tauri-apps/api/window");
    await getCurrentWindow().setTheme(appearance === "system" ? null : appearance);
  } catch (e) {
    console.warn("could not set the window theme:", e);
  }
}

function render(appearance: Appearance): void {
  applyTheme(document.documentElement, resolveTheme(appearance, window.matchMedia(DARK_QUERY).matches));
}

/** Changes the theme now and remembers it. */
export function setAppearance(appearance: Appearance): void {
  writeAppearance(window.localStorage, appearance);
  render(appearance);
  void setWindowTheme(appearance);
}

/** Called once at startup: applies the saved choice and follows Windows while it is "system". */
export function startTheme(): void {
  const appearance = readAppearance(window.localStorage);
  render(appearance);
  if (appearance !== "system") void setWindowTheme(appearance);
  window.matchMedia(DARK_QUERY).addEventListener("change", () => {
    if (readAppearance(window.localStorage) === "system") render("system");
  });
}
