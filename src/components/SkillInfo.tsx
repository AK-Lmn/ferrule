import { useEffect, useState } from "react";
import { getTriggers, rulesSummary } from "../lib/auto";
import { formatSize, getDetail, openFolder, sourceLine, stripFrontmatter } from "../lib/detail";
import { errorText } from "../lib/manage";
import type { Skill, SkillDetail, Triggers } from "../lib/types";
import { btn } from "../ui";

const fact = "grid grid-cols-[140px_minmax(0,1fr)] items-baseline gap-x-4 border-b border-rule py-2";

/** The parts of a skill's detail that need a read from disk: source, rules, SKILL.md and files. */
export function SkillInfo({ skill }: { skill: Skill }) {
  const [detail, setDetail] = useState<SkillDetail | undefined>();
  const [triggers, setTriggers] = useState<Triggers | undefined>();
  const [error, setError] = useState<string | undefined>();

  useEffect(() => {
    let live = true;
    setDetail(undefined);
    setError(undefined);
    getDetail(skill.id)
      .then((d) => live && setDetail(d))
      .catch((e) => live && setError(errorText(e)));
    getTriggers()
      .then((t) => live && setTriggers(t.skills[skill.name]))
      .catch(() => live && setTriggers(undefined));
    return () => {
      live = false;
    };
  }, [skill.id, skill.name]);

  const open = () => openFolder(skill.id).catch((e) => setError(errorText(e)));

  return (
    <div>
      <ul className="border-t border-rule">
        <li className={fact}>
          <span className="font-medium">Folder</span>
          <span className="flex min-w-0 items-center gap-4">
            <span className="min-w-0 flex-1 truncate font-mono text-[12px]" title={skill.id}>
              {skill.id}
            </span>
            <button type="button" onClick={() => void open()} className={`${btn} h-8`}>
              Open folder
            </button>
          </span>
        </li>
        <li className={fact}>
          <span className="font-medium">Source</span>
          <span className="break-all text-dim">{detail ? sourceLine(detail.source) : error ? "Could not read" : "Reading…"}</span>
        </li>
        <li className={fact}>
          <span className="font-medium">Auto-trigger</span>
          <span className="text-dim">{rulesSummary(triggers)}. Change it on the Auto screen.</span>
        </li>
      </ul>
      {error && <p className="mt-2 text-problem">{error}</p>}
      {detail && (
        <div className="mt-4 space-y-3">
          <details>
            <summary className="cursor-pointer font-medium hover:text-ink">SKILL.md</summary>
            <pre className="mt-2 max-h-[360px] overflow-auto border border-rule bg-ground p-4 font-mono text-[12px] leading-5 whitespace-pre-wrap">
              {stripFrontmatter(detail.skillMd)}
              {detail.truncated && "\n\n[Cut short. Open the folder to read the rest.]"}
            </pre>
          </details>
          <details>
            <summary className="cursor-pointer font-medium hover:text-ink">
              {detail.fileCount} file{detail.fileCount === 1 ? "" : "s"}
            </summary>
            <ul className="mt-2 border-t border-rule">
              {detail.files.map((f) => (
                <li key={f.path} className="flex justify-between gap-4 border-b border-rule py-1.5">
                  <span className="truncate font-mono text-[12px]">{f.path}</span>
                  <span className="shrink-0 tabular-nums text-dim">{formatSize(f.size)}</span>
                </li>
              ))}
            </ul>
            {detail.fileCount > detail.files.length && (
              <p className="mt-2 text-dim">{detail.fileCount - detail.files.length} more not listed. Open the folder to see them all.</p>
            )}
          </details>
        </div>
      )}
    </div>
  );
}
