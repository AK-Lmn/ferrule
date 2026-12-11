import { useCallback, useEffect, useMemo, useState } from "react";
import { harnessMark } from "../lib/chart";
import { browseFolder } from "../lib/install";
import { errorText } from "../lib/manage";
import { AppearancePicker } from "./AppearancePicker";
import { MoveLibrary } from "./MoveLibrary";
import { RemovedList } from "./RemovedList";
import { UpdateCheck } from "./Update";
import {
  addCustom,
  buildSettings,
  changedKeys,
  getSettingsView,
  isDirty,
  modeWarning,
  saveSettings,
  toDraft,
  validateDraft,
  type Draft,
} from "../lib/settings";
import type { HarnessSetting, LinkMode, SettingsView } from "../lib/types";
import { Problem } from "./Notice";
import { Mark, toneFill } from "./Tile";
import { btn, btnPrimary, field, fieldMono, heading, label, link, section } from "../ui";

interface Props {
  /** Told on every edit whether there are unsaved changes, so the header's Back can ask first. */
  onDirtyChange: (dirty: boolean) => void;
  /** Settings were written, so the library should rescan. */
  onSaved: () => void;
}

const MODES: Array<{ value: LinkMode; label: string; hint: string }> = [
  { value: "junction", label: "Junction", hint: "a link to the shared copy, no admin needed" },
  { value: "symlink", label: "Symlink", hint: "a link to the shared copy, needs Windows Developer Mode" },
  { value: "copy", label: "Copy", hint: "a separate real copy that edits to the shared skill don't reach" },
];

/** A small ink square beside anything with an unsaved edit. */
function Unsaved() {
  return <span title="Unsaved change" aria-label="Unsaved change" className="size-1.5 shrink-0 bg-ink motion-safe:animate-fade" />;
}

/** The three sync modes as one control. The ink block slides to the chosen mode. */
function ModeSwitch({
  harness,
  value,
  onChange,
}: {
  harness: Pick<HarnessSetting, "id" | "displayName">;
  value: LinkMode;
  onChange: (m: LinkMode) => void;
}) {
  const at = Math.max(0, MODES.findIndex((m) => m.value === value));
  return (
    <fieldset className="min-w-0">
      <legend className="sr-only">{harness.displayName} sync mode</legend>
      <div className="relative grid grid-cols-3 border border-rule bg-raised">
        <span
          aria-hidden
          style={{ transform: `translateX(${at * 100}%)` }}
          className="absolute inset-y-0 left-0 w-1/3 bg-ink transition-transform duration-200 ease-[var(--ease-settle)]"
        />
        {MODES.map((m) => (
          <label
            key={m.value}
            title={`${m.label}: ${m.hint}`}
            className="relative flex h-9 cursor-pointer items-center justify-center px-3 transition-colors duration-200 has-checked:text-raised has-focus-visible:outline-2 has-focus-visible:outline-offset-2 has-focus-visible:outline-ink [&:not(:has(:checked))]:hover:bg-ground"
          >
            <input
              type="radio"
              name={`mode-${harness.id}`}
              value={m.value}
              checked={value === m.value}
              onChange={() => onChange(m.value)}
              className="sr-only"
            />
            {m.label}
          </label>
        ))}
      </div>
    </fieldset>
  );
}

/** A folder path field with a Browse button joined to its right edge. */
function FolderField(props: {
  id: string;
  value: string;
  placeholder: string;
  error: string | undefined;
  onChange: (v: string) => void;
  onBrowse: () => void;
  label: string;
}) {
  const { id, value, placeholder, error, onChange, onBrowse } = props;
  return (
    <div className="flex">
      <input
        id={id}
        value={value}
        placeholder={placeholder}
        aria-invalid={error ? true : undefined}
        aria-describedby={error ? `${id}-error` : undefined}
        onChange={(e) => onChange(e.target.value)}
        spellCheck={false}
        className={`${fieldMono} relative focus-visible:z-10`}
      />
      <button type="button" onClick={onBrowse} aria-label={`Browse for ${props.label}`} className={`${btn} -ml-px`}>
        Browse
      </button>
    </div>
  );
}

