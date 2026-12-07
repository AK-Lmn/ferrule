import type { HarnessInfo, LinkMode, Skill } from "./types";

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

export interface ConvertOption {
  /** Mode to switch the deployment to. */
  to: LinkMode;
  label: string;
}

/** The one-click mode switch for a deployed skill, or undefined when there is nothing safe to offer. */
export function convertOption(skill: Skill, harness: HarnessInfo, all: readonly Skill[]): ConvertOption | undefined {
  if (toggleState(skill, harness, all) !== "on") return undefined;

  const links = skill.deployments.filter((d) => d.harnessId === harness.id && !d.legacy && d.kind !== "folder");
  const copies = all.filter(
    (other) =>
      other.id !== skill.id &&
      other.contentHash === skill.contentHash &&
      other.deployments.some((d) => d.harnessId === harness.id && !d.legacy && d.kind === "folder"),
  );

  // Exactly one deployment, or Ferrule cannot tell which one to convert.
  if (links.length + copies.length !== 1) return undefined;
  if (links.length === 1) return { to: "copy", label: "To copy" };
  // A harness set to real copies refuses links; its mode has to change first.
  return harness.linkMode === "copy" ? undefined : { to: harness.linkMode, label: "To link" };
}
