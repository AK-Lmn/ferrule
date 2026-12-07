import type { HarnessInfo, Skill } from "./types";

/** on: deployed there. off: not deployed. home: its own folder lives there, so it cannot be turned off.
 *  unavailable: the harness has no global skills folder. */
export type ToggleState = "on" | "off" | "home" | "unavailable";

const norm = (p: string) => p.replace(/\\/g, "/").replace(/\/+$/, "").toLowerCase();

export function toggleState(skill: Skill, harness: HarnessInfo, all: readonly Skill[]): ToggleState {
  if (!harness.skillsDir) return "unavailable";

  const live = skill.deployments.filter((d) => d.harnessId === harness.id && !d.legacy);
  if (live.some((d) => d.kind !== "folder")) return "on";
  if (live.some((d) => norm(d.path) === norm(skill.id))) return "home";
  if (live.length > 0) return "on";

  // Copy-mode harnesses hold a separate copy that scans as its own skill. Same content means same skill.
  const hasIdenticalCopy = all.some(
    (other) =>
      other.id !== skill.id &&
      other.contentHash === skill.contentHash &&
      other.deployments.some((d) => d.harnessId === harness.id && !d.legacy && d.kind === "folder"),
  );
  return hasIdenticalCopy ? "on" : "off";
}
