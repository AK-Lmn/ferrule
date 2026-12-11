// Shapes returned by the Rust `scan_harnesses` command (serde camelCase).

export type LinkKind = "folder" | "symlink" | "junction";
export type HookSupport = "yes" | "best-effort" | "no";
export type LinkMode = "symlink" | "junction" | "copy";

export interface Deployment {
  harnessId: string;
  /** Path of the entry inside the harness folder. */
  path: string;
  kind: LinkKind;
  /** True when the entry sits in a folder the harness no longer reads. */
  legacy: boolean;
}

export interface Skill {
  /** Real (resolved) folder path. Two entries that resolve to the same folder are one skill. */
  id: string;
  name: string;
  description: string;
  contentHash: string;
  deployments: Deployment[];
}

export interface HarnessInfo {
  id: string;
  displayName: string;
  skillsDir: string | null;
  legacyDirs: string[];
  detected: boolean;
  supportsHooks: HookSupport;
  linkMode: LinkMode;
  skillCount: number;
  /** Set when a folder could not be read; the rest of the scan still ran. */
  error: string | null;
  note: string | null;
}

export interface DuplicateGroup {
  id: number;
  matchedBy: Array<"hash" | "name">;
  skillIds: string[];
}

export type DriftKind = "missing" | "broken" | "wrong-target" | "stale" | "moved" | "source-missing" | "replaced";

export interface DriftItem {
  dest: string;
  skillId: string;
  skillName: string;
  harnessId: string;
  harnessName: string;
  mode: LinkMode;
  kind: DriftKind;
  detail: string;
  repairable: boolean;
  /** Repair overwrites files in the harness folder, so ask first. */
  destructive: boolean;
}

export interface UpdateStatus {
  skillId: string;
  source: string;
  state: "up-to-date" | "available" | "unavailable";
  /** The installed copy was edited here; updating replaces those edits. */
  localChanges: boolean;
  message: string | null;
}

export interface UpdateApplied {
  skillId: string;
  refreshed: string[];
  failed: Array<{ dest: string; error: string }>;
}

export interface ScanResult {
  harnesses: HarnessInfo[];
  skills: Skill[];
  duplicates: DuplicateGroup[];
  /** Entries that look like skills but could not be read (broken links, no SKILL.md access). */
  problems: string[];
  scanMs: number;
}
// Shapes returned by the Rust `get_settings_view` / accepted by `save_settings`.

export interface Settings {
  sharedDir: string;
  /** Harness id -> custom skills folder. Only differences from the default are stored. */
  harnessOverrides: Record<string, string>;
  /** Harness id -> sync mode. Only differences from the default are stored. */
  linkModeOverrides: Record<string, LinkMode>;
  /** Harnesses the user added by pointing at a folder. */
  customHarnesses: CustomHarness[];
}

/** A harness the user added. The id is `custom-` plus a slug and never changes once saved. */
export interface CustomHarness {
  id: string;
  displayName: string;
  skillsDir: string;
  linkMode: LinkMode;
}

export interface HarnessSetting {
  id: string;
  displayName: string;
  defaultSkillsDir: string | null;
  defaultLinkMode: LinkMode;
  note: string | null;
}

export interface SettingsView {
  settings: Settings;
  defaultSharedDir: string;
  harnesses: HarnessSetting[];
}

// Shapes returned by the Rust `preview_install` / `install_skill` commands.

export type SharedStatus = "fresh" | "installed" | "conflict";

export interface PreviewSkill {
  /** Folder inside the repo. Empty for a skill at the repo root. */
  subpath: string;
  /** Folder name it will have in the shared folder. */
  folder: string;
  name: string;
  description: string;
  status: SharedStatus;
}

export interface Preview {
  /** `owner/repo`. */
  source: string;
  skills: PreviewSkill[];
}

export interface InstallRequest {
  input: string;
  subpath?: string;
  folderName?: string;
  harnessIds: string[];
}

export interface HarnessOutcome {
  harnessId: string;
  ok: boolean;
  error: string | null;
}

export interface InstallResult {
  skillId: string;
  name: string;
  folder: string;
  alreadyInstalled: boolean;
  harnesses: HarnessOutcome[];
}

// ---- auto-trigger ----

export interface Triggers {
  keywords: string[];
  regex: string[];
  globs: string[];
  muted: boolean;
}

/** Saved rules, keyed by lowercase skill name. */
export interface TriggerFile {
  version: number;
  skills: Record<string, Triggers>;
}

export interface HarnessAutoView {
  id: string;
  displayName: string;
  support: HookSupport;
  /** Ferrule can switch auto-trigger on for this harness; otherwise it uses its own matching. */
  switchable: boolean;
  enabled: boolean;
  canEnable: boolean;
  blocker: string | null;
  explain: string;
  outOfDate: boolean;
  hooksDisabled: boolean;
  error: string | null;
}

export interface AutoView {
  harnesses: HarnessAutoView[];
  hookExe: string;
  hookExeFound: boolean;
}

export interface TestMatch {
  name: string;
  action: "load" | "suggest";
  reason: string;
  score: number;
}

export type SharpenState = "plain" | "sharpened" | "edited";

/** A skill whose description a harness matches prompts against. */
export interface SharpenItem {
  /** Real folder of the skill. */
  id: string;
  name: string;
  description: string;
  /** Harnesses that match it by description. */
  matchedBy: string[];
  /** Every harness that has it. */
  usedBy: string[];
  keywords: number;
  muted: boolean;
  state: SharpenState;
}

export interface SharpenPreview {
  current: string;
  proposed: string;
  changed: boolean;
  reason: string | null;
  note: string | null;
  keywordsUsed: string[];
  keywordsDropped: string[];
  baseHash: string;
}

export interface SharpenApplied {
  backup: string;
  refreshed: string[];
  skippedCopies: string[];
}

export interface Removed {
  name: string;
  /** Pass to `undo_remove` to put the skill back. */
  backupId: string;
  removed: string[];
  /** Copies with local edits, which stay where they are. */
  leftAlone: string[];
}

export interface Restored {
  skillId: string;
  restored: string[];
  /** Deployments whose place is now taken by something else. */
  skipped: string[];
}

export interface RemovedSkill {
  backupId: string;
  name: string;
  skillId: string;
  removedAt: string;
}

export interface Resolved {
  kept: string;
  removed: Removed[];
  /** Harness ids the kept skill was newly linked into. */
  linked: string[];
}

export interface SourceRecord {
  skillId: string;
  source: string;
  installedAt: string;
  contentHash: string;
  treeHash?: string;
  updatedAt?: string;
}

export interface SkillDetail {
  skillMd: string;
  /** SKILL.md was longer than the app reads. */
  truncated: boolean;
  files: Array<{ path: string; size: number }>;
  /** Every file, including any past the listed ones. */
  fileCount: number;
  source: SourceRecord | null;
}

export interface PlanItem {
  name: string;
  folder: string;
  source: string | null;
  action: "present" | "link" | "install" | "missing";
  /** Harnesses on this PC the import will touch. */
  harnesses: string[];
  /** Harnesses from the other PC that are not set up here. */
  notHere: string[];
}

export interface Imported {
  items: Array<{ folder: string; ok: boolean; message: string }>;
  rulesAdded: number;
}

export interface ProjectSkill {
  name: string;
  description: string;
  path: string;
  /** The folder inside the project, like `.claude/skills`. */
  place: string;
  harnesses: string[];
}

export interface ProjectScan {
  dir: string;
  name: string;
  skills: ProjectSkill[];
  error: string | null;
}
