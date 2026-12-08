import { useCallback, useEffect, useState } from "react";
import { errorText } from "../lib/manage";
import {
  appVersion,
  applyEvent,
  checkErrorText,
  checkMessage,
  findUpdate,
  progressText,
  stageUpdate,
  startProgress,
  tauriCloseHook,
  tauriUpdateDeps,
  type CheckResult,
  type PendingUpdate,
  type Progress,
  type Staged,
} from "../lib/update";
import { lastCheckedText, markChecked, readPrefs, startupPlan, writePrefs, type UpdatePrefs } from "../lib/updatePrefs";
import { btn, btnPrimary, heading } from "../ui";

type Available = Extract<CheckResult, { kind: "available" }>;

const store = () => window.localStorage;

/** Download and run the installer, tracking progress. On Windows the app closes when the installer starts. */
function useInstall(update: PendingUpdate) {
  const [progress, setProgress] = useState<Progress | undefined>();
  const [error, setError] = useState<string | undefined>();
  const install = useCallback(async () => {
    setError(undefined);
    let p = startProgress();
    setProgress(p);
    try {
      await update.downloadAndInstall((e) => {
        p = applyEvent(p, e);
        setProgress(p);
      });
    } catch (e) {
      setProgress(undefined);
      setError(errorText(e));
    }
  }, [update]);
  return { progress, error, install };
}

function InstallControls({ version, update, onLater }: { version: string; update: PendingUpdate; onLater?: () => void }) {
  const { progress, error, install } = useInstall(update);
  return (
    <>
      <div className="mt-3 flex items-center gap-3">
        <button type="button" onClick={() => void install()} disabled={progress !== undefined} className={btnPrimary}>
          {error ? "Try again" : `Install ${version}`}
        </button>
        {onLater && (
          <button type="button" onClick={onLater} disabled={progress !== undefined} className={btn}>
            Later
          </button>
        )}
        <span role="status" className="text-dim tabular-nums">
          {progress ? progressText(progress) : ""}
        </span>
      </div>
      {error && <p className="mt-2 text-problem">The update did not install: {error}</p>}
    </>
  );
}

/** The update was downloaded in the background and installs when Ferrule closes. */
function StagedControls({ staged, onHide }: { staged: Staged; onHide: () => void }) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | undefined>();
  const now = async () => {
    setBusy(true);
    setError(undefined);
    try {
      await staged.installNow();
    } catch (e) {
      setError(errorText(e));
    } finally {
      setBusy(false);
    }
  };
  return (
    <>
      <div className="mt-3 flex items-center gap-3">
        <button type="button" onClick={() => void now()} disabled={busy} className={btnPrimary}>
          {busy ? "Starting the installer" : error ? "Try again" : "Install now"}
        </button>
        <button type="button" onClick={onHide} disabled={busy} className={btn}>
          Hide
        </button>
      </div>
      {error && <p className="mt-2 text-problem">The update did not install: {error}</p>}
    </>
  );
}

/**
 * The startup check, under the header. It runs only when Settings allows it. With automatic installs
 * on, a found update downloads first and installs when Ferrule closes; if that download fails, the
 * plain notice shows instead. A failed check stays silent.
 */
export function UpdateNotice() {
  const [found, setFound] = useState<Available | undefined>();
  const [staged, setStaged] = useState<Staged | undefined>();
  useEffect(() => {
    const plan = startupPlan(readPrefs(store()));
    if (plan === "skip") return;
    let live = true;
    let mine: Staged | undefined;
    void (async () => {
      let r: CheckResult;
      try {
        r = await findUpdate(tauriUpdateDeps());
      } catch (e) {
        console.warn("update check failed:", errorText(e));
        return;
      }
      if (r.kind !== "unavailable") markChecked(store());
      if (!live || r.kind !== "available") return;
      if (plan === "download") {
        try {
          const s = await stageUpdate(r.update, tauriCloseHook, () => readPrefs(store()).autoInstall);
          if (!live) return s.cancel();
          mine = s;
          setStaged(s);
        } catch (e) {
          console.warn("background download failed:", errorText(e));
        }
      }
      if (live) setFound(r);
    })();
    return () => {
      live = false;
      mine?.cancel();
    };
  }, []);
  if (!found) return null;
  return (
    <section aria-label="Update available" className="border-b border-rule bg-raised px-8 py-4 motion-safe:animate-enter">
      {staged ? (
        <>
          <p className="font-medium">Ferrule {found.version} is downloaded</p>
          <p className="mt-0.5 text-dim">It installs when you close Ferrule, or install it now. Ferrule closes while the installer runs.</p>
        </>
      ) : (
        <>
          <p className="font-medium">Update available</p>
          <p className="mt-0.5 text-dim">Ferrule {found.version} is ready. Installing closes Ferrule while the installer runs.</p>
        </>
      )}
      {found.notes && <p className="mt-1 whitespace-pre-line text-dim">{found.notes}</p>}
      {staged ? (
        <StagedControls staged={staged} onHide={() => setFound(undefined)} />
      ) : (
        <InstallControls version={found.version} update={found.update} onLater={() => setFound(undefined)} />
      )}
    </section>
  );
}

/** One preference as a checkbox row with a line of explanation under it. */
function Pref(props: {
  id: string;
  checked: boolean;
  disabled?: boolean;
  onChange: (on: boolean) => void;
  title: string;
  hint: string;
}) {
  return (
    <div className={`flex items-start gap-3 ${props.disabled ? "opacity-45" : ""}`}>
      <input
        id={props.id}
        type="checkbox"
        checked={props.checked}
        disabled={props.disabled}
        onChange={(e) => props.onChange(e.target.checked)}
        aria-describedby={`${props.id}-hint`}
        className="mt-0.5 size-4 shrink-0 cursor-pointer accent-ink disabled:cursor-not-allowed"
      />
      <div className="min-w-0">
        <label htmlFor={props.id} className={`font-medium text-ink ${props.disabled ? "cursor-not-allowed" : "cursor-pointer"}`}>
          {props.title}
        </label>
        <p id={`${props.id}-hint`} className="mt-0.5 text-dim">
          {props.hint}
        </p>
      </div>
    </div>
  );
}

/** The Settings section: when to check and whether to install on its own, plus a check by hand. */
export function UpdateCheck() {
  const [prefs, setPrefs] = useState<UpdatePrefs>(() => readPrefs(store()));
  const [version, setVersion] = useState<string | undefined>();
  const [checking, setChecking] = useState(false);
  const [result, setResult] = useState<CheckResult | undefined>();
  const [error, setError] = useState<string | undefined>();

  useEffect(() => {
    appVersion()
      .then(setVersion)
      .catch(() => setVersion(undefined));
  }, []);

  const change = (next: Partial<UpdatePrefs>) => {
    const p = { ...readPrefs(store()), ...next };
    writePrefs(store(), p);
    setPrefs(p);
  };

  const run = useCallback(async () => {
    setChecking(true);
    setError(undefined);
    try {
      const r = await findUpdate(tauriUpdateDeps());
      if (r.kind !== "unavailable") setPrefs(markChecked(store()));
      setResult(r);
    } catch (e) {
      const raw = errorText(e);
      console.warn("update check failed:", raw);
      setResult(undefined);
      setError(checkErrorText(raw));
    } finally {
      setChecking(false);
    }
  }, []);

  return (
    <section aria-labelledby="updates-heading">
      <h2 id="updates-heading" className={heading}>
        Updates
      </h2>
      <p className="mt-1 text-dim tabular-nums">
        {version ? `Version ${version}. ` : ""}
        {lastCheckedText(prefs.lastChecked)}.
      </p>
      <div className="mt-4 grid max-w-[72ch] gap-4">
        <Pref
          id="update-on-start"
          checked={prefs.checkOnStart}
          onChange={(on) => change({ checkOnStart: on })}
          title="Check for updates when Ferrule starts"
          hint="Asks GitHub for the latest release each time Ferrule opens. Off means Ferrule only checks when you press the button below."
        />
        <Pref
          id="update-auto-install"
          checked={prefs.autoInstall}
          disabled={!prefs.checkOnStart}
          onChange={(on) => change({ autoInstall: on })}
          title="Install updates automatically"
          hint={
            prefs.checkOnStart
              ? "Downloads a new version in the background and installs it when you close Ferrule, so nothing interrupts your work."
              : "Needs the startup check above."
          }
        />
      </div>
      <div className="mt-5 flex items-center gap-3">
        <button type="button" onClick={() => void run()} disabled={checking} className={btn}>
          {checking ? "Checking" : "Check for updates"}
        </button>
        <span role="status" className="text-dim">
          {result ? checkMessage(result) : ""}
        </span>
      </div>
      {error && <p className="mt-2 text-problem">{error}</p>}
      {result?.kind === "available" && <InstallControls version={result.version} update={result.update} />}
    </section>
  );
}
