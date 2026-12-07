import { useCallback, useEffect, useMemo, useState } from "react";
import { HarnessRail } from "./components/HarnessRail";
import { SkillRow } from "./components/SkillRow";
import { StatStrip } from "./components/StatStrip";
import { duplicateGroupFor, filterSkills, libraryStats } from "./lib/library";
import { scanHarnesses } from "./lib/scan";
import type { ScanResult } from "./lib/types";

type Load = { state: "loading" } | { state: "error"; message: string } | { state: "ready"; scan: ScanResult };

export default function App() {
  const [load, setLoad] = useState<Load>({ state: "loading" });
  const [query, setQuery] = useState("");
  const [harnessId, setHarnessId] = useState<string | undefined>();
  const [onlyDuplicates, setOnlyDuplicates] = useState(false);

  const rescan = useCallback(async () => {
    setLoad({ state: "loading" });
    try {
      setLoad({ state: "ready", scan: await scanHarnesses() });
    } catch (e) {
      setLoad({ state: "error", message: e instanceof Error ? e.message : String(e) });
    }
  }, []);

  useEffect(() => {
    void rescan();
  }, [rescan]);

  const scan = load.state === "ready" ? load.scan : undefined;
  const duplicateIds = useMemo(() => new Set(scan?.duplicates.flatMap((g) => g.skillIds) ?? []), [scan]);
  const visible = useMemo(
    () => (scan ? filterSkills(scan.skills, { query, harnessId, onlyDuplicates, duplicateIds }) : []),
    [scan, query, harnessId, onlyDuplicates, duplicateIds],
  );

  return (
    <div className="mx-auto flex h-full max-w-6xl flex-col gap-4 p-5">
      <header className="flex items-baseline justify-between">
        <h1 className="font-mono text-sm uppercase tracking-[0.2em]">Ferrule</h1>
        <div className="flex items-center gap-3 font-mono text-[11px] uppercase tracking-[0.1em] text-dim">
          {scan && <span>Scanned in {scan.scanMs} ms</span>}
          <button
            type="button"
            onClick={() => void rescan()}
            disabled={load.state === "loading"}
            className="border border-line px-3 py-1 text-text hover:bg-panel-2 focus-visible:outline-1 focus-visible:outline-text disabled:opacity-40"
          >
            {load.state === "loading" ? "Scanning" : "Rescan"}
          </button>
        </div>
      </header>

      {load.state === "error" && (
        <div role="alert" className="border border-signal bg-panel p-4">
          <p className="font-mono text-[11px] uppercase tracking-[0.1em] text-signal">Scan failed</p>
          <p className="mt-1 text-dim">{load.message}</p>
        </div>
      )}

      {scan && (
        <>
          <StatStrip {...libraryStats(scan)} />
          {scan.problems.length > 0 && (
            <details className="border border-line bg-panel px-4 py-2 text-dim">
              <summary className="cursor-pointer font-mono text-[11px] uppercase tracking-[0.1em]">
                {scan.problems.length} entr{scan.problems.length === 1 ? "y" : "ies"} skipped
              </summary>
              <ul className="mt-2 space-y-1 font-mono text-[11px]">
                {scan.problems.map((p) => (
                  <li key={p}>{p}</li>
                ))}
              </ul>
            </details>
          )}

          <div className="grid min-h-0 flex-1 grid-cols-[220px_minmax(0,1fr)] gap-4">
            <HarnessRail harnesses={scan.harnesses} selected={harnessId} onSelect={setHarnessId} />
            <section className="flex min-h-0 flex-col gap-3">
              <div className="flex gap-3">
                <input
                  type="search"
                  value={query}
                  onChange={(e) => setQuery(e.target.value)}
                  placeholder="Search name or description"
                  aria-label="Search skills"
                  className="min-w-0 flex-1 border border-line bg-panel px-3 py-2 placeholder:text-dim focus-visible:outline-1 focus-visible:outline-text"
                />
                <label className="flex items-center gap-2 border border-line bg-panel px-3 font-mono text-[11px] uppercase tracking-[0.1em]">
                  <input type="checkbox" checked={onlyDuplicates} onChange={(e) => setOnlyDuplicates(e.target.checked)} />
                  Duplicates only
                </label>
              </div>
              {scan.harnesses.every((h) => !h.detected) ? (
                <p className="border border-line bg-panel p-6 text-dim">
                  No harness skills folders found on this PC. Install a harness or add a custom folder in a later version.
                </p>
              ) : visible.length === 0 ? (
                <p className="border border-line bg-panel p-6 text-dim">No skills match.</p>
              ) : (
                <ul className="min-h-0 flex-1 overflow-y-auto border border-line bg-panel">
                  {visible.map((s) => (
                    <SkillRow key={s.id} skill={s} harnesses={scan.harnesses} duplicate={duplicateGroupFor(s.id, scan.duplicates)} />
                  ))}
                </ul>
              )}
            </section>
          </div>
        </>
      )}

      {load.state === "loading" && !scan && <p className="font-mono text-[11px] uppercase tracking-[0.1em] text-dim">Scanning harness folders…</p>}
    </div>
  );
}