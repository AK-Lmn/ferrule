import type { DuplicateGroup, ScanResult, Skill } from "./types";

export interface Filter {
  query?: string;
  harnessId?: string;
  onlyDuplicates?: boolean;
  duplicateIds?: ReadonlySet<string>;
}

/** Filter by text, harness and duplicate membership, sorted by name. */
export function filterSkills(skills: readonly Skill[], filter: Filter): Skill[] {
  const q = (filter.query ?? "").trim().toLowerCase();
  return skills
    .filter((s) => {
      if (q && !s.name.toLowerCase().includes(q) && !s.description.toLowerCase().includes(q)) return false;
      if (filter.harnessId && !s.deployments.some((d) => d.harnessId === filter.harnessId)) return false;
      if (filter.onlyDuplicates && !filter.duplicateIds?.has(s.id)) return false;
      return true;
    })
    .sort((a, b) => a.name.toLowerCase().localeCompare(b.name.toLowerCase()));
}

/** A skill is invisible when every copy sits in a folder its harness no longer reads. */
export function skillState(skill: Skill): "visible" | "invisible" {
  return skill.deployments.every((d) => d.legacy) ? "invisible" : "visible";
}

export function libraryStats(scan: ScanResult) {
  return {
    skills: scan.skills.length,
    harnesses: scan.harnesses.filter((h) => h.detected).length,
    duplicateGroups: scan.duplicates.length,
    invisible: scan.skills.filter((s) => skillState(s) === "invisible").length,
  };
}

export function duplicateGroupFor(skillId: string, groups: readonly DuplicateGroup[]): DuplicateGroup | undefined {
  return groups.find((g) => g.skillIds.includes(skillId));
}