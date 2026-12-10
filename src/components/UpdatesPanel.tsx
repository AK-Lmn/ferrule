import { useState } from "react";
import { nameFor, summarizeUpdates, updatableTogether, updateRows } from "../lib/updates";
import type { Skill, UpdateStatus } from "../lib/types";
import { btn, btnDanger, btnPrimary } from "../ui";

interface Props {
  /** Results of the last check; undefined before any check. */
  statuses: UpdateStatus[] | undefined;
  skills: readonly Skill[];
  /** `skillId` of the skill being updated, if any. */
  busyId: string | undefined;
  onUpdate: (status: UpdateStatus, overwriteLocal: boolean) => void;
  /** Updates every skill in the list that has no edits made here. */
  onUpdateAll: (statuses: UpdateStatus[]) => void;
  onDismiss: () => void;
}

/** "acme/tools" plus the folder, from a recorded GitHub link. */
function sourceLabel(source: string): string {
  const m = /^https:\/\/github\.com\/([^/]+\/[^/]+)(?:\/tree\/[^/]+\/(.+))?$/.exec(source);
  if (!m) return source;
  return m[2] ? `${m[1]} / ${m[2]}` : m[1];
}

export function UpdatesPanel({ statuses, skills, busyId, onUpdate, onUpdateAll, onDismiss }: Props) {
  // Replacing edits made here needs a second click on the same skill.
  const [armed, setArmed] = useState<string | undefined>();
  if (statuses === undefined) return null;
  const rows = updateRows(statuses);
  const together = updatableTogether(statuses);
  const edited = rows.filter((s) => s.state === "available" && s.localChanges).length;

  return (
    <section aria-labelledby="updates-heading" className="border-y border-rule bg-raised px-8 pb-2 pt-4">
      <div className="flex items-baseline justify-between gap-6">
        <h2 id="updates-heading" className="font-medium">
          {summarizeUpdates(statuses)}
        </h2>
        <div className="flex shrink-0 items-center gap-4">
          {together.length > 1 && (
            <button type="button" disabled={busyId !== undefined} onClick={() => onUpdateAll(together)} className={`${btnPrimary} h-8`}>
              {busyId !== undefined ? "Updating" : `Update all ${together.length}`}
            </button>
          )}
          <button type="button" onClick={onDismiss} disabled={busyId !== undefined} className="text-dim underline underline-offset-2 hover:text-ink">
            Close
          </button>
        </div>
      </div>
      {together.length > 1 && edited > 0 && (
        <p className="mt-1 text-dim">
          {edited === 1 ? "The skill edited here is" : `The ${edited} skills edited here are`} left out, so your changes are not replaced without asking.
        </p>
      )}
      {rows.length === 0 ? (
        <div className="h-2" />
      ) : (
        <ul className="mt-2">
          {rows.map((s) => {
            const isArmed = armed === s.skillId;
            const available = s.state === "available";
            return (
              <li key={s.skillId} className="grid grid-cols-[minmax(0,1fr)_auto] items-center gap-x-6 border-t border-rule py-3">
                <div className="min-w-0">
                  <p className="flex flex-wrap items-baseline gap-x-3">
                    <span className="font-medium">{nameFor(s.skillId, skills)}</span>
                    <span className="truncate text-dim">from {sourceLabel(s.source)}</span>
                    {!available && <span className="text-[12px] font-medium text-problem">Not checked</span>}
                    {available && s.localChanges && <span className="text-[12px] font-medium text-problem">Edited here</span>}
                  </p>
                  {s.message && <p className="mt-0.5 text-dim">{s.message}</p>}
                  {available && s.localChanges && (
                    <p className="mt-0.5 text-dim">This copy was changed since it was installed. Updating replaces those changes.</p>
                  )}
                </div>
                {available && (
                  <button
                    type="button"
                    disabled={busyId !== undefined}
                    onClick={() => {
                      if (s.localChanges && !isArmed) return setArmed(s.skillId);
                      setArmed(undefined);
                      onUpdate(s, s.localChanges);
                    }}
                    className={`${isArmed ? btnDanger : s.localChanges ? btn : btnPrimary} h-8`}
                  >
                    {busyId === s.skillId ? "Updating" : isArmed ? "Replace my changes" : "Update"}
                  </button>
                )}
              </li>
            );
          })}
        </ul>
      )}
    </section>
  );
}
