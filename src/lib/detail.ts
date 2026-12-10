import type { SkillDetail, SourceRecord } from "./types";

const inTauri = () => typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

export function formatSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
}

const day = (iso: string) => iso.slice(0, 10);

export function sourceLine(r: SourceRecord | null): string {
  if (!r) return "Not installed by Ferrule, so its source is unknown";
  let text = `Installed from ${r.source} on ${day(r.installedAt)}`;
  if (r.updatedAt) text += `, updated ${day(r.updatedAt)}`;
  return text;
}

/** The SKILL.md body without its frontmatter, so the instructions read first. */
export function stripFrontmatter(text: string): string {
  const m = /^---\r?\n[\s\S]*?\r?\n---\r?\n/.exec(text);
  return m ? text.slice(m[0].length).replace(/^\s*\n/, "") : text;
}

export async function getDetail(skillId: string): Promise<SkillDetail | undefined> {
  if (!inTauri()) return undefined;
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<SkillDetail>("skill_detail", { skillId });
}

export async function openFolder(skillId: string): Promise<void> {
  if (!inTauri()) throw new Error("Opening folders only works in the Ferrule desktop app.");
  const { invoke } = await import("@tauri-apps/api/core");
  await invoke("open_skill_folder", { skillId });
}
