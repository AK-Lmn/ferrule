import type { HarnessSetting, LinkMode, Settings, SettingsView } from "./types";

/** What the settings form edits: effective values, with the built-in defaults filled in. */
export interface Draft {
  sharedDir: string;
  harnesses: Record<string, { dir: string; mode: LinkMode }>;
}

const norm = (p: string) => p.trim().replace(/\\/g, "/").replace(/\/+$/, "").toLowerCase();

export function isAbsolutePath(p: string): boolean {
  return /^[A-Za-z]:[\\/]/.test(p) || /^\\\\[^\\/]+[\\/]/.test(p);
}

export function toDraft(view: SettingsView): Draft {
  const harnesses: Draft["harnesses"] = {};
  for (const h of view.harnesses) {
    harnesses[h.id] = {
      dir: view.settings.harnessOverrides[h.id] ?? h.defaultSkillsDir ?? "",
      mode: view.settings.linkModeOverrides[h.id] ?? h.defaultLinkMode,
    };
  }
  return { sharedDir: view.settings.sharedDir, harnesses };
}

/** The settings to save: only what differs from the built-in defaults. A blank folder means the default. */
export function buildSettings(draft: Draft, view: SettingsView): Settings {
  const out: Settings = { sharedDir: draft.sharedDir.trim(), harnessOverrides: {}, linkModeOverrides: {} };
  for (const h of view.harnesses) {
    const d = draft.harnesses[h.id];
    if (!d) continue;
    const dir = d.dir.trim();
    if (dir !== "" && (h.defaultSkillsDir === null || norm(dir) !== norm(h.defaultSkillsDir))) {
      out.harnessOverrides[h.id] = dir;
    }
    if (d.mode !== h.defaultLinkMode) out.linkModeOverrides[h.id] = d.mode;
  }
  return out;
}

const sameMap = <T>(a: Record<string, T>, b: Record<string, T>, eq: (x: T, y: T) => boolean) => {
  const keys = Object.keys(a);
  return keys.length === Object.keys(b).length && keys.every((k) => k in b && eq(a[k], b[k]));
};

/** True when saving would change something. Paths that differ only by case or slashes count as equal. */
export function isDirty(draft: Draft, view: SettingsView): boolean {
  const next = buildSettings(draft, view);
  const saved = buildSettings(toDraft(view), view);
  return !(
    norm(next.sharedDir) === norm(saved.sharedDir) &&
    sameMap(next.harnessOverrides, saved.harnessOverrides, (x, y) => norm(x) === norm(y)) &&
    sameMap(next.linkModeOverrides, saved.linkModeOverrides, (x, y) => x === y)
  );
}

/** `shared` and the harness ids whose saved value would change, using the same rules as isDirty. */
export function changedKeys(draft: Draft, view: SettingsView): Set<string> {
  const next = buildSettings(draft, view);
  const saved = buildSettings(toDraft(view), view);
  const out = new Set<string>();
  if (norm(next.sharedDir) !== norm(saved.sharedDir)) out.add("shared");
  for (const h of view.harnesses) {
    const a = next.harnessOverrides[h.id];
    const b = saved.harnessOverrides[h.id];
    const dirChanged = a === undefined || b === undefined ? a !== b : norm(a) !== norm(b);
    if (dirChanged || next.linkModeOverrides[h.id] !== saved.linkModeOverrides[h.id]) out.add(h.id);
  }
  return out;
}

/** Problems keyed by `shared` or a harness id. An empty object means the draft can be saved. */
export function validateDraft(draft: Draft, view: SettingsView): Record<string, string> {
  const errors: Record<string, string> = {};
  if (!isAbsolutePath(draft.sharedDir.trim())) {
    errors.shared = "The shared folder must be a full path, like C:\\Users\\you\\.skills.";
  }

  const effective: Array<{ h: HarnessSetting; dir: string }> = [];
  for (const h of view.harnesses) {
    const typed = draft.harnesses[h.id]?.dir.trim() ?? "";
    const dir = typed === "" ? (h.defaultSkillsDir ?? "") : typed;
    if (dir === "") continue;
    if (!isAbsolutePath(dir)) {
      errors[h.id] = "Use a full path, like C:\\Users\\you\\.tool\\skills, or leave it blank for the default.";
      continue;
    }
    effective.push({ h, dir });
  }
  for (const a of effective) {
    const clash = effective.find((b) => b.h.id !== a.h.id && norm(b.dir) === norm(a.dir));
    if (clash && !errors[a.h.id]) errors[a.h.id] = `Same folder as ${clash.h.displayName}. Each harness needs its own.`;
  }
  return errors;
}

/** Shown beside a mode that the harness's own default advises against. */
export function modeWarning(harness: HarnessSetting, mode: LinkMode): string | undefined {
  if (harness.defaultLinkMode === "copy" && mode !== "copy") {
    return `${harness.displayName} needs real copies. It may ignore a link, so the skill would look missing there.`;
  }
  return undefined;
}

const inTauri = () => typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

async function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  if (!inTauri()) throw new Error("Settings only work in the Ferrule desktop app.");
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<T>(command, args);
}

export const getSettingsView = () => call<SettingsView>("get_settings_view");
export const saveSettings = (settings: Settings) => call<void>("save_settings", { settings });
