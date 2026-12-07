import type { DriftItem, DriftKind } from "./types";

const LABELS: Record<DriftKind, string> = {
  missing: "Missing",
  broken: "Broken link",
  "wrong-target": "Wrong target",
  stale: "Out of date",
  moved: "Wrong folder",
  "source-missing": "Source gone",
  replaced: "Replaced",
};

export function driftLabel(kind: DriftKind): string {
  return LABELS[kind];
}

export type RepairAction = { kind: "none" } | { kind: "repair"; label: string; confirm: boolean };

/** What the Repair button should do. Overwriting a copy needs a second click. */
export function repairAction(item: DriftItem): RepairAction {
  if (!item.repairable) return { kind: "none" };
  return item.destructive
    ? { kind: "repair", label: "Overwrite copy", confirm: true }
    : { kind: "repair", label: "Repair", confirm: false };
}

export function summarizeDrift(items: readonly DriftItem[]): string {
  if (items.length === 0) return "";
  return items.length === 1 ? "1 deployment needs attention" : `${items.length} deployments need attention`;
}

const inTauri = () => typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

/** Ask the backend what drifted. Outside the desktop app there is nothing to check. */
export async function checkDrift(): Promise<DriftItem[]> {
  if (!inTauri()) return [];
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<DriftItem[]>("check_drift");
}

export async function repairDrift(dest: string): Promise<void> {
  const { invoke } = await import("@tauri-apps/api/core");
  await invoke("repair_drift", { dest });
}

export async function forgetDeployment(dest: string): Promise<void> {
  const { invoke } = await import("@tauri-apps/api/core");
  await invoke("forget_deployment", { dest });
}
