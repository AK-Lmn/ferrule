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

/** Text split around each case-insensitive match of the trimmed query, for highlighting search hits. */
export function matchParts(text: string, query: string): Array<{ text: string; hit: boolean }> {
  const q = query.trim();
  if (!q) return [{ text, hit: false }];
  const lower = text.toLowerCase();
  const needle = q.toLowerCase();
  const out: Array<{ text: string; hit: boolean }> = [];
  let at = 0;
  for (let i = lower.indexOf(needle); i !== -1; i = lower.indexOf(needle, at)) {
    if (i > at) out.push({ text: text.slice(at, i), hit: false });
    out.push({ text: text.slice(i, i + q.length), hit: true });
    at = i + q.length;
  }
  if (at < text.length) out.push({ text: text.slice(at), hit: false });
  return out.length ? out : [{ text, hit: false }];
}

export interface SpreadPart {
  id: string;
  name: string;
  count: number;
  /** Fraction of all placements, 0 to 1. */
  share: number;
}

/** How the placements split across harnesses that were read and hold at least one skill, in chart order. */
export function harnessSpread(harnesses: readonly HarnessInfo[]): { total: number; parts: SpreadPart[] } {
  const held = harnesses.filter((h) => h.detected && !h.error && h.skillCount > 0);
  const total = held.reduce((sum, h) => sum + h.skillCount, 0);
  return { total, parts: held.map((h) => ({ id: h.id, name: h.displayName, count: h.skillCount, share: h.skillCount / total })) };
}

export function duplicateGroupFor(skillId: string, groups: readonly DuplicateGroup[]): DuplicateGroup | undefined {
  return groups.find((g) => g.skillIds.includes(skillId));
}