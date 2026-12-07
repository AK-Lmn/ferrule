import { skillState } from "../lib/library";
import type { DuplicateGroup, HarnessInfo, Skill } from "../lib/types";

interface Props {
  skill: Skill;
  harnesses: HarnessInfo[];
  duplicate: DuplicateGroup | undefined;
}

export function SkillRow({ skill, harnesses, duplicate }: Props) {
  const name = (id: string) => harnesses.find((h) => h.id === id)?.displayName ?? id;
  const invisible = skillState(skill) === "invisible";
  return (
    <li className="grid grid-cols-[minmax(0,1fr)_auto] gap-x-4 border-b border-line px-4 py-3 last:border-b-0">
      <div className="min-w-0">
        <div className="flex items-center gap-2">
          <span className="truncate font-medium">{skill.name}</span>
          {duplicate && (
            <span
              title={`Matches ${duplicate.skillIds.length - 1} other copy by ${duplicate.matchedBy.join(" + ")}`}
              className="border border-signal px-1.5 font-mono text-[10px] uppercase tracking-[0.1em] text-signal"
            >
              Duplicate
            </span>
          )}
          {invisible && (
            <span
              title="Only found in a folder its harness no longer reads"
              className="border border-line px-1.5 font-mono text-[10px] uppercase tracking-[0.1em] text-dim"
            >
              Invisible
            </span>
          )}
        </div>
        <p className="mt-0.5 line-clamp-2 text-dim">{skill.description || "No description"}</p>
      </div>
      <ul className="flex flex-wrap content-start justify-end gap-1">
        {skill.deployments.map((d) => (
          <li
            key={`${d.harnessId}:${d.path}`}
            title={`${d.path}${d.kind !== "folder" ? ` (${d.kind})` : ""}${d.legacy ? " — legacy folder" : ""}`}
            className={`border px-1.5 py-0.5 font-mono text-[10px] uppercase tracking-[0.08em] ${d.legacy ? "border-line text-dim line-through" : "border-line text-text"}`}
          >
            {name(d.harnessId)}
            {d.kind !== "folder" && <span className="ml-1 text-dim">{d.kind === "junction" ? "J" : "S"}</span>}
          </li>
        ))}
      </ul>
    </li>
  );
}