import type { Removed, RemovedSkill, Resolved, Restored } from "./types";

const inTauri = () => typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

async function call<T>(command: string, args: Record<string, unknown> = {}): Promise<T> {
  if (!inTauri()) throw new Error("Removing skills only works in the Ferrule desktop app.");
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<T>(command, args);
}

const plural = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`;

export function removedSummary(r: Removed): string {
  let text = r.removed.length > 0 ? `Removed ${r.name} and its ${plural(r.removed.length, "deployment", "deployments")}.` : `Removed ${r.name}.`;
  if (r.leftAlone.length > 0) {
    const n = r.leftAlone.length;
    text += ` ${plural(n, "copy", "copies")} with local edits ${n === 1 ? "was" : "were"} left alone.`;
  }
  return text;
}

export function restoredSummary(name: string, r: Restored): string {
  let text = r.restored.length > 0 ? `Put ${name} back with ${plural(r.restored.length, "deployment", "deployments")}.` : `Put ${name} back.`;
  if (r.skipped.length > 0) {
    text += ` ${plural(r.skipped.length, "deployment", "deployments")} could not be restored because something else is there now: ${r.skipped.join(", ")}`;
  }
  return text;
}

/** Removes the skill from every harness and deletes its folder, after a backup. */
export const removeSkill = (skillId: string) => call<Removed>("remove_skill", { skillId });
export const undoRemove = (backupId: string) => call<Restored>("undo_remove", { backupId });
export const listRemoved = () => (inTauri() ? call<RemovedSkill[]>("list_removed") : Promise.resolve([]));

/** `linkedNames` are the display names of `r.linked`, in the same order. */
export function resolvedSummary(name: string, r: Resolved, linkedNames: readonly string[]): string {
  let text = `Kept ${name} and removed ${plural(r.removed.length, "other copy", "other copies")}.`;
  if (linkedNames.length > 0) text += ` Linked it into ${linkedNames.join(", ")}.`;
  return text;
}

/** Keeps one skill of a duplicate group and removes the others, each with a backup. */
export const resolveDuplicates = (keepId: string, dropIds: string[]) => call<Resolved>("resolve_duplicates", { keepId, dropIds });
