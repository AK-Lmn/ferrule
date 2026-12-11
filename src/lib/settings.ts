import type { CustomHarness, HarnessSetting, LinkMode, Settings, SettingsView } from "./types";

/** What the settings form edits: effective values, with the built-in defaults filled in. */
export interface Draft {
  sharedDir: string;
  harnesses: Record<string, { dir: string; mode: LinkMode }>;
  /** Harnesses the user added. A new one has an empty id until it is saved. */
  custom: CustomHarness[];
}

/** An id for a harness the user adds: `custom-` plus a slug of its name, unique among `taken`. */
export function customId(name: string, taken: readonly string[]): string {
  const slug = name
    .normalize("NFKD")
    .replace(/[\u0300-\u036f]/g, "")
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "");
  const base = `custom-${slug || "harness"}`;
  let id = base;
  for (let n = 2; taken.includes(id); n++) id = `${base}-${n}`;
  return id;
}

/** The draft with one blank harness added at the end. */
export function addCustom(draft: Draft): Draft {
  return { ...draft, custom: [...draft.custom, { id: "", displayName: "", skillsDir: "", linkMode: "junction" }] };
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
  return { sharedDir: view.settings.sharedDir, harnesses, custom: (view.settings.customHarnesses ?? []).map((c) => ({ ...c })) };
}

/** The settings to save: only what differs from the built-in defaults. A blank folder means the default. */
export function buildSettings(draft: Draft, view: SettingsView): Settings {
  const out: Settings = { sharedDir: draft.sharedDir.trim(), harnessOverrides: {}, linkModeOverrides: {}, customHarnesses: [] };
  for (const h of view.harnesses) {
    const d = draft.harnesses[h.id];
    if (!d) continue;
    const dir = d.dir.trim();
    if (dir !== "" && (h.defaultSkillsDir === null || norm(dir) !== norm(h.defaultSkillsDir))) {
      out.harnessOverrides[h.id] = dir;
    }
    if (d.mode !== h.defaultLinkMode) out.linkModeOverrides[h.id] = d.mode;
  }
  const taken = draft.custom.map((c) => c.id).filter((id) => id !== "");
  for (const c of draft.custom) {
    const displayName = c.displayName.trim();
    const id = c.id || customId(displayName, taken);
    if (!c.id) taken.push(id);
    out.customHarnesses.push({ id, displayName, skillsDir: c.skillsDir.trim(), linkMode: c.linkMode });
  }
  return out;
}

const sameMap = <T>(a: Record<string, T>, b: Record<string, T>, eq: (x: T, y: T) => boolean) => {
  const keys = Object.keys(a);
  return keys.length === Object.keys(b).length && keys.every((k) => k in b && eq(a[k], b[k]));
};

const sameCustom = (a: readonly CustomHarness[], b: readonly CustomHarness[]) =>
  a.length === b.length &&
  a.every((x, i) => x.id === b[i].id && x.displayName === b[i].displayName && norm(x.skillsDir) === norm(b[i].skillsDir) && x.linkMode === b[i].linkMode);

/** True when saving would change something. Paths that differ only by case or slashes count as equal. */
export function isDirty(draft: Draft, view: SettingsView): boolean {
  const next = buildSettings(draft, view);
  const saved = buildSettings(toDraft(view), view);
  return !(
    norm(next.sharedDir) === norm(saved.sharedDir) &&
    sameMap(next.harnessOverrides, saved.harnessOverrides, (x, y) => norm(x) === norm(y)) &&
    sameMap(next.linkModeOverrides, saved.linkModeOverrides, (x, y) => x === y) &&
    sameCustom(next.customHarnesses, saved.customHarnesses)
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
  if (!sameCustom(next.customHarnesses, saved.customHarnesses)) out.add("custom");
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

  // Harnesses the user added: keyed `custom:<index>:name` and `custom:<index>:dir`.
  const taken: Array<{ name: string; dir: string }> = [
    { name: "the shared skills folder", dir: draft.sharedDir.trim() },
    ...effective.map((e) => ({ name: e.h.displayName, dir: e.dir })),
  ];
  draft.custom.forEach((c, i) => {
    const name = c.displayName.trim();
    const dir = c.skillsDir.trim();
    if (name === "") errors[`custom:${i}:name`] = "Needs a name.";
    if (!isAbsolutePath(dir)) {
      errors[`custom:${i}:dir`] = "Use a full path, like D:\\tools\\my-agent\\skills.";
      return;
    }
    const clash = taken.find((t) => norm(t.dir) === norm(dir));
    if (clash) errors[`custom:${i}:dir`] = `Same folder as ${clash.name}. Each harness needs its own.`;
    taken.push({ name: name || "another harness you added", dir });
  });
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
