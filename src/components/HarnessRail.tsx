import type { HarnessInfo } from "../lib/types";

interface Props {
  harnesses: HarnessInfo[];
  selected: string | undefined;
  onSelect: (id: string | undefined) => void;
}

export function HarnessRail({ harnesses, selected, onSelect }: Props) {
  return (
    <nav aria-label="Harnesses" className="flex flex-col gap-px border border-line bg-line">
      <button
        type="button"
        onClick={() => onSelect(undefined)}
        aria-pressed={selected === undefined}
        className={`flex items-center justify-between bg-panel px-3 py-2 text-left font-mono text-[11px] uppercase tracking-[0.1em] hover:bg-panel-2 focus-visible:outline-1 focus-visible:outline-text ${selected === undefined ? "text-text" : "text-dim"}`}
      >
        <span>All harnesses</span>
      </button>
      {harnesses.map((h) => (
        <button
          key={h.id}
          type="button"
          onClick={() => onSelect(h.id)}
          aria-pressed={selected === h.id}
          title={h.error ?? h.note ?? h.skillsDir ?? "No global skills folder"}
          className={`flex items-center justify-between gap-2 bg-panel px-3 py-2 text-left hover:bg-panel-2 focus-visible:outline-1 focus-visible:outline-text ${selected === h.id ? "text-text" : "text-dim"}`}
        >
          <span className="flex min-w-0 items-center gap-2">
            <span
              aria-hidden
              className={`size-1.5 shrink-0 rounded-full ${h.error ? "bg-signal" : h.detected ? "bg-ok" : "bg-line"}`}
            />
            <span className="truncate font-mono text-[11px] uppercase tracking-[0.1em]">{h.displayName}</span>
          </span>
          <span className="font-mono text-[11px] tabular-nums">
            {h.error ? "ERR" : h.detected ? h.skillCount : "—"}
          </span>
        </button>
      ))}
    </nav>
  );
}