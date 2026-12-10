import { useCallback, useEffect, useState } from "react";
import { openFolder } from "../lib/detail";
import { browseFolder } from "../lib/install";
import { errorText } from "../lib/manage";
import { addProject, listProjects, projectSummary, removeProject } from "../lib/projects";
import type { ProjectScan } from "../lib/types";
import { btn, link } from "../ui";
import { Problem } from "./Notice";

/** Skills that live inside project folders. Harnesses load these only in that project, so they sit apart from the chart. */
export function ProjectSkills({ refreshKey }: { refreshKey: unknown }) {
  const [projects, setProjects] = useState<ProjectScan[] | undefined>();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | undefined>();

  const run = useCallback(async (work: () => Promise<ProjectScan[]>) => {
    setBusy(true);
    setError(undefined);
    try {
      setProjects(await work());
    } catch (e) {
      setError(errorText(e));
    } finally {
      setBusy(false);
    }
  }, []);

  useEffect(() => void run(listProjects), [run, refreshKey]);

  const add = async () => {
    const dir = await browseFolder("Choose a project folder").catch((e) => setError(errorText(e)));
    if (dir) await run(() => addProject(dir));
  };

  if (!projects) return null;
  return (
    <section aria-labelledby="projects-heading" className="border-t border-rule px-8 py-6">
      <div className="flex flex-wrap items-baseline justify-between gap-4">
        <div>
          <h2 id="projects-heading" className="font-display text-[17px] font-medium">
            Project skills
          </h2>
          <p className="mt-1 text-dim">{projectSummary(projects)}</p>
        </div>
        <button type="button" disabled={busy} onClick={() => void add()} className={btn}>
          Add project folder
        </button>
      </div>
      {error && (
        <Problem title="That did not work" onDismiss={() => setError(undefined)} className="mt-3 px-4">
          {error}
        </Problem>
      )}
      {projects.map((p) => (
        <div key={p.dir} className="mt-5">
          <div className="flex items-baseline justify-between gap-4 border-b-2 border-ink pb-1.5">
            <p className="min-w-0">
              <span className="font-medium">{p.name}</span>
              <span className="ml-3 truncate font-mono text-[12px] text-dim" title={p.dir}>
                {p.dir}
              </span>
            </p>
            <button type="button" disabled={busy} onClick={() => void run(() => removeProject(p.dir))} className={link} title="Stop listing this project. Its files stay as they are.">
              Stop listing
            </button>
          </div>
          {p.error && <p className="py-2 text-problem">{p.error}</p>}
          {!p.error && p.skills.length === 0 && <p className="py-2 text-dim">No skills in .claude/skills, .agents/skills or .opencode/skills.</p>}
          <ul>
            {p.skills.map((s) => (
              <li key={s.path} className="grid grid-cols-[minmax(0,1fr)_minmax(0,200px)_auto] items-center gap-x-4 border-b border-rule py-2">
                <span className="min-w-0">
                  <span className="block truncate font-medium">{s.name}</span>
                  <span className="block truncate text-dim">{s.description || "No description"}</span>
                </span>
                <span className="text-dim" title={s.place}>
                  {s.harnesses.join(", ")}
                </span>
                <button type="button" onClick={() => void openFolder(s.path).catch((e) => setError(errorText(e)))} className={`${btn} h-8`}>
                  Open folder
                </button>
              </li>
            ))}
          </ul>
        </div>
      ))}
    </section>
  );
}
