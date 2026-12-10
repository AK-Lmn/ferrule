import type { ProjectScan } from "./types";

const inTauri = () => typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

async function call<T>(command: string, args: Record<string, unknown> = {}): Promise<T> {
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<T>(command, args);
}

const plural = (n: number, one: string) => `${n} ${one}${n === 1 ? "" : "s"}`;

export function projectSummary(scans: readonly ProjectScan[]): string {
  if (scans.length === 0) return "Add a project folder to see the skills that live inside it.";
  const skills = scans.reduce((n, p) => n + p.skills.length, 0);
  return `${plural(skills, "skill")} in ${plural(scans.length, "project")}`;
}

export const listProjects = () => (inTauri() ? call<ProjectScan[]>("list_projects") : Promise.resolve([]));
export const addProject = (dir: string) => call<ProjectScan[]>("add_project", { dir });
export const removeProject = (dir: string) => call<ProjectScan[]>("remove_project", { dir });
