import type { Tone } from "./auto";
import type { SharpenApplied, SharpenItem, SharpenPreview } from "./types";

export function sharpenStatus(item: SharpenItem): { label: string; tone: Tone } {
  if (item.muted) return { label: "Muted", tone: "off" };
  if (item.state === "sharpened") return { label: "Sharpened", tone: "on" };
  if (item.state === "edited") return { label: "Edited since", tone: "warn" };
  if (item.keywords === 0) return { label: "No keywords yet", tone: "off" };
  return { label: "Ready", tone: "off" };
}

/** A muted skill is never triggered on purpose, so its description is left alone. */
export const canPreview = (item: SharpenItem): boolean => !item.muted;

/** Undo is only safe while the description is still the one Ferrule wrote. */
export const canUndo = (item: SharpenItem): boolean => item.state === "sharpened";

const list = (names: string[]): string => (names.length > 1 ? `${names.slice(0, -1).join(", ")} and ${names[names.length - 1]}` : (names[0] ?? ""));

/** A warning when other harnesses read the same file, since the edit reaches them too. */
export function sharedNote(item: SharpenItem): string | undefined {
  const others = item.usedBy.filter((h) => !item.matchedBy.includes(h));
  if (others.length === 0) return undefined;
  return `${list(others)} read the same file, so they will see the new description too.`;
}

const copies = (n: number): string => `${n} ${n === 1 ? "copy" : "copies"}`;

export function appliedSummary(done: SharpenApplied): string {
  const parts = [`Done. The file from before is saved at ${done.backup}.`];
  if (done.refreshed.length) parts.push(`${copies(done.refreshed.length)} brought up to date.`);
  if (done.skippedCopies.length) parts.push(`${copies(done.skippedCopies.length)} left as it was. It differs from the skill, so check the Drift screen.`);
  return parts.join(" ");
}

const inTauri = () => typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

async function call<T>(command: string, args: Record<string, unknown> = {}): Promise<T> {
  if (!inTauri()) throw new Error("Sharpening only works in the Ferrule desktop app.");
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<T>(command, args);
}

export const listSharpen = () => call<SharpenItem[]>("list_sharpen");
export const previewSharpen = (skillId: string) => call<SharpenPreview>("preview_sharpen", { skillId });
export const applySharpen = (skillId: string, baseHash: string) => call<SharpenApplied>("apply_sharpen", { skillId, baseHash });
export const revertSharpen = (skillId: string) => call<SharpenApplied>("revert_sharpen", { skillId });
