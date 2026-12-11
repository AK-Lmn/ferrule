import { useCallback, useEffect, useMemo, useState } from "react";
import { AutoPanel } from "./components/AutoPanel";
import { DriftPanel } from "./components/DriftPanel";
import { InstallPanel } from "./components/InstallPanel";
import { Done, Problem } from "./components/Notice";
import { SettingsPanel } from "./components/SettingsPanel";
import { CountUp } from "./components/CountUp";
import { ProjectSkills } from "./components/ProjectSkills";
import { SkillChart } from "./components/SkillChart";
import { Spread } from "./components/Spread";
import { UpdateNotice } from "./components/Update";
import { UpdatesPanel } from "./components/UpdatesPanel";
import { chartColumns } from "./lib/chart";
import { activeFilters, filterSkills, libraryStats, type FilterKey } from "./lib/library";
import { checkDrift, forgetDeployment, repairDrift } from "./lib/drift";
import { convertSkill, disableSkill, enableSkill, errorText } from "./lib/manage";
import { removedSummary, removeSkill, resolvedSummary, resolveDuplicates, restoredSummary, undoRemove } from "./lib/remove";
import { scanHarnesses } from "./lib/scan";
import { checkUpdates, nameFor, updateRows, updateSkill } from "./lib/updates";
import { readSkillCheck } from "./lib/updatePrefs";
import type { DriftItem, HarnessInfo, LinkMode, ScanResult, Skill, UpdateStatus } from "./lib/types";
import { btn, btnDanger, btnPrimary, page } from "./ui";

type Screen = "library" | "settings" | "install" | "auto";
const screenTitle: Record<Screen, string> = { library: "", settings: "Settings", install: "Install a skill", auto: "Auto-trigger" };

// A summary figure: the number over its label. The figures sit in one strip split by hairlines.
const stat = "flex flex-col items-start gap-1.5 px-5 py-2 text-left first:pl-0";
const statNumber = "font-display text-[30px] font-semibold leading-none tabular-nums";
// Figures that filter the chart behave like the column heads: a raised box on hover, an ink outline when on.
const statToggle = `${stat} transition-colors duration-150 hover:bg-raised aria-pressed:bg-raised aria-pressed:outline aria-pressed:outline-1 aria-pressed:-outline-offset-1 aria-pressed:outline-ink disabled:pointer-events-none`;
const statHint = "underline decoration-dotted decoration-rule-strong underline-offset-4";

function BackArrow() {
  return (
    <svg aria-hidden viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.5" className="size-4">
      <path d="M13 8H3m4-4L3 8l4 4" />
    </svg>
  );
}

