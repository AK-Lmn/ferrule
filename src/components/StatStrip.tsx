interface Props {
  skills: number;
  harnesses: number;
  duplicateGroups: number;
  invisible: number;
}

function Stat({ label, value, warn }: { label: string; value: number; warn?: boolean }) {
  return (
    <div className="flex-1 border-l border-line px-4 py-3 first:border-l-0">
      <div className="font-mono text-[10px] uppercase tracking-[0.14em] text-dim">{label}</div>
      <div className={`mt-1 font-mono text-2xl tabular-nums ${warn && value > 0 ? "text-signal" : ""}`}>{value}</div>
    </div>
  );
}

export function StatStrip({ skills, harnesses, duplicateGroups, invisible }: Props) {
  return (
    <div className="flex border border-line bg-panel">
      <Stat label="Skills" value={skills} />
      <Stat label="Harnesses" value={harnesses} />
      <Stat label="Duplicate groups" value={duplicateGroups} warn />
      <Stat label="Invisible" value={invisible} warn />
    </div>
  );
}