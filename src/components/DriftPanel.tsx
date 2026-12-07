import { useState } from "react";
import { driftLabel, repairAction, summarizeDrift } from "../lib/drift";
import type { DriftItem } from "../lib/types";

interface Props {
  items: DriftItem[];
  /** `dest` of the item being repaired or forgotten, if any. */
  busyDest: string | undefined;
  onRepair: (item: DriftItem) => void;
  onForget: (item: DriftItem) => void;
}

export function DriftPanel({ items, busyDest, onRepair, onForget }: Props) {
  // Destructive repairs need a second click on the same item.
  const [armed, setArmed] = useState<string | undefined>();
  if (items.length === 0) return null;

  return (
    <section aria-label="Deployments that need attention" className="border border-signal bg-panel">
      <h2 className="border-b border-line px-4 py-2 font-mono text-[11px] uppercase tracking-[0.1em] text-signal">
        {summarizeDrift(items)}
      </h2>
      <ul>
        {items.map((item) => {
          const action = repairAction(item);
          const busy = busyDest !== undefined;
          const isArmed = armed === item.dest;
          return (
            <li key={item.dest} className="grid grid-cols-[minmax(0,1fr)_auto] gap-x-4 border-b border-line px-4 py-3 last:border-b-0">
              <div className="min-w-0">
                <div className="flex items-center gap-2">
                  <span className="truncate font-medium">
                    {item.skillName} <span className="text-dim">in {item.harnessName}</span>
                  </span>
                  <span className="border border-line px-1.5 font-mono text-[10px] uppercase tracking-[0.1em] text-dim">
                    {driftLabel(item.kind)}
                  </span>
                </div>
                <p className="mt-0.5 text-dim">{item.detail}</p>
              </div>
              <div className="flex items-start gap-2">
                {action.kind === "repair" && (
                  <button
                    type="button"
                    disabled={busy}
                    onClick={() => {
                      if (action.confirm && !isArmed) return setArmed(item.dest);
                      setArmed(undefined);
                      onRepair(item);
                    }}
                    className={`border px-3 py-1 font-mono text-[11px] uppercase tracking-[0.1em] focus-visible:outline-1 focus-visible:outline-text disabled:opacity-40 ${
                      isArmed ? "border-signal bg-signal text-ink" : "border-line text-text hover:bg-panel-2"
                    }`}
                  >
                    {isArmed ? "Confirm overwrite" : action.label}
                  </button>
                )}
                <button
                  type="button"
                  disabled={busy}
                  title="Stop tracking this deployment. No files are changed."
                  onClick={() => onForget(item)}
                  className="border border-line px-3 py-1 font-mono text-[11px] uppercase tracking-[0.1em] text-dim hover:bg-panel-2 focus-visible:outline-1 focus-visible:outline-text disabled:opacity-40"
                >
                  Forget
                </button>
              </div>
            </li>
          );
        })}
      </ul>
    </section>
  );
}