export function SettingsPanel({ onDirtyChange, onSaved }: Props) {
  const [view, setView] = useState<SettingsView | undefined>();
  const [draft, setDraft] = useState<Draft | undefined>();
  const [loadError, setLoadError] = useState<string | undefined>();
  const [saveError, setSaveError] = useState<string | undefined>();
  const [browseError, setBrowseError] = useState<string | undefined>();
  const [saving, setSaving] = useState(false);
  const [saved, setSaved] = useState(false);

  const load = useCallback(async () => {
    try {
      const v = await getSettingsView();
      setView(v);
      setDraft(toDraft(v));
      setLoadError(undefined);
    } catch (e) {
      setLoadError(errorText(e));
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  const errors = useMemo(() => (view && draft ? validateDraft(draft, view) : {}), [view, draft]);
  const changed = useMemo(() => (view && draft ? changedKeys(draft, view) : new Set<string>()), [view, draft]);
  const dirty = view && draft ? isDirty(draft, view) : false;
  const canSave = dirty && Object.keys(errors).length === 0 && !saving;

  // Runs on every edit, not only when dirty flips, so a fresh edit also resets a pending "Discard changes".
  useEffect(() => {
    onDirtyChange(dirty);
  }, [dirty, draft, onDirtyChange]);

  if (loadError) {
    return (
      <div>
        <Problem title="Could not load settings" className="px-4">
          {loadError}
        </Problem>
      </div>
    );
  }
  if (!view || !draft) return <p className="text-dim">Loading settings…</p>;

  const edit = (next: Draft) => {
    setDraft(next);
    setSaved(false);
    setSaveError(undefined);
  };
  const editHarness = (id: string, change: Partial<Draft["harnesses"][string]>) =>
    edit({ ...draft, harnesses: { ...draft.harnesses, [id]: { ...draft.harnesses[id], ...change } } });
  const editCustom = (i: number, change: Partial<Draft["custom"][number]>) =>
    edit({ ...draft, custom: draft.custom.map((c, j) => (j === i ? { ...c, ...change } : c)) });
  const removeCustom = (i: number) => edit({ ...draft, custom: draft.custom.filter((_, j) => j !== i) });

  const browse = async (apply: (dir: string) => void) => {
    setBrowseError(undefined);
    try {
      const dir = await browseFolder("Choose a skills folder");
      if (dir) apply(dir);
    } catch (e) {
      setBrowseError(errorText(e));
    }
  };

  const save = async () => {
    setSaving(true);
    setSaveError(undefined);
    try {
      await saveSettings(buildSettings(draft, view));
      await load();
      setSaved(true);
      onSaved();
    } catch (e) {
      setSaveError(errorText(e));
    } finally {
      setSaving(false);
    }
  };

  const hasErrors = Object.keys(errors).length > 0;

  return (
    <div>
      {browseError && (
        <Problem title="Could not open the folder picker" onDismiss={() => setBrowseError(undefined)} className="mb-6 px-4">
          {browseError}
        </Problem>
      )}

      <section className={section}>
        <label htmlFor="shared-dir" className={`${heading} flex items-center gap-2`}>
          Shared skills folder
          {changed.has("shared") && <Unsaved />}
        </label>
        <p className="mt-1 text-dim">Where the one real copy of each installed skill lives. New installs go here.</p>
        <div className="mt-3">
          <FolderField
            id="shared-dir"
            label="the shared skills folder"
            value={draft.sharedDir}
            placeholder={view.defaultSharedDir}
            error={errors.shared}
            onChange={(v) => edit({ ...draft, sharedDir: v })}
            onBrowse={() => void browse((dir) => edit({ ...draft, sharedDir: dir }))}
          />
        </div>
        {errors.shared && (
          <p id="shared-dir-error" className="mt-1 text-problem">
            {errors.shared}
          </p>
        )}
        {draft.sharedDir.trim() !== "" && draft.sharedDir.trim() !== view.defaultSharedDir && (
          <button type="button" onClick={() => edit({ ...draft, sharedDir: view.defaultSharedDir })} className={`${link} mt-2`}>
            Use default
          </button>
        )}
      </section>

      <section className={section}>
        <h2 className={heading}>Harnesses</h2>
        <p className="mt-1 max-w-[72ch] text-dim">
          The folder each harness reads skills from, and how Ferrule puts a skill there. A new mode applies to skills you
          turn on from now on. Skills already on keep theirs; switch one with To copy or To link on its row.
        </p>
        <dl className="mt-3 grid max-w-[72ch] grid-cols-[auto_minmax(0,1fr)] gap-x-4 gap-y-1 text-[12px]">
          {MODES.map((m) => (
            <div key={m.value} className="contents">
              <dt className="font-medium text-ink">{m.label}</dt>
              <dd className="text-dim">{m.hint.charAt(0).toUpperCase() + m.hint.slice(1)}</dd>
            </div>
          ))}
        </dl>
        <ul className="mt-4 border-t border-rule">
          {view.harnesses.map((h) => {
            const d = draft.harnesses[h.id];
            const error = errors[h.id];
            const warning = modeWarning(h, d.mode);
            const customDir = d.dir.trim() !== "" && d.dir.trim() !== (h.defaultSkillsDir ?? "");
            const mark = harnessMark(h.id, h.displayName);
            return (
              <li
                key={h.id}
                className="grid items-start gap-x-6 gap-y-3 border-b border-rule py-4 md:grid-cols-[180px_minmax(0,1fr)_minmax(0,240px)]"
              >
                <div className="flex min-w-0 items-start gap-3">
                  <span aria-hidden className={`flex size-9 shrink-0 items-center justify-center ${toneFill[mark.tone]}`}>
                    <Mark id={h.id} symbol={mark.symbol} className="size-5" />
                  </span>
                  <div className="min-w-0">
                    <p className={`${label} flex items-center gap-2`}>
                      {h.displayName}
                      {changed.has(h.id) && <Unsaved />}
                    </p>
                    {h.note && <p className="mt-0.5 text-[12px] text-dim">{h.note}</p>}
                  </div>
                </div>
                <div className="min-w-0">
                  <label htmlFor={`dir-${h.id}`} className="sr-only">
                    {h.displayName} skills folder
                  </label>
                  <FolderField
                    id={`dir-${h.id}`}
                    label={`the ${h.displayName} skills folder`}
                    value={d.dir}
                    placeholder={h.defaultSkillsDir ?? "No default folder"}
                    error={error}
                    onChange={(v) => editHarness(h.id, { dir: v })}
                    onBrowse={() => void browse((dir) => editHarness(h.id, { dir }))}
                  />
                  {error && (
                    <p id={`dir-${h.id}-error`} className="mt-1 text-problem">
                      {error}
                    </p>
                  )}
                  {customDir && (
                    <button type="button" onClick={() => editHarness(h.id, { dir: h.defaultSkillsDir ?? "" })} className={`${link} mt-1.5`}>
                      Use default
                    </button>
                  )}
                </div>
                <div className="min-w-0">
                  <ModeSwitch harness={h} value={d.mode} onChange={(mode) => editHarness(h.id, { mode })} />
                  {warning && <p className="mt-1 text-[12px] text-problem">{warning}</p>}
                </div>
              </li>
            );
          })}
        </ul>
      </section>

      <section className={section}>
        <h2 className={`${heading} flex items-center gap-2`}>
          Harnesses you added
          {changed.has("custom") && <Unsaved />}
        </h2>
        <p className="mt-1 max-w-[72ch] text-dim">
          For a tool Ferrule does not know yet. Give it a name and the folder it reads skills from, and it gets a column like
          the others once that folder exists. Ferrule only writes inside that folder, and only when you turn a skill on there. Removing one hides its column and deletes nothing.
        </p>
        {draft.custom.length > 0 && (
          <ul className="mt-4 border-t border-rule">
            {draft.custom.map((c, i) => {
              const key = c.id || `new-${i}`;
              const nameError = errors[`custom:${i}:name`];
              const dirError = errors[`custom:${i}:dir`];
              const mark = c.displayName.trim() ? harnessMark(c.id || "custom", c.displayName) : { symbol: "", tone: "other" as const };
              const shownName = c.displayName.trim() || "this harness";
              return (
                <li
                  key={key}
                  className="grid items-start gap-x-6 gap-y-3 border-b border-rule py-4 md:grid-cols-[180px_minmax(0,1fr)_minmax(0,240px)]"
                >
                  <div className="flex min-w-0 items-start gap-3">
                    <span aria-hidden className={`flex size-9 shrink-0 items-center justify-center ${toneFill[mark.tone]}`}>
                      <Mark id={c.id || "custom"} symbol={mark.symbol} className="size-5" />
                    </span>
                    <div className="min-w-0 flex-1">
                      <label htmlFor={`custom-name-${i}`} className="sr-only">
                        Name
                      </label>
                      <input
                        id={`custom-name-${i}`}
                        value={c.displayName}
                        placeholder="Name"
                        aria-invalid={nameError ? true : undefined}
                        aria-describedby={nameError ? `custom-name-${i}-error` : undefined}
                        onChange={(e) => editCustom(i, { displayName: e.target.value })}
                        className={field}
                      />
                      {nameError && (
                        <p id={`custom-name-${i}-error`} className="mt-1 text-problem">
                          {nameError}
                        </p>
                      )}
                    </div>
                  </div>
                  <div className="min-w-0">
                    <label htmlFor={`custom-dir-${i}`} className="sr-only">
                      {shownName} skills folder
                    </label>
                    <FolderField
                      id={`custom-dir-${i}`}
                      label={`the ${shownName} skills folder`}
                      value={c.skillsDir}
                      placeholder={"D:\\tools\\my-agent\\skills"}
                      error={dirError}
                      onChange={(v) => editCustom(i, { skillsDir: v })}
                      onBrowse={() => void browse((dir) => editCustom(i, { skillsDir: dir }))}
                    />
                    {dirError && (
                      <p id={`custom-dir-${i}-error`} className="mt-1 text-problem">
                        {dirError}
                      </p>
                    )}
                  </div>
                  <div className="min-w-0">
                    <ModeSwitch
                      harness={{ id: key, displayName: shownName }}
                      value={c.linkMode}
                      onChange={(linkMode) => editCustom(i, { linkMode })}
                    />
                    <button type="button" onClick={() => removeCustom(i)} className={`${link} mt-1.5`}>
                      Remove
                    </button>
                  </div>
                </li>
              );
            })}
          </ul>
        )}
        <button type="button" onClick={() => edit(addCustom(draft))} className={`${btn} mt-4`}>
          Add a harness
        </button>
      </section>

      {saveError && (
        <Problem title="Not saved" className="mb-4 px-4">
          {saveError}
        </Problem>
      )}

      <div className="sticky bottom-0 z-10 -mx-8 flex items-center gap-4 border-t border-rule bg-ground px-8 py-3">
        <button type="button" disabled={!canSave} onClick={() => void save()} className={btnPrimary}>
          {saving ? "Saving" : "Save"}
        </button>
        <span role="status" className="flex items-center gap-2 text-dim">
          {saved ? (
            "Saved"
          ) : dirty && hasErrors ? (
            <span className="text-problem">Fix the highlighted fields to save</span>
          ) : dirty ? (
            <>
              <Unsaved />
              {changed.size} unsaved change{changed.size === 1 ? "" : "s"}
            </>
          ) : (
            ""
          )}
        </span>
        {dirty && !saving && (
          <button type="button" onClick={() => edit(toDraft(view))} className={`${link} ml-auto motion-safe:animate-fade`}>
            Undo changes
          </button>
        )}
      </div>

      <div className="pt-8">
        <AppearancePicker />
        <MoveLibrary harnessName={(id) => view.harnesses.find((h) => h.id === id)?.displayName ?? id} onImported={onSaved} />
        <RemovedList onRestored={onSaved} />
        <UpdateCheck />
      </div>
    </div>
  );
}
