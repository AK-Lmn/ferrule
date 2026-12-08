import { useState } from "react";
import { driftLabel, repairAction, summarizeDrift } from "../lib/drift";
import type { DriftItem } from "../lib/types";
import { btn, btnDanger } from "../ui";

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
    <section aria-labelledby="drift-heading" className="bg-problem-soft px-8 pb-2 pt-4">
      <h2 id="drift-heading" className="font-semibold text-problem">
        {summarizeDrift(items)}
      </h2>
      <ul className="mt-2">
        {items.map((item) => {
          const action = repairAction(item);
          const busy = busyDest !== undefined;
          const isArmed = armed === item.dest;
          return (
            <li key={item.dest} className="grid grid-cols-[minmax(0,1fr)_auto] items-center gap-x-6 border-t border-problem/20 py-3">
              <div className="min-w-0">
                <p className="flex flex-wrap items-baseline gap-x-3">
                  <span className="font-semibold">{item.skillName}</span>
                  <span className="text-dim">in {item.harnessName}</span>
                  <span className="text-[12px] font-semibold text-problem">{driftLabel(item.kind)}</span>
                </p>
                <p className="mt-0.5 text-dim">{item.detail}</p>
              </div>
              <div className="flex gap-2">
                {action.kind === "repair" && (
                  <button
                    type="button"
                    disabled={busy}
                    onClick={() => {
                      if (action.confirm && !isArmed) return setArmed(item.dest);
                      setArmed(undefined);
                      onRepair(item);
                    }}
                    className={`${isArmed ? btnDanger : btn} h-8`}
                  >
                    {isArmed ? "Confirm overwrite" : action.label}
                  </button>
                )}
                <button
                  type="button"
                  disabled={busy}
                  title="Stop tracking this deployment. No files are changed."
                  onClick={() => onForget(item)}
                  className={`${btn} h-8`}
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
