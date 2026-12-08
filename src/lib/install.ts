import type { HarnessInfo, InstallRequest, InstallResult, Preview, PreviewSkill, SharedStatus } from "./types";

/** A quick check so the Look up button only wakes up for something that could be a GitHub link or a full path
 *  on this PC. The backend checks for real. */
export function looksLikeLink(text: string): boolean {
  const t = text.trim().replace(/^(["'])(.*)\1$/, "$2").trim();
  if (t === "") return false;
  if (/^[A-Za-z]:[\\/]./.test(t) || /^\\\\[^\\]+\\./.test(t)) return true;
  if (/github\.com\//i.test(t)) return true;
  return /^[A-Za-z0-9-]+\/[A-Za-z0-9._-]+(@[A-Za-z0-9._ -]+)?$/.test(t);
}

/** Harnesses that are installed and have a global skills folder start ticked. The shared .agents folder does not,
 *  because Codex and Paseo already read it and the skill is in the shared folder either way. */
export function defaultTargets(harnesses: readonly HarnessInfo[]): string[] {
  return harnesses.filter((h) => h.detected && h.skillsDir !== null && h.id !== "agents").map((h) => h.id);
}

/** A free name to offer when the shared folder already has a different skill under this one. */
export function suggestFolder(folder: string, status: SharedStatus): string {
  return status === "conflict" ? `${folder}-2` : folder;
}

/** The skills of a preview whose name, description or folder contains the query, each with its place in the
 *  full list so the pick still points at the right one. A blank query keeps them all. */
export function filterPreview(skills: readonly PreviewSkill[], query: string): Array<{ skill: PreviewSkill; index: number }> {
  const q = query.trim().toLowerCase();
  return skills
    .map((skill, index) => ({ skill, index }))
    .filter(({ skill }) => q === "" || [skill.name, skill.description, skill.subpath].some((t) => t.toLowerCase().includes(q)));
}

const RESERVED = /^(con|prn|aux|nul|com[1-9]|lpt[1-9])(\..*)?$/i;

/** Why a folder name cannot be used, or undefined when it is fine. The backend checks again. */
export function folderNameProblem(name: string): string | undefined {
  if (name.trim() === "") return "Enter a folder name.";
  if (name !== name.trim()) return "Remove the spaces around the name.";
  if (name.length > 64) return "Use 64 characters or fewer.";
  if (RESERVED.test(name)) return "Windows reserves that name.";
  if (!/^[\p{L}\p{N}_][\p{L}\p{N}._-]*$/u.test(name) || name.endsWith(".")) {
    return "Use letters, numbers, dots, dashes and underscores, and start with a letter or number.";
  }
  return undefined;
}

const list = (items: string[]) =>
  items.length <= 1 ? (items[0] ?? "") : `${items.slice(0, -1).join(", ")} and ${items[items.length - 1]}`;

export interface InstallSummary {
  /** True when the skill is on in every harness that was asked for. */
  ok: boolean;
  text: string;
  /** One line per harness that could not take it. */
  problems: string[];
}

export function installSummary(result: InstallResult, harnesses: readonly HarnessInfo[]): InstallSummary {
  const label = (id: string) => harnesses.find((h) => h.id === id)?.displayName ?? id;
  const worked = result.harnesses.filter((h) => h.ok).map((h) => label(h.harnessId));
  const problems = result.harnesses.filter((h) => !h.ok).map((h) => `${label(h.harnessId)}: ${h.error ?? "failed"}`);

  const lead = result.alreadyInstalled ? `${result.name} is already in the shared folder` : `Installed ${result.name}`;
  const text =
    worked.length > 0
      ? result.alreadyInstalled
        ? `${lead}. Turned it on in ${list(worked)}.`
        : `${lead} and turned it on in ${list(worked)}.`
      : `${lead}, but it is not turned on in any harness yet.`;
  return { ok: problems.length === 0, text, problems };
}

const inTauri = () => typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

async function call<T>(command: string, args: Record<string, unknown>): Promise<T> {
  if (!inTauri()) throw new Error("Installing only works in the Ferrule desktop app.");
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<T>(command, args);
}

/** Ask Windows for a skill folder. Resolves to undefined when the person cancels. */
export async function browseFolder(title = "Choose a skill folder, or a folder of skills"): Promise<string | undefined> {
  if (!inTauri()) throw new Error("Browsing only works in the Ferrule desktop app.");
  const { open } = await import("@tauri-apps/plugin-dialog");
  const picked = await open({ directory: true, multiple: false, title });
  return typeof picked === "string" ? picked : undefined;
}

/** Ask Windows for a .zip or .skill file. Resolves to undefined when the person cancels. */
export async function browseArchive(): Promise<string | undefined> {
  if (!inTauri()) throw new Error("Browsing only works in the Ferrule desktop app.");
  const { open } = await import("@tauri-apps/plugin-dialog");
  const picked = await open({
    multiple: false,
    title: "Choose a skill archive",
    filters: [{ name: "Skill archive", extensions: ["zip", "skill"] }],
  });
  return typeof picked === "string" ? picked : undefined;
}

/** Download the repo behind a link and list the skills in it. Installs nothing. */
export const previewInstall = (input: string) => call<Preview>("preview_install", { input });

export const installSkill = (request: InstallRequest) => call<InstallResult>("install_skill", { request });
