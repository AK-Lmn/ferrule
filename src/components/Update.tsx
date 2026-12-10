import { useCallback, useEffect, useState, useSyncExternalStore } from "react";
import { createStartupUpdate } from "../lib/startupUpdate";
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
import { lastCheckedText, markChecked, readPrefs, readSkillCheck, writePrefs, writeSkillCheck, type UpdatePrefs } from "../lib/updatePrefs";
import { btn, btnPrimary, heading } from "../ui";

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

// One startup check per launch, shared by every mount of the notice.
const startup = createStartupUpdate({
  prefs: () => readPrefs(store()),
  find: () => findUpdate(tauriUpdateDeps()),
  stage: (update) => stageUpdate(update, tauriCloseHook, () => readPrefs(store()).autoInstall),
  markChecked: () => void markChecked(store()),
});

/**
 * The startup check's result, under the header. The check runs only when Settings allows it. With
 * automatic installs on, a found update downloads first and installs when Ferrule closes; if that
 * download fails, the plain notice shows instead. A failed check stays silent. Leaving the screen
 * unmounts this, but the download and the install on close carry on.
 */
export function UpdateNotice() {
  const { found, staged, hidden } = useSyncExternalStore(startup.subscribe, startup.get);
  useEffect(() => startup.start(), []);
  if (!found || hidden) return null;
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
        <StagedControls staged={staged} onHide={startup.hide} />
      ) : (
        <InstallControls version={found.version} update={found.update} onLater={startup.hide} />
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
  const [skillCheck, setSkillCheck] = useState(() => readSkillCheck(store()));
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
        <Pref
          id="skill-updates-on-start"
          checked={skillCheck}
          onChange={(on) => {
            writeSkillCheck(store(), on);
            setSkillCheck(on);
          }}
          title="Check skills from GitHub for updates when Ferrule starts"
          hint="Downloads the repo of every skill installed from GitHub and compares it with your copy. Nothing is installed until you choose. Off means the library's Updates button is the only check."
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
