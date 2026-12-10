// How Ferrule handles updates: whether it checks at startup, whether it installs on its own, and
// when it last checked. Kept in the webview's localStorage, so it needs no backend command.

export type UpdatePrefs = {
  /** Look for a new version each time Ferrule starts. */
  checkOnStart: boolean;
  /** Download a found update in the background and install it when Ferrule closes. */
  autoInstall: boolean;
  /** ISO time of the last check that got an answer. */
  lastChecked?: string;
};

export const DEFAULT_PREFS: UpdatePrefs = { checkOnStart: true, autoInstall: false };

/** The two calls of Storage this file uses, so tests can pass a plain object. */
export type KeyValue = Pick<Storage, "getItem" | "setItem">;

const KEY = "ferrule.updates";

export function readPrefs(store: KeyValue): UpdatePrefs {
  let raw: unknown;
  try {
    raw = JSON.parse(store.getItem(KEY) ?? "null");
  } catch {
    return { ...DEFAULT_PREFS };
  }
  if (!raw || typeof raw !== "object") return { ...DEFAULT_PREFS };
  const r = raw as Record<string, unknown>;
  const prefs: UpdatePrefs = {
    checkOnStart: typeof r.checkOnStart === "boolean" ? r.checkOnStart : DEFAULT_PREFS.checkOnStart,
    autoInstall: typeof r.autoInstall === "boolean" ? r.autoInstall : DEFAULT_PREFS.autoInstall,
  };
  if (typeof r.lastChecked === "string" && !Number.isNaN(Date.parse(r.lastChecked))) prefs.lastChecked = r.lastChecked;
  return prefs;
}

/** Saves the prefs. A storage failure is ignored: the choice then lasts until Ferrule closes. */
export function writePrefs(store: KeyValue, prefs: UpdatePrefs): void {
  try {
    store.setItem(KEY, JSON.stringify(prefs));
  } catch {
    // Private mode or a full disk. Nothing useful to tell the user.
  }
}

/** Records that a check got an answer, and returns the prefs as saved. */
export function markChecked(store: KeyValue, now: Date = new Date()): UpdatePrefs {
  const prefs = { ...readPrefs(store), lastChecked: now.toISOString() };
  writePrefs(store, prefs);
  return prefs;
}

/** What the startup check should do with these prefs. */
export function startupPlan(prefs: UpdatePrefs): "skip" | "notify" | "download" {
  if (!prefs.checkOnStart) return "skip";
  return prefs.autoInstall ? "download" : "notify";
}

const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const plural = (n: number, word: string) => `${n} ${word}${n === 1 ? "" : "s"}`;

export function lastCheckedText(iso: string | undefined, now: Date = new Date()): string {
  if (!iso) return "Never checked";
  const at = new Date(iso);
  const minutes = Math.floor((now.getTime() - at.getTime()) / 60_000);
  if (minutes < 1) return "Last checked just now";
  if (minutes < 60) return `Last checked ${plural(minutes, "minute")} ago`;
  const hours = Math.floor(minutes / 60);
  if (hours < 24) return `Last checked ${plural(hours, "hour")} ago`;
  const days = Math.floor(hours / 24);
  if (days === 1) return "Last checked yesterday";
  if (days < 7) return `Last checked ${days} days ago`;
  return `Last checked ${at.getDate()} ${MONTHS[at.getMonth()]} ${at.getFullYear()}`;
}

// Checking skills installed from GitHub downloads every source repo, so it is off unless chosen.
const SKILL_KEY = "ferrule.skillUpdates";

export function readSkillCheck(store: KeyValue): boolean {
  try {
    const raw = JSON.parse(store.getItem(SKILL_KEY) ?? "null") as { checkOnStart?: unknown } | null;
    return raw?.checkOnStart === true;
  } catch {
    return false;
  }
}

export function writeSkillCheck(store: KeyValue, on: boolean): void {
  try {
    store.setItem(SKILL_KEY, JSON.stringify({ checkOnStart: on }));
  } catch {
    // Same as writePrefs: the choice lasts until Ferrule closes.
  }
}
