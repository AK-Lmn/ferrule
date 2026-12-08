import { harnessMark } from "../lib/chart";
import { harnessSpread } from "../lib/library";
import type { HarnessInfo } from "../lib/types";
import { toneFill } from "./Tile";

/**
 * One stacked bar of where the skill folders sit, a segment per harness in its family colour.
 * A segment filters the chart like its column head does. The segments grow in from the left on load.
 */
export function Spread({
  harnesses,
  picked,
  scanMs,
  onPick,
}: {
  harnesses: readonly HarnessInfo[];
  picked: string | undefined;
  scanMs: number;
  onPick: (id: string | undefined) => void;
}) {
  const { total, parts } = harnessSpread(harnesses);
  return (
    <div className="mt-3">
      {total > 0 && (
        <div role="group" aria-label="Where your skill folders are. Pick a harness to show only its skills." className="flex gap-0.5">
          {parts.map((p, i) => {
            const on = picked === p.id;
            return (
              <button
                key={p.id}
                type="button"
                aria-pressed={on}
                onClick={() => onPick(on ? undefined : p.id)}
                title={`${p.name}: ${p.count} (${Math.round(p.share * 100)}%)`}
                aria-label={`${p.name}: ${p.count} skill folders. ${on ? "Show every harness" : "Show only its skills"}`}
                style={{ flexGrow: p.count, animationDelay: `${i * 70}ms` }}
                className={`group flex h-5 min-w-2 basis-0 origin-left items-center motion-safe:animate-grow ${
                  picked && !on ? "opacity-30" : ""
                } transition-opacity duration-200 hover:opacity-100`}
              >
                <span
                  className={`block h-2 w-full transition-[height] duration-150 group-hover:h-3 group-aria-pressed:h-3 ${toneFill[harnessMark(p.id, p.name).tone]}`}
                />
              </button>
            );
          })}
        </div>
      )}
      <p className="mt-1 flex flex-wrap justify-between gap-x-6 text-[12px] text-dim tabular-nums">
        <span>{total > 0 ? `${total} skill folders across ${parts.length} harness${parts.length === 1 ? "" : "es"}` : "No skill folders found"}</span>
        <span>Scanned in {scanMs} ms</span>
      </p>
    </div>
  );
}
