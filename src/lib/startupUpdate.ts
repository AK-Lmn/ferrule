// The startup update check, run once per launch. It lives outside React so that leaving the library
// screen (which unmounts the notice) cannot cancel a download or the install waiting for the window
// to close.
import type { CheckResult, PendingUpdate, Staged } from "./update";
import { startupPlan, type UpdatePrefs } from "./updatePrefs";

export type Available = Extract<CheckResult, { kind: "available" }>;

export type StartupState = {
  found?: Available;
  /** Downloaded and set to install when the window closes. */
  staged?: Staged;
  hidden: boolean;
};

export type StartupDeps = {
  prefs: () => UpdatePrefs;
  find: () => Promise<CheckResult>;
  stage: (update: PendingUpdate) => Promise<Staged>;
  markChecked: () => void;
};

export function createStartupUpdate(deps: StartupDeps) {
  let state: StartupState = { hidden: false };
  let started = false;
  const listeners = new Set<() => void>();
  const set = (next: Partial<StartupState>) => {
    state = { ...state, ...next };
    listeners.forEach((l) => l());
  };

  async function run() {
    const plan = startupPlan(deps.prefs());
    if (plan === "skip") return;
    let r: CheckResult;
    try {
      r = await deps.find();
    } catch (e) {
      console.warn("update check failed:", e);
      return;
    }
    if (r.kind !== "unavailable") deps.markChecked();
    if (r.kind !== "available") return;
    let staged: Staged | undefined;
    if (plan === "download") {
      try {
        staged = await deps.stage(r.update);
      } catch (e) {
        console.warn("background download failed:", e);
      }
    }
    set({ found: r, staged });
  }

  return {
    /** Runs the check the first time it is called. Later calls do nothing. */
    start() {
      if (started) return;
      started = true;
      void run();
    },
    get: () => state,
    subscribe(listener: () => void) {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
    hide: () => set({ hidden: true }),
  };
}
