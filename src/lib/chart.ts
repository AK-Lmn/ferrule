import { toggleState } from "./toggle";
import type { HarnessInfo, LinkMode, Skill } from "./types";

/** Colour family of a harness column. `other` is for a harness Ferrule has no colour for. */
export type MarkTone = "cc" | "cx" | "oc" | "ag" | "pa" | "sh" | "other";

export interface HarnessMark {
  symbol: string;
  tone: MarkTone;
}

const KNOWN: Record<string, HarnessMark> = {
  "claude-code": { symbol: "Cc", tone: "cc" },
  codex: { symbol: "Cx", tone: "cx" },
  opencode: { symbol: "Oc", tone: "oc" },
  antigravity: { symbol: "Ag", tone: "ag" },
  paseo: { symbol: "Pa", tone: "pa" },
  agents: { symbol: "Sh", tone: "sh" },
};

const twoLetters = (text: string): string | undefined => {
  const letters = text.replace(/[^a-z]/gi, "");
  if (!letters) return undefined;
  return letters[0].toUpperCase() + (letters[1] ?? "").toLowerCase();
};

/** The chart symbol and colour family for a harness column. */
export function harnessMark(id: string, displayName: string): HarnessMark {
  return KNOWN[id] ?? { symbol: twoLetters(displayName) ?? twoLetters(id) ?? "?", tone: "other" };
}

/**
 * The harness columns the chart shows: every harness on this PC, plus any harness that is not
 * installed but still holds a skill. A harness Ferrule knows about but the user never installed
 * would only be a greyed-out column.
 */
export function chartColumns(harnesses: readonly HarnessInfo[], skills: readonly Skill[]): HarnessInfo[] {
  return harnesses.filter((h) => h.detected || skills.some((s) => s.deployments.some((d) => d.harnessId === h.id)));
}

/** What one cell of the chart shows. */
export type CellKind = "link" | "copy" | "home" | "off" | "legacy" | "unavailable";

export function cellKind(skill: Skill, harness: HarnessInfo, all: readonly Skill[]): CellKind {
  const state = toggleState(skill, harness, all);
  if (state === "unavailable" || state === "home") return state;
  if (state === "on") {
    const linked = skill.deployments.some((d) => d.harnessId === harness.id && !d.legacy && d.kind !== "folder");
    return linked ? "link" : "copy";
  }
  return skill.deployments.some((d) => d.harnessId === harness.id && d.legacy) ? "legacy" : "off";
}

export interface Placement {
  harnessId: string;
  harnessName: string;
  how: string;
  path: string;
}

const norm = (p: string) => p.replace(/\\/g, "/").replace(/\/+$/, "").toLowerCase();

/** Every place a skill sits, in harness order: its own deployments plus identical copies that scan separately. */
export function placements(skill: Skill, harnesses: readonly HarnessInfo[], all: readonly Skill[]): Placement[] {
  return harnesses.flatMap((h) => {
    const own = skill.deployments
      .filter((d) => d.harnessId === h.id)
      .map((d) => ({
        harnessId: h.id,
        harnessName: h.displayName,
        how: d.legacy
          ? "Old folder, not read"
          : d.kind === "junction"
            ? "Junction"
            : d.kind === "symlink"
              ? "Symlink"
              : norm(d.path) === norm(skill.id)
                ? "Own folder"
                : "Real copy",
        path: d.path,
      }));
    const copies = all
      .filter((o) => o.id !== skill.id && o.contentHash === skill.contentHash)
      .flatMap((o) => o.deployments.filter((d) => d.harnessId === h.id && !d.legacy && d.kind === "folder"))
      .map((d) => ({ harnessId: h.id, harnessName: h.displayName, how: "Real copy", path: d.path }));
    return [...own, ...copies];
  });
}

export interface GridPos {
  r: number;
  c: number;
}

/** Where a key moves focus in the chart grid, or undefined when it does not move. */
export function gridStep(pos: GridPos, key: string, size: { rows: number; cols: number }, ctrl = false): GridPos | undefined {
  const last = { r: size.rows - 1, c: size.cols - 1 };
  const next = (() => {
    switch (key) {
      case "ArrowRight":
        return { r: pos.r, c: pos.c + 1 };
      case "ArrowLeft":
        return { r: pos.r, c: pos.c - 1 };
      case "ArrowDown":
        return { r: pos.r + 1, c: pos.c };
      case "ArrowUp":
        return { r: pos.r - 1, c: pos.c };
      case "Home":
        return ctrl ? { r: 0, c: 0 } : { r: pos.r, c: 0 };
      case "End":
        return ctrl ? last : { r: pos.r, c: last.c };
      default:
        return undefined;
    }
  })();
  if (!next || next.r < 0 || next.c < 0 || next.r > last.r || next.c > last.c) return undefined;
  return next;
}

const modeWords: Record<LinkMode, string> = { junction: "a junction", symlink: "a symlink", copy: "a real copy" };

/** Tooltip and accessible name for a cell. */
export function cellLabel(kind: CellKind, harnessName: string, mode: LinkMode = "junction"): string {
  switch (kind) {
    case "link":
      return `Linked in ${harnessName}. Click to turn off.`;
    case "copy":
      return `Copied into ${harnessName}. Click to turn off.`;
    case "off":
      return `Off in ${harnessName}. Click to turn on as ${modeWords[mode]}.`;
    case "legacy":
      return `Only in an old ${harnessName} folder it no longer reads. Click to turn on as ${modeWords[mode]}.`;
    case "home":
      return `This skill's own folder is in ${harnessName}, so it cannot be turned off here.`;
    case "unavailable":
      return `${harnessName} has no global skills folder.`;
  }
}
