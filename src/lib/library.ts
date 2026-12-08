import type { DuplicateGroup, HarnessInfo, ScanResult, Skill } from "./types";

export interface Filter {
  query?: string;
  harnessId?: string;
  onlyDuplicates?: boolean;
  duplicateIds?: ReadonlySet<string>;
  onlyInvisible?: boolean;
}

/** Filter by text, harness, duplicate membership and visibility, sorted by name. */
export function filterSkills(skills: readonly Skill[], filter: Filter): Skill[] {
  const q = (filter.query ?? "").trim().toLowerCase();
  return skills
    .filter((s) => {
      if (q && !s.name.toLowerCase().includes(q) && !s.description.toLowerCase().includes(q)) return false;
      if (filter.harnessId && !s.deployments.some((d) => d.harnessId === filter.harnessId)) return false;
      if (filter.onlyDuplicates && !filter.duplicateIds?.has(s.id)) return false;
      if (filter.onlyInvisible && skillState(s) !== "invisible") return false;
      return true;
    })
    .sort((a, b) => a.name.toLowerCase().localeCompare(b.name.toLowerCase()));
}

export type FilterKey = "duplicates" | "invisible" | "harness" | "query";

/** The filters that are on, worded for "Showing 12 of 251: …". */
export function activeFilters(filter: Filter, harnesses: readonly HarnessInfo[]): Array<{ key: FilterKey; label: string }> {
  const out: Array<{ key: FilterKey; label: string }> = [];
  if (filter.onlyDuplicates) out.push({ key: "duplicates", label: "duplicates" });
  if (filter.onlyInvisible) out.push({ key: "invisible", label: "invisible" });
  if (filter.harnessId) {
    const name = harnesses.find((h) => h.id === filter.harnessId)?.displayName ?? filter.harnessId;
    out.push({ key: "harness", label: `in ${name}` });
  }
  const q = (filter.query ?? "").trim();
  if (q) out.push({ key: "query", label: `matching “${q}”` });
  return out;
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