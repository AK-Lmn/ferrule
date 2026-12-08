import { useCallback, useEffect, useMemo, useState } from "react";
import { AutoPanel } from "./components/AutoPanel";
import { DriftPanel } from "./components/DriftPanel";
import { HarnessRail } from "./components/HarnessRail";
import { InstallPanel } from "./components/InstallPanel";
import { SettingsPanel } from "./components/SettingsPanel";
import { SkillRow } from "./components/SkillRow";
import { StatStrip } from "./components/StatStrip";
import { UpdateNotice } from "./components/Update";
import { duplicateGroupFor, filterSkills, libraryStats } from "./lib/library";
import { checkDrift, forgetDeployment, repairDrift } from "./lib/drift";
import { convertSkill, disableSkill, enableSkill, errorText } from "./lib/manage";
import { scanHarnesses } from "./lib/scan";
import type { DriftItem, HarnessInfo, LinkMode, ScanResult, Skill } from "./lib/types";

export default function App() {
  // The last good scan stays on screen while a rescan or a toggle runs, so the list never blanks.
  const [scan, setScan] = useState<ScanResult | undefined>();
  const [scanning, setScanning] = useState(true);
  const [scanError, setScanError] = useState<string | undefined>();
  const [actionError, setActionError] = useState<string | undefined>();
  const [busyKey, setBusyKey] = useState<string | undefined>();
  const [drift, setDrift] = useState<DriftItem[]>([]);
  const [driftBusy, setDriftBusy] = useState<string | undefined>();
  const [showSettings, setShowSettings] = useState(false);
  const [showInstall, setShowInstall] = useState(false);
  const [showAuto, setShowAuto] = useState(false);
  const overlay = showSettings || showInstall || showAuto;
  const [query, setQuery] = useState("");
  const [harnessId, setHarnessId] = useState<string | undefined>();
  const [onlyDuplicates, setOnlyDuplicates] = useState(false);

  const rescan = useCallback(async () => {
    setScanning(true);
    try {
      setScan(await scanHarnesses());
      setScanError(undefined);
      // A failed drift check must not hide the library, so it reports through the action banner.
      try {
        setDrift(await checkDrift());
      } catch (e) {
        setDrift([]);
        setActionError(`Could not check deployments: ${errorText(e)}`);
      }
    } catch (e) {
      setScanError(errorText(e));
    } finally {
      setScanning(false);
    }
  }, []);

  useEffect(() => {
    void rescan();
  }, [rescan]);

  const toggle = useCallback(
    async (skill: Skill, harness: HarnessInfo, turnOn: boolean) => {
      setBusyKey(`${skill.id}|${harness.id}`);
      setActionError(undefined);
      try {
        if (turnOn) await enableSkill(skill.id, harness.id);
        else await disableSkill(skill.id, harness.id);
      } catch (e) {
        setActionError(`${skill.name} in ${harness.displayName}: ${errorText(e)}`);
      } finally {
        setBusyKey(undefined);
        await rescan();
      }
    },
    [rescan],
  );

  const convert = useCallback(
    async (skill: Skill, harness: HarnessInfo, to: LinkMode) => {
      setBusyKey(`${skill.id}|${harness.id}`);
      setActionError(undefined);
      try {
        await convertSkill(skill.id, harness.id, to);
      } catch (e) {
        setActionError(`${skill.name} in ${harness.displayName}: ${errorText(e)}`);
      } finally {
        setBusyKey(undefined);
        await rescan();
      }
    },
    [rescan],
  );

  const fixDrift = useCallback(
    async (item: DriftItem, what: "repair" | "forget") => {
      setDriftBusy(item.dest);
      setActionError(undefined);
      try {
        if (what === "repair") await repairDrift(item.dest);
        else await forgetDeployment(item.dest);
      } catch (e) {
        setActionError(`${item.skillName} in ${item.harnessName}: ${errorText(e)}`);
      } finally {
        setDriftBusy(undefined);
        await rescan();
      }
    },
    [rescan],
  );

  const duplicateIds = useMemo(() => new Set(scan?.duplicates.flatMap((g) => g.skillIds) ?? []), [scan]);
  const visible = useMemo(
    () => (scan ? filterSkills(scan.skills, { query, harnessId, onlyDuplicates, duplicateIds }) : []),
    [scan, query, harnessId, onlyDuplicates, duplicateIds],
  );

  return (
    <div className="mx-auto flex h-full max-w-6xl flex-col gap-4 p-5">
      <header className="flex items-baseline justify-between">
        <h1 className="font-mono text-sm uppercase tracking-[0.2em]">
          Ferrule
          {showSettings && <span className="text-dim"> / Settings</span>}
          {showInstall && <span className="text-dim"> / Install</span>}
          {showAuto && <span className="text-dim"> / Auto</span>}
        </h1>
        <div className="flex items-center gap-3 font-mono text-[11px] uppercase tracking-[0.1em] text-dim">
          {scan && !overlay && <span>Scanned in {scan.scanMs} ms</span>}
          {!overlay && (
            <>
              <button
                type="button"
                onClick={() => void rescan()}
                disabled={scanning || busyKey !== undefined}
                className="border border-line px-3 py-1 text-text hover:bg-panel-2 focus-visible:outline-1 focus-visible:outline-text disabled:opacity-40"
              >
                {scanning ? "Scanning" : "Rescan"}
              </button>
              <button
                type="button"
                onClick={() => setShowInstall(true)}
                disabled={!scan || busyKey !== undefined || driftBusy !== undefined}
                className="border border-line px-3 py-1 text-text hover:bg-panel-2 focus-visible:outline-1 focus-visible:outline-text disabled:opacity-40"
              >
                Install
              </button>
              <button
                type="button"
                onClick={() => setShowAuto(true)}
                disabled={!scan || busyKey !== undefined || driftBusy !== undefined}
                className="border border-line px-3 py-1 text-text hover:bg-panel-2 focus-visible:outline-1 focus-visible:outline-text disabled:opacity-40"
              >
                Auto
              </button>
              <button
                type="button"
                onClick={() => setShowSettings(true)}
                disabled={busyKey !== undefined || driftBusy !== undefined}
                className="border border-line px-3 py-1 text-text hover:bg-panel-2 focus-visible:outline-1 focus-visible:outline-text disabled:opacity-40"
              >
                Settings
              </button>
            </>
          )}
        </div>
      </header>

      {!overlay && <UpdateNotice />}

      {showSettings && <SettingsPanel onClose={() => setShowSettings(false)} onSaved={() => void rescan()} />}
      {showAuto && scan && <AutoPanel skills={scan.skills} onClose={() => setShowAuto(false)} />}
      {showInstall && scan && (
        <InstallPanel harnesses={scan.harnesses} onClose={() => setShowInstall(false)} onInstalled={() => void rescan()} />
      )}

      {!overlay && scanError && (
        <div role="alert" className="border border-signal bg-panel p-4">
          <p className="font-mono text-[11px] uppercase tracking-[0.1em] text-signal">Scan failed</p>
          <p className="mt-1 text-dim">{scanError}</p>
        </div>
      )}

      {!overlay && actionError && (
        <div role="alert" className="flex items-start justify-between gap-4 border border-signal bg-panel p-4">
          <div>
            <p className="font-mono text-[11px] uppercase tracking-[0.1em] text-signal">Could not change that</p>
            <p className="mt-1 text-dim">{actionError}</p>
          </div>
          <button
            type="button"
            onClick={() => setActionError(undefined)}
            className="border border-line px-2 py-0.5 font-mono text-[11px] uppercase tracking-[0.1em] hover:bg-panel-2"
          >
            Dismiss
          </button>
        </div>
      )}

      {scan && !overlay && (
        <>
          <StatStrip {...libraryStats(scan)} />
          <DriftPanel
            items={drift}
            busyDest={driftBusy}
            onRepair={(item) => void fixDrift(item, "repair")}
            onForget={(item) => void fixDrift(item, "forget")}
          />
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
                  No harness skills folders found on this PC. Install a harness, or point Ferrule at a custom folder in settings.
                </p>
              ) : visible.length === 0 ? (
                <p className="border border-line bg-panel p-6 text-dim">No skills match.</p>
              ) : (
                <ul className="min-h-0 flex-1 overflow-y-auto border border-line bg-panel">
                  {visible.map((s) => (
                    <SkillRow
                      key={s.id}
                      skill={s}
                      allSkills={scan.skills}
                      harnesses={scan.harnesses}
                      duplicate={duplicateGroupFor(s.id, scan.duplicates)}
                      busyKey={busyKey}
                      onToggle={(skill, harness, on) => void toggle(skill, harness, on)}
                      onConvert={(skill, harness, to) => void convert(skill, harness, to)}
                    />
                  ))}
                </ul>
              )}
            </section>
          </div>
        </>
      )}

      {scanning && !scan && !overlay && <p className="font-mono text-[11px] uppercase tracking-[0.1em] text-dim">Scanning harness folders…</p>}
    </div>
  );
}
