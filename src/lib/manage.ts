import type { LinkMode } from "./types";

const inTauri = () => typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

async function call<T>(command: string, args: Record<string, unknown>): Promise<T> {
  if (!inTauri()) throw new Error("Turning skills on or off only works in the Ferrule desktop app.");
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<T>(command, args);
}

/** Turn a skill on in one harness. Resolves with the link mode that was used. */
export function enableSkill(skillId: string, harnessId: string): Promise<LinkMode> {
  return call<LinkMode>("enable_skill", { skillId, harnessId });
}

/** Turn a skill off in one harness. Resolves with how many deployments were removed. */
export function disableSkill(skillId: string, harnessId: string): Promise<number> {
  return call<number>("disable_skill", { skillId, harnessId });
}

/** Switch a skill's deployment in one harness between a link and a real copy. Resolves with the mode now in use. */
export function convertSkill(skillId: string, harnessId: string, to: LinkMode): Promise<LinkMode> {
  return call<LinkMode>("convert_skill", { skillId, harnessId, to });
}

/** Tauri rejects with a plain string; browsers reject with Error. */
export function errorText(e: unknown): string {
  return e instanceof Error ? e.message : String(e);
}
