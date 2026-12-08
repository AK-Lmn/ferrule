// In-app updates. The pure parts (what a check means, how far a download got) are tested; the
// Tauri calls come in through UpdateDeps so the tests never touch the network.

export type DownloadEvent =
  | { event: "Started"; data: { contentLength?: number } }
  | { event: "Progress"; data: { chunkLength: number } }
  | { event: "Finished" };

/** The parts of the plugin's Update object this app uses. */
export type PendingUpdate = {
  version: string;
  body?: string;
  downloadAndInstall: (onEvent?: (e: DownloadEvent) => void) => Promise<void>;
};

export type UpdateDeps = {
  inTauri: boolean;
  /** Whether this build carries an updater key and endpoint. */
  available: () => Promise<boolean>;
  check: () => Promise<PendingUpdate | null>;
};

export type CheckResult =
  | { kind: "unavailable" }
  | { kind: "current" }
  | { kind: "available"; version: string; notes?: string; update: PendingUpdate };

export async function findUpdate(deps: UpdateDeps): Promise<CheckResult> {
  if (!deps.inTauri || !(await deps.available())) return { kind: "unavailable" };
  const update = await deps.check();
  if (!update) return { kind: "current" };
  const notes = update.body?.trim() || undefined;
  return { kind: "available", version: update.version, notes, update };
}

export type Progress = { downloaded: number; total?: number; done: boolean };

export const startProgress = (): Progress => ({ downloaded: 0, done: false });

export function applyEvent(p: Progress, e: DownloadEvent): Progress {
  switch (e.event) {
    case "Started":
      return { ...p, total: e.data.contentLength || undefined };
    case "Progress":
      return { ...p, downloaded: p.downloaded + e.data.chunkLength };
    case "Finished":
      return { ...p, done: true };
  }
}

export function progressText(p: Progress): string {
  if (p.done) return "Starting the installer. Ferrule will close.";
  if (p.downloaded === 0) return "Starting download";
  if (p.total) return `Downloading ${Math.min(100, Math.round((p.downloaded / p.total) * 100))}%`;
  return `Downloading ${(p.downloaded / 1_048_576).toFixed(1)} MB`;
}

export function checkMessage(r: CheckResult): string {
  switch (r.kind) {
    case "current":
      return "You have the latest version.";
    case "unavailable":
      return "This build cannot update itself. New versions are on the GitHub releases page.";
    case "available":
      return `Ferrule ${r.version} is available.`;
  }
}

// The plugin's raw message when latest.json is missing (no published release yet) or unreadable,
// and the usual shapes of a failed request.
const NO_UPDATE_INFO = /valid release JSON|error sending request|network error|dns error|timed out/i;

/** What a failed manual check says. The raw error goes to the console. */
export function checkErrorText(raw: string): string {
  if (NO_UPDATE_INFO.test(raw)) {
    return "No update information found. You may be offline, or no release has been published yet.";
  }
  return `Could not check for updates: ${raw}`;
}

const inTauri = () => typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

/** The real Tauri calls. The plugin is only loaded when the build has an updater. */
export function tauriUpdateDeps(): UpdateDeps {
  return {
    inTauri: inTauri(),
    available: async () => {
      const { invoke } = await import("@tauri-apps/api/core");
      return invoke<boolean>("updater_available");
    },
    check: async () => {
      const { check } = await import("@tauri-apps/plugin-updater");
      return check({ timeout: 30_000 });
    },
  };
}
