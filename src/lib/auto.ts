import type { AutoView, HarnessAutoView, Skill, TestMatch, TriggerFile, Triggers } from "./types";

/** One rule per line, blanks dropped. Used for patterns, which may contain commas. */
export function parseLines(text: string): string[] {
  return text
    .split(/\r?\n/)
    .map((l) => l.trim())
    .filter((l) => l !== "");
}

/** Keywords can be split by commas or new lines. */
export function parseKeywords(text: string): string[] {
  return text
    .split(/[\r\n,]+/)
    .map((l) => l.trim())
    .filter((l) => l !== "");
}

export const joinLines = (list: readonly string[]): string => list.join("\n");

const count = (n: number, one: string, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;

/** A short summary of a skill's rules for the list. */
export function rulesSummary(t: Triggers | undefined): string {
  const parts: string[] = [];
  if (t?.keywords.length) parts.push(count(t.keywords.length, "keyword"));
  if (t?.regex.length) parts.push(count(t.regex.length, "pattern"));
  if (t?.globs.length) parts.push(count(t.globs.length, "file pattern"));
  if (t?.muted) return parts.length ? `Muted (${parts.join(", ")} saved)` : "Muted";
  return parts.length ? parts.join(", ") : "Uses its description";
}

/** True when a skill has any saved rule, so it no longer relies on its description alone. */
export function hasRules(t: Triggers | undefined): boolean {
  return !!t && (t.muted || t.keywords.length > 0 || t.regex.length > 0 || t.globs.length > 0);
}

/** Names containing the query, case-insensitively. A blank query keeps them all. */
export function filterNames(names: readonly string[], query: string): string[] {
  const q = query.trim().toLowerCase();
  return q === "" ? [...names] : names.filter((n) => n.toLowerCase().includes(q));
}

/** One line for a prompt test, such as "1 would load, 2 suggested". */
export function resultTally(results: readonly TestMatch[]): string {
  const loads = results.filter((r) => r.action === "load").length;
  const parts: string[] = [];
  if (loads) parts.push(`${loads} would load`);
  if (results.length - loads) parts.push(`${results.length - loads} suggested`);
  return parts.join(", ");
}

export type Tone = "on" | "off" | "warn" | "blocked" | "native";

export function statusFor(h: HarnessAutoView): { label: string; tone: Tone } {
  if (!h.switchable) return { label: "Uses its own matching", tone: "native" };
  if (h.error) return { label: "Cannot read settings", tone: "blocked" };
  if (h.enabled && h.hooksDisabled) return { label: "On, but all hooks are switched off in settings", tone: "warn" };
  if (h.enabled && h.outOfDate) return { label: "On, but points at an old location of Ferrule", tone: "warn" };
  if (h.enabled) return { label: "On", tone: "on" };
  if (!h.canEnable) return { label: "Cannot switch on", tone: "blocked" };
  return { label: "Off", tone: "off" };
}

/** The one button a harness card shows, if any. */
export function actionFor(h: HarnessAutoView): { label: string; on: boolean } | undefined {
  if (!h.switchable) return undefined;
  if (h.enabled && h.outOfDate && h.canEnable) return { label: "Repair", on: true };
  if (h.enabled) return { label: "Turn off", on: false };
  if (h.canEnable) return { label: "Turn on", on: true };
  return undefined;
}

/** The harnesses Ferrule can switch auto-trigger on for, in the order the backend lists them. */
export function switchableHarnesses(view: AutoView | undefined): HarnessAutoView[] {
  return view?.harnesses.filter((h) => h.switchable) ?? [];
}

/** Each skill name once, case-insensitively, sorted. */
export function uniqueSkillNames(skills: readonly Skill[]): string[] {
  const seen = new Map<string, string>();
  for (const s of skills) if (!seen.has(s.name.toLowerCase())) seen.set(s.name.toLowerCase(), s.name);
  return [...seen.values()].sort((a, b) => a.toLowerCase().localeCompare(b.toLowerCase()));
}

const inTauri = () => typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

async function call<T>(command: string, args: Record<string, unknown> = {}): Promise<T> {
  if (!inTauri()) throw new Error("Auto-trigger only works in the Ferrule desktop app.");
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<T>(command, args);
}

export const getAutoView = () => call<AutoView>("get_auto_view");
export const setAuto = (harnessId: string, on: boolean) => call<AutoView>("set_auto", { harnessId, on });
export const testAutoPrompt = (harnessId: string, prompt: string) => call<TestMatch[]>("test_auto_prompt", { harnessId, prompt });
export const getTriggers = () => call<TriggerFile>("get_triggers");
export const saveTriggers = (name: string, triggers: Triggers) => call<TriggerFile>("save_triggers", { name, triggers });
