import type { Skill, UpdateApplied, UpdateStatus } from "./types";

const norm = (p: string) => p.replace(/\\/g, "/").replace(/\/+$/, "").toLowerCase();

/** The skill's name from the library, or its folder name when the scan does not have it. */
export function nameFor(skillId: string, skills: readonly Skill[]): string {
  const key = norm(skillId);
  return skills.find((s) => norm(s.id) === key)?.name ?? skillId.split(/[\\/]/).filter(Boolean).pop() ?? skillId;
}

/** Statuses that need a look: updates first, then ones that could not be checked. */
export function updateRows(statuses: readonly UpdateStatus[]): UpdateStatus[] {
  return [...statuses.filter((s) => s.state === "available"), ...statuses.filter((s) => s.state === "unavailable")];
}

/** Updates that need no extra confirmation: available, with no edits made here. */
export function updatableTogether(statuses: readonly UpdateStatus[] | undefined): UpdateStatus[] {
  return (statuses ?? []).filter((s) => s.state === "available" && !s.localChanges);
}

const plural = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`;

export function summarizeUpdates(statuses: readonly UpdateStatus[] | undefined): string {
  if (statuses === undefined) return "";
  if (statuses.length === 0) return "No skills were installed from GitHub, so there is nothing to check.";
  const available = statuses.filter((s) => s.state === "available").length;
  const failed = statuses.filter((s) => s.state === "unavailable").length;
  if (available === 0 && failed === 0) {
    return statuses.length === 1 ? "The 1 skill from GitHub is up to date." : `All ${statuses.length} skills from GitHub are up to date.`;
  }
  if (available === 0) return `${plural(failed, "skill", "skills")} could not be checked`;
  const head = plural(available, "update available", "updates available");
  return failed === 0 ? head : `${head}, ${failed} could not be checked`;
}

const inTauri = () => typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

/** Downloads each source repo and compares it with the installed copies. Installs nothing. */
export async function checkUpdates(): Promise<UpdateStatus[]> {
  if (!inTauri()) return [];
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<UpdateStatus[]>("check_skill_updates");
}

export async function updateSkill(skillId: string, overwriteLocal: boolean): Promise<UpdateApplied> {
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<UpdateApplied>("update_skill", { skillId, overwriteLocal });
}
