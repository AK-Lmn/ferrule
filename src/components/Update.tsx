import { useCallback, useEffect, useState } from "react";
import { errorText } from "../lib/manage";
import {
  applyEvent,
  checkErrorText,
  checkMessage,
  findUpdate,
  progressText,
  startProgress,
  tauriUpdateDeps,
  type CheckResult,
  type PendingUpdate,
  type Progress,
} from "../lib/update";

const label = "font-mono text-[11px] uppercase tracking-[0.1em]";
const primary = `border border-text bg-text px-4 py-1.5 ${label} text-ink focus-visible:outline-1 focus-visible:outline-offset-2 focus-visible:outline-text disabled:cursor-not-allowed disabled:opacity-40`;
const secondary = `border border-line px-4 py-1.5 ${label} hover:bg-panel-2 focus-visible:outline-1 focus-visible:outline-text disabled:opacity-40`;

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
        <button type="button" onClick={() => void install()} disabled={progress !== undefined} className={primary}>
          {error ? "Try again" : `Install ${version}`}
        </button>
        {onLater && (
          <button type="button" onClick={onLater} disabled={progress !== undefined} className={secondary}>
            Later
          </button>
        )}
        <span role="status" className={`${label} text-dim`}>
          {progress ? progressText(progress) : ""}
        </span>
      </div>
      {error && <p className="mt-2 text-signal">The update did not install: {error}</p>}
    </>
  );
}

/** Shown under the header when a startup check finds a newer version. A failed check stays silent. */
export function UpdateNotice() {
  const [found, setFound] = useState<Extract<CheckResult, { kind: "available" }> | undefined>();
  useEffect(() => {
    let live = true;
    findUpdate(tauriUpdateDeps())
      .then((r) => {
        if (live && r.kind === "available") setFound(r);
      })
      .catch((e) => console.warn("update check failed:", errorText(e)));
    return () => {
      live = false;
    };
  }, []);
  if (!found) return null;
  return (
    <section aria-label="Update available" className="border border-line bg-panel p-4">
      <p className={`${label} text-text`}>Update available</p>
      <p className="mt-1 text-dim">
        Ferrule {found.version} is ready. Installing closes Ferrule while the installer runs.
      </p>
      {found.notes && <p className="mt-1 whitespace-pre-line text-dim">{found.notes}</p>}
      <InstallControls version={found.version} update={found.update} onLater={() => setFound(undefined)} />
    </section>
  );
}

/** The Settings section: check by hand and install from there. */
export function UpdateCheck() {
  const [checking, setChecking] = useState(false);
  const [result, setResult] = useState<CheckResult | undefined>();
  const [error, setError] = useState<string | undefined>();
  const run = useCallback(async () => {
    setChecking(true);
    setError(undefined);
    try {
      setResult(await findUpdate(tauriUpdateDeps()));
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
    <section aria-labelledby="updates-heading" className="border border-line bg-panel p-4">
      <h2 id="updates-heading" className={`${label} text-text`}>
        Updates
      </h2>
      <div className="mt-3 flex items-center gap-3">
        <button type="button" onClick={() => void run()} disabled={checking} className={secondary}>
          {checking ? "Checking" : "Check for updates"}
        </button>
        <span role="status" className="text-dim">
          {result ? checkMessage(result) : ""}
        </span>
      </div>
      {error && <p className="mt-2 text-signal">{error}</p>}
      {result?.kind === "available" && <InstallControls version={result.version} update={result.update} />}
    </section>
  );
}
