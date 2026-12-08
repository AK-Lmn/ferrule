import { useCallback, useEffect, useMemo, useState } from "react";
import { AutoPanel } from "./components/AutoPanel";
import { DriftPanel } from "./components/DriftPanel";
import { InstallPanel } from "./components/InstallPanel";
import { Problem } from "./components/Notice";
import { SettingsPanel } from "./components/SettingsPanel";
import { ChartKey, SkillChart } from "./components/SkillChart";
import { UpdateNotice } from "./components/Update";
import { activeFilters, filterSkills, libraryStats, type FilterKey } from "./lib/library";
import { checkDrift, forgetDeployment, repairDrift } from "./lib/drift";
import { convertSkill, disableSkill, enableSkill, errorText } from "./lib/manage";
import { scanHarnesses } from "./lib/scan";
import type { DriftItem, HarnessInfo, LinkMode, ScanResult, Skill } from "./lib/types";
import { btn, btnPrimary, page } from "./ui";

type Screen = "library" | "settings" | "install" | "auto";
const screenTitle: Record<Screen, string> = { library: "", settings: "Settings", install: "Install a skill", auto: "Auto-trigger" };

const bigNumber = "mr-1.5 font-display text-[30px] font-semibold leading-none tabular-nums";
const filterToggle =
  "underline decoration-1 decoration-rule-strong underline-offset-[7px] hover:decoration-current aria-pressed:decoration-2 aria-pressed:decoration-current disabled:no-underline";

