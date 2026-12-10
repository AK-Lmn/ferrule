import type { Imported, PlanItem } from "./types";

const inTauri = () => typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

async function call<T>(command: string, args: Record<string, unknown>): Promise<T> {
  if (!inTauri()) throw new Error("Moving a library only works in the Ferrule desktop app.");
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<T>(command, args);
}

const plural = (n: number, one: string, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;

export function planSummary(plan: readonly PlanItem[]): string {
  if (plan.length === 0) return "The file lists no skills.";
  const n = (a: PlanItem["action"]) => plan.filter((p) => p.action === a).length;
  const parts = [
    [n("install"), "to install from GitHub"],
    [n("link"), "to link"],
    [n("present"), "already set up"],
    [n("missing"), "not available here"],
  ] as const;
  return parts
    .filter(([count]) => count > 0)
    .map(([count, what]) => `${count} ${what}`)
    .join(", ");
}

export function actionLabel(p: PlanItem, harnessName: (id: string) => string): string {
  const names = p.harnesses.map(harnessName).join(", ");
  switch (p.action) {
    case "present":
      return "Already set up";
    case "missing":
      return "Not available here";
    case "link":
      return `Link into ${names}`;
    case "install":
      return names ? `Install into ${names}` : "Install";
  }
}

export function importSummary(r: Imported): string {
  const ok = r.items.filter((i) => i.ok).length;
  let text = `Imported ${ok} of ${plural(r.items.length, "skill")}.`;
  if (r.rulesAdded > 0) text += ` Added auto-trigger rules for ${plural(r.rulesAdded, "skill")}.`;
  return text;
}

/** Asks where to save, then writes the file. Resolves to the skill count, or undefined if cancelled. */
export async function exportLibrary(): Promise<number | undefined> {
  if (!inTauri()) throw new Error("Moving a library only works in the Ferrule desktop app.");
  const { save } = await import("@tauri-apps/plugin-dialog");
  const path = await save({ title: "Save your Ferrule library", defaultPath: "ferrule-library.json", filters: [{ name: "Ferrule library", extensions: ["json"] }] });
  if (!path) return undefined;
  return call<number>("export_library", { path });
}

export async function pickLibraryFile(): Promise<string | undefined> {
  if (!inTauri()) throw new Error("Moving a library only works in the Ferrule desktop app.");
  const { open } = await import("@tauri-apps/plugin-dialog");
  const picked = await open({ multiple: false, title: "Choose a Ferrule library file", filters: [{ name: "Ferrule library", extensions: ["json"] }] });
  return typeof picked === "string" ? picked : undefined;
}

export const previewImport = (path: string) => call<PlanItem[]>("preview_import", { path });
export const applyImport = (path: string) => call<Imported>("apply_import", { path });