export default function App() {
  // The last good scan stays on screen while a rescan or a toggle runs, so the list never blanks.
  const [scan, setScan] = useState<ScanResult | undefined>();
  const [scanning, setScanning] = useState(true);
  const [scanError, setScanError] = useState<string | undefined>();
  const [actionError, setActionError] = useState<string | undefined>();
  // The last finished change, with an undo when it can be taken back.
  const [done, setDone] = useState<{ text: string; undo?: { backupId: string; name: string } } | undefined>();
  const [busyKey, setBusyKey] = useState<string | undefined>();
  const [drift, setDrift] = useState<DriftItem[]>([]);
  const [driftBusy, setDriftBusy] = useState<string | undefined>();
  // Update checks download every source repo, so they run only when asked.
  const [updates, setUpdates] = useState<UpdateStatus[] | undefined>();
  const [checkingUpdates, setCheckingUpdates] = useState(false);
  const [updateBusy, setUpdateBusy] = useState<string | undefined>();
  const [screen, setScreen] = useState<Screen>("library");
  const [query, setQuery] = useState("");
  const [harnessId, setHarnessId] = useState<string | undefined>();
  const [onlyDuplicates, setOnlyDuplicates] = useState(false);
  const [onlyInvisible, setOnlyInvisible] = useState(false);
  // Rows changed in this session keep a marker until the user rescans.
  const [changed, setChanged] = useState<ReadonlySet<string>>(new Set());
  // What stops the header's Back: unsaved settings need a second click, a running install blocks it.
  const [leaveBlock, setLeaveBlock] = useState<"dirty" | "busy" | undefined>();
  const [leaveArmed, setLeaveArmed] = useState(false);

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

  const remove = useCallback(
    async (skill: Skill) => {
      setBusyKey(`${skill.id}|remove`);
      setActionError(undefined);
      setDone(undefined);
      try {
        const r = await removeSkill(skill.id);
        setDone({ text: removedSummary(r), undo: { backupId: r.backupId, name: r.name } });
      } catch (e) {
        setActionError(`${skill.name}: ${errorText(e)}`);
      } finally {
        setBusyKey(undefined);
        await rescan();
      }
    },
    [rescan],
  );

  const resolve = useCallback(
    async (keep: Skill, drop: Skill[]) => {
      setBusyKey(`${keep.id}|resolve`);
      setActionError(undefined);
      setDone(undefined);
      try {
        const r = await resolveDuplicates(keep.id, drop.map((d) => d.id));
        const names = r.linked.map((id) => scan?.harnesses.find((h) => h.id === id)?.displayName ?? id);
        setDone({ text: `${resolvedSummary(keep.name, r, names)} Removed copies can be restored from Settings.` });
        setChanged((cur) => new Set(cur).add(r.kept));
      } catch (e) {
        setActionError(`${keep.name}: ${errorText(e)}`);
      } finally {
        setBusyKey(undefined);
        await rescan();
      }
    },
    [rescan, scan],
  );

  const undo = useCallback(
    async (backupId: string, name: string) => {
      setBusyKey(`undo|${backupId}`);
      setActionError(undefined);
      try {
        const r = await undoRemove(backupId);
        setDone({ text: restoredSummary(name, r) });
        setChanged((cur) => new Set(cur).add(r.skillId));
      } catch (e) {
        setActionError(`Could not put ${name} back: ${errorText(e)}`);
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

  // `quiet` is the startup check: it shows the panel only when there is something to act on.
  const runUpdateCheck = useCallback(async (quiet = false) => {
    setCheckingUpdates(true);
    if (!quiet) setActionError(undefined);
    try {
      const found = await checkUpdates();
      setUpdates(quiet && updateRows(found).length === 0 ? undefined : found);
    } catch (e) {
      if (!quiet) setActionError(`Could not check for updates: ${errorText(e)}`);
    } finally {
      setCheckingUpdates(false);
    }
  }, []);

  useEffect(() => {
    if (readSkillCheck(localStorage)) void runUpdateCheck(true);
  }, [runUpdateCheck]);

  /** Updates one skill. Returns a problem to report, if any. Does not rescan. */
  const updateOne = useCallback(
    async (status: UpdateStatus, overwriteLocal: boolean): Promise<string | undefined> => {
      const name = nameFor(status.skillId, scan?.skills ?? []);
      setUpdateBusy(status.skillId);
      try {
        const done = await updateSkill(status.skillId, overwriteLocal);
        setChanged((cur) => new Set(cur).add(status.skillId));
        setUpdates((cur) => cur?.map((s) => (s.skillId === status.skillId ? { ...s, state: "up-to-date", localChanges: false } : s)));
        if (done.failed.length > 0) {
          const list = done.failed.map((f) => `${f.dest} (${f.error})`).join("; ");
          return `${name} was updated, but some copies could not be refreshed: ${list}`;
        }
      } catch (e) {
        return `${name}: ${errorText(e)}`;
      }
      return undefined;
    },
    [scan],
  );

  const applyUpdate = useCallback(
    async (status: UpdateStatus, overwriteLocal: boolean) => {
      setActionError(undefined);
      const problem = await updateOne(status, overwriteLocal);
      if (problem) setActionError(problem);
      setUpdateBusy(undefined);
      await rescan();
    },
    [rescan, updateOne],
  );

  const applyAll = useCallback(
    async (statuses: UpdateStatus[]) => {
      setActionError(undefined);
      const problems: string[] = [];
      for (const s of statuses) {
        const problem = await updateOne(s, false);
        if (problem) problems.push(problem);
      }
      if (problems.length > 0) setActionError(problems.join(" "));
      setUpdateBusy(undefined);
      await rescan();
    },
    [rescan, updateOne],
  );

  const open = useCallback((next: Screen) => {
    setScreen(next);
    setLeaveBlock(undefined);
    setLeaveArmed(false);
  }, []);

  const leave = useCallback(() => {
    if (leaveBlock === "busy") return;
    if (leaveBlock === "dirty" && !leaveArmed) return setLeaveArmed(true);
    open("library");
  }, [leaveBlock, leaveArmed, open]);

  const onDirtyChange = useCallback((dirty: boolean) => {
    setLeaveBlock(dirty ? "dirty" : undefined);
    setLeaveArmed(false);
  }, []);
  const onBusyChange = useCallback((busy: boolean) => setLeaveBlock(busy ? "busy" : undefined), []);

  // Esc goes back from a sub-screen, unless the user is typing in a field.
  useEffect(() => {
    if (screen === "library") return;
    const onKey = (e: globalThis.KeyboardEvent) => {
      const t = e.target as HTMLElement | null;
      if (e.key !== "Escape" || e.defaultPrevented || t?.closest("input, textarea, select")) return;
      leave();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [screen, leave]);

  const duplicateIds = useMemo(() => new Set(scan?.duplicates.flatMap((g) => g.skillIds) ?? []), [scan]);
  const visible = useMemo(
    () => (scan ? filterSkills(scan.skills, { query, harnessId, onlyDuplicates, onlyInvisible, duplicateIds }) : []),
    [scan, query, harnessId, onlyDuplicates, onlyInvisible, duplicateIds],
  );
  const stats = scan ? libraryStats(scan) : undefined;
  const filtered = query.trim() !== "" || harnessId !== undefined || onlyDuplicates || onlyInvisible;
  const working = busyKey !== undefined || driftBusy !== undefined || updateBusy !== undefined || checkingUpdates;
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
        {!library && (
          <button
            type="button"
            onClick={leave}
            disabled={leaveBlock === "busy"}
            title={leaveArmed ? "Leave without saving" : "Back to the library (Esc)"}
            className={`${leaveArmed ? btnDanger : btn} -ml-2 motion-safe:animate-fade`}
          >
            <BackArrow />
            {leaveArmed ? "Discard changes" : "Back"}
          </button>
        )}
        <h1 className="shrink-0 font-display text-[17px] font-medium">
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
              <button
                type="button"
                onClick={() => void runUpdateCheck()}
                disabled={!scan || working}
                title="Compare skills installed from GitHub with their repos. Nothing is installed until you choose."
                className={btn}
              >
                {checkingUpdates ? "Checking" : "Updates"}
              </button>
              <button type="button" onClick={() => open("auto")} disabled={!scan || working} className={btn}>
                Auto
              </button>
              <button type="button" onClick={() => open("settings")} disabled={working} className={btn}>
                Settings
              </button>
              <button type="button" onClick={() => open("install")} disabled={!scan || working} className={btnPrimary}>
                Install skill
              </button>
            </nav>
          </>
        )}
      </header>

      {!library && (
        <main className="min-h-0 flex-1 overflow-y-auto">
          <div key={screen} className={`${page} motion-safe:animate-enter`}>
            {screen === "settings" && <SettingsPanel onDirtyChange={onDirtyChange} onSaved={() => void rescan()} />}
            {screen === "auto" && scan && <AutoPanel skills={scan.skills} />}
            {screen === "install" && scan && (
              <InstallPanel harnesses={scan.harnesses} onBusyChange={onBusyChange} onInstalled={() => void rescan()} />
            )}
          </div>
        </main>
      )}

      {library && (
        <main className="min-h-0 flex-1 overflow-y-auto motion-safe:animate-fade">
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
          {done && (
            <Done
              className="px-8"
              onDismiss={() => setDone(undefined)}
              action={
                done.undo && (
                  <button type="button" disabled={busyKey !== undefined} onClick={() => done.undo && void undo(done.undo.backupId, done.undo.name)} className={`${btn} h-8`}>
                    Undo
                  </button>
                )
              }
            >
              {done.text}
            </Done>
          )}

          {scanning && !scan && <p className="px-8 py-6 text-dim">Reading harness folders…</p>}

          {scan && stats && (
            <>
              <section aria-label="Library summary" className="px-8 pb-5 pt-5">
                <div className="flex flex-wrap items-stretch divide-x divide-rule">
                <p className={stat}>
                  <span className={statNumber}>
                    <CountUp value={stats.skills} />
                  </span>
                  <span className="text-dim">skills</span>
                </p>
                <p className={stat}>
                  <span className={statNumber}>
                    <CountUp value={stats.harnesses} />
                  </span>
                  <span className="text-dim">harnesses found</span>
                </p>
                <button
                  type="button"
                  aria-pressed={onlyDuplicates}
                  disabled={stats.duplicateGroups === 0}
                  onClick={() => setOnlyDuplicates((v) => !v)}
                  title={onlyDuplicates ? "Show every skill" : "Show only skills that have a duplicate"}
                  className={statToggle}
                >
                  <span className={`${statNumber} ${stats.duplicateGroups > 0 ? "text-problem" : "text-dim"}`}>
                    <CountUp value={stats.duplicateGroups} />
                  </span>
                  <span className={`text-dim ${stats.duplicateGroups > 0 ? statHint : ""}`}>duplicate groups</span>
                </button>
                <button
                  type="button"
                  aria-pressed={onlyInvisible}
                  disabled={stats.invisible === 0}
                  onClick={() => setOnlyInvisible((v) => !v)}
                  title={onlyInvisible ? "Show every skill" : "Show only skills no harness can see"}
                  className={statToggle}
                >
                  <span className={`${statNumber} ${stats.invisible > 0 ? "" : "text-dim"}`}>
                    <CountUp value={stats.invisible} />
                  </span>
                  <span className={`text-dim ${stats.invisible > 0 ? statHint : ""}`}>invisible</span>
                </button>
                </div>
                <Spread harnesses={scan.harnesses} picked={harnessId} scanMs={scan.scanMs} onPick={setHarnessId} />
              </section>

              {filtered && (
                <div className="px-8 pb-4 motion-safe:animate-fade">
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
                </div>
              )}

              <UpdatesPanel
                statuses={updates}
                skills={scan.skills}
                busyId={updateBusy}
                onUpdate={(s, overwrite) => void applyUpdate(s, overwrite)}
                onUpdateAll={(list) => void applyAll(list)}
                onDismiss={() => setUpdates(undefined)}
              />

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
                    harnesses={chartColumns(scan.harnesses, scan.skills)}
                    skills={visible}
                    allSkills={scan.skills}
                    duplicates={scan.duplicates}
                    changed={changed}
                    busyKey={busyKey}
                    harnessFilter={harnessId}
                    query={query}
                    onHarnessFilter={setHarnessId}
                    onToggle={(skill, harness, on) => void toggle(skill, harness, on)}
                    onConvert={(skill, harness, to) => void convert(skill, harness, to)}
                    onRemove={(skill) => void remove(skill)}
                    onResolve={(keep, drop) => void resolve(keep, drop)}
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
              <ProjectSkills refreshKey={scan} />
            </>
          )}
        </main>
      )}
    </div>
  );
}