export default function App() {
  // The last good scan stays on screen while a rescan or a toggle runs, so the list never blanks.
  const [scan, setScan] = useState<ScanResult | undefined>();
  const [scanning, setScanning] = useState(true);
  const [scanError, setScanError] = useState<string | undefined>();
  const [actionError, setActionError] = useState<string | undefined>();
  const [busyKey, setBusyKey] = useState<string | undefined>();
  const [drift, setDrift] = useState<DriftItem[]>([]);
  const [driftBusy, setDriftBusy] = useState<string | undefined>();
  const [screen, setScreen] = useState<Screen>("library");
  const [query, setQuery] = useState("");
  const [harnessId, setHarnessId] = useState<string | undefined>();
  const [onlyDuplicates, setOnlyDuplicates] = useState(false);
  const [onlyInvisible, setOnlyInvisible] = useState(false);
  // Rows changed in this session keep a marker until the user rescans.
  const [changed, setChanged] = useState<ReadonlySet<string>>(new Set());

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

  const change = useCallback(
    async (skill: Skill, harness: HarnessInfo, work: () => Promise<unknown>) => {
      setBusyKey(`${skill.id}|${harness.id}`);
      setActionError(undefined);
      try {
        await work();
        setChanged((cur) => new Set(cur).add(skill.id));
      } catch (e) {
        setActionError(`${skill.name} in ${harness.displayName}: ${errorText(e)}`);
      } finally {
        setBusyKey(undefined);
        await rescan();
      }
    },
    [rescan],
  );

  const toggle = useCallback(
    (skill: Skill, harness: HarnessInfo, turnOn: boolean) =>
      change(skill, harness, () => (turnOn ? enableSkill(skill.id, harness.id) : disableSkill(skill.id, harness.id))),
    [change],
  );

  const convert = useCallback(
    (skill: Skill, harness: HarnessInfo, to: LinkMode) => change(skill, harness, () => convertSkill(skill.id, harness.id, to)),
    [change],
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
    () => (scan ? filterSkills(scan.skills, { query, harnessId, onlyDuplicates, onlyInvisible, duplicateIds }) : []),
    [scan, query, harnessId, onlyDuplicates, onlyInvisible, duplicateIds],
  );
  const stats = scan ? libraryStats(scan) : undefined;
  const filtered = query.trim() !== "" || harnessId !== undefined || onlyDuplicates || onlyInvisible;
  const working = busyKey !== undefined || driftBusy !== undefined;
  const library = screen === "library";
  const clearFilters = () => {
    setQuery("");
    setHarnessId(undefined);
    setOnlyDuplicates(false);
    setOnlyInvisible(false);
  };
  const dropFilter = (key: FilterKey) =>
    ({ duplicates: () => setOnlyDuplicates(false), invisible: () => setOnlyInvisible(false), harness: () => setHarnessId(undefined), query: () => setQuery("") })[key]();
  const onFilters = scan ? activeFilters({ query, harnessId, onlyDuplicates, onlyInvisible }, scan.harnesses) : [];

  return (
    <div className="flex h-full flex-col">
      <header className="flex h-14 shrink-0 items-center gap-6 border-b border-rule px-8">
        <h1 className="shrink-0 font-display text-[19px] font-semibold tracking-[-0.01em]">
          Ferrule
          {!library && <span className="font-normal text-dim"> / {screenTitle[screen]}</span>}
        </h1>
        {library && (
          <>
            <input
              type="search"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder={stats ? `Search ${stats.skills} skills by name or description` : "Search skills"}
              aria-label="Search skills"
              className="h-9 w-full max-w-[520px] min-w-0 border border-rule bg-raised px-3 placeholder:text-dim hover:border-rule-strong"
            />
            <nav aria-label="Actions" className="ml-auto flex shrink-0 gap-2">
              <button
                type="button"
                onClick={() => {
                  setChanged(new Set());
                  void rescan();
                }}
                disabled={scanning || working}
                className={btn}
              >
                {scanning ? "Scanning" : "Rescan"}
              </button>
              <button type="button" onClick={() => setScreen("auto")} disabled={!scan || working} className={btn}>
                Auto
              </button>
              <button type="button" onClick={() => setScreen("settings")} disabled={working} className={btn}>
                Settings
              </button>
              <button type="button" onClick={() => setScreen("install")} disabled={!scan || working} className={btnPrimary}>
                Install skill
              </button>
            </nav>
          </>
        )}
      </header>

      {!library && (
        <main className="min-h-0 flex-1 overflow-y-auto">
          <div className={page}>
            {screen === "settings" && <SettingsPanel onClose={() => setScreen("library")} onSaved={() => void rescan()} />}
            {screen === "auto" && scan && <AutoPanel skills={scan.skills} onClose={() => setScreen("library")} />}
            {screen === "install" && scan && (
              <InstallPanel harnesses={scan.harnesses} onClose={() => setScreen("library")} onInstalled={() => void rescan()} />
            )}
          </div>
        </main>
      )}

      {library && (
        <main className="min-h-0 flex-1 overflow-y-auto">
          <UpdateNotice />
          {scanError && (
            <Problem title="Scan failed" className="px-8">
              {scanError}
            </Problem>
          )}
          {actionError && (
            <Problem title="Could not change that" onDismiss={() => setActionError(undefined)} className="px-8">
              {actionError}
            </Problem>
          )}

          {scanning && !scan && <p className="px-8 py-6 text-dim">Reading harness folders…</p>}

          {scan && stats && (
            <>
              <section aria-label="Library summary" className="flex flex-wrap items-baseline gap-x-7 gap-y-2 px-8 pb-3 pt-5">
                <span className="text-dim">
                  <span className={`${bigNumber} text-ink`}>{stats.skills}</span>skills
                </span>
                <span className="text-dim">
                  <span className={`${bigNumber} text-ink`}>{stats.harnesses}</span>harnesses found
                </span>
                <button
                  type="button"
                  aria-pressed={onlyDuplicates}
                  disabled={stats.duplicateGroups === 0}
                  onClick={() => setOnlyDuplicates((v) => !v)}
                  title="Show only skills that have a duplicate"
                  className={`${filterToggle} text-problem`}
                >
                  <span className={bigNumber}>{stats.duplicateGroups}</span>duplicate groups
                </button>
                <button
                  type="button"
                  aria-pressed={onlyInvisible}
                  disabled={stats.invisible === 0}
                  onClick={() => setOnlyInvisible((v) => !v)}
                  title="Show only skills no harness can see"
                  className={`${filterToggle} text-dim`}
                >
                  <span className={`${bigNumber} text-ink`}>{stats.invisible}</span>invisible
                </button>
                <span className="ml-auto text-dim">Scanned in {scan.scanMs} ms</span>
              </section>

              <div className="flex flex-wrap items-center justify-between gap-x-6 gap-y-2 px-8 pb-4">
                <ChartKey />
                {filtered && (
                  <p className="text-dim">
                    Showing {visible.length} of {stats.skills}:{" "}
                    {onFilters.map((f, i) => (
                      <span key={f.key}>
                        {i > 0 && ", "}
                        <button
                          type="button"
                          onClick={() => dropFilter(f.key)}
                          title="Remove this filter"
                          aria-label={`Remove filter: ${f.label}`}
                          className="text-ink underline decoration-rule-strong underline-offset-2 hover:decoration-current"
                        >
                          {f.label}
                        </button>
                      </span>
                    ))}
                    <button type="button" onClick={clearFilters} className="ml-4 text-ink underline underline-offset-2">
                      Clear filters
                    </button>
                  </p>
                )}
              </div>

              <DriftPanel
                items={drift}
                busyDest={driftBusy}
                onRepair={(item) => void fixDrift(item, "repair")}
                onForget={(item) => void fixDrift(item, "forget")}
              />

              {scan.problems.length > 0 && (
                <details className="px-8 pb-4 text-dim">
                  <summary className="cursor-pointer hover:text-ink">
                    {scan.problems.length} entr{scan.problems.length === 1 ? "y" : "ies"} skipped because they could not be read
                  </summary>
                  <ul className="mt-2 space-y-1 font-mono text-[12px]">
                    {scan.problems.map((p) => (
                      <li key={p}>{p}</li>
                    ))}
                  </ul>
                </details>
              )}

              {scan.harnesses.every((h) => !h.detected) ? (
                <p className="border-t border-rule px-8 py-8 text-dim">
                  No harness skills folders found on this PC. Install a harness, or point Ferrule at a custom folder in Settings.
                </p>
              ) : (
                <>
                  <SkillChart
                    harnesses={scan.harnesses}
                    skills={visible}
                    allSkills={scan.skills}
                    duplicates={scan.duplicates}
                    changed={changed}
                    busyKey={busyKey}
                    harnessFilter={harnessId}
                    onHarnessFilter={setHarnessId}
                    onToggle={(skill, harness, on) => void toggle(skill, harness, on)}
                    onConvert={(skill, harness, to) => void convert(skill, harness, to)}
                  />
                  {visible.length === 0 && (
                    <p className="px-8 py-8 text-dim">
                      No skills match.
                      <button type="button" onClick={clearFilters} className="ml-3 text-ink underline underline-offset-2">
                        Clear filters
                      </button>
                    </p>
                  )}
                </>
              )}
            </>
          )}
        </main>
      )}
    </div>
  );
}
