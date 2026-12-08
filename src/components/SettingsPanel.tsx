import { useCallback, useEffect, useMemo, useState } from "react";
import { errorText } from "../lib/manage";
import { UpdateCheck } from "./Update";
import {
  buildSettings,
  getSettingsView,
  isDirty,
  modeWarning,
  saveSettings,
  toDraft,
  validateDraft,
  type Draft,
} from "../lib/settings";
import type { LinkMode, SettingsView } from "../lib/types";

interface Props {
  /** Leave the screen. */
  onClose: () => void;
  /** Settings were written, so the library should rescan. */
  onSaved: () => void;
}

const MODES: Array<{ value: LinkMode; label: string }> = [
  { value: "junction", label: "Junction (no admin needed)" },
  { value: "symlink", label: "Symlink (needs Developer Mode)" },
  { value: "copy", label: "Real copy" },
];

const labelClass = "font-mono text-[11px] uppercase tracking-[0.1em] text-dim";
const inputClass =
  "w-full min-w-0 border bg-panel px-3 py-2 font-mono text-[12px] placeholder:text-dim focus-visible:outline-1 focus-visible:outline-text aria-[invalid=true]:border-signal border-line";

export function SettingsPanel({ onClose, onSaved }: Props) {
  const [view, setView] = useState<SettingsView | undefined>();
  const [draft, setDraft] = useState<Draft | undefined>();
  const [loadError, setLoadError] = useState<string | undefined>();
  const [saveError, setSaveError] = useState<string | undefined>();
  const [saving, setSaving] = useState(false);
  const [saved, setSaved] = useState(false);
  // Leaving with unsaved changes needs a second click.
  const [armed, setArmed] = useState(false);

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
  const dirty = view && draft ? isDirty(draft, view) : false;
  const canSave = dirty && Object.keys(errors).length === 0 && !saving;

  if (loadError) {
    return (
      <div role="alert" className="border border-signal bg-panel p-4">
        <p className="font-mono text-[11px] uppercase tracking-[0.1em] text-signal">Could not load settings</p>
        <p className="mt-1 text-dim">{loadError}</p>
        <button type="button" onClick={onClose} className="mt-3 border border-line px-3 py-1 font-mono text-[11px] uppercase tracking-[0.1em] hover:bg-panel-2">
          Back
        </button>
      </div>
    );
  }
  if (!view || !draft) return <p className={labelClass}>Loading settings…</p>;

  const edit = (next: Draft) => {
    setDraft(next);
    setSaved(false);
    setSaveError(undefined);
    setArmed(false);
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

  const back = () => {
    if (dirty && !armed) return setArmed(true);
    onClose();
  };

  return (
    <div className="flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto">
      <section className="border border-line bg-panel p-4">
        <label htmlFor="shared-dir" className={labelClass}>
          Shared skills folder
        </label>
        <p className="mt-1 text-dim">Where the one real copy of each installed skill lives. New installs go here.</p>
        <input
          id="shared-dir"
          value={draft.sharedDir}
          placeholder={view.defaultSharedDir}
          aria-invalid={errors.shared ? true : undefined}
          aria-describedby={errors.shared ? "shared-dir-error" : undefined}
          onChange={(e) => edit({ ...draft, sharedDir: e.target.value })}
          spellCheck={false}
          className={`${inputClass} mt-2`}
        />
        {errors.shared && (
          <p id="shared-dir-error" className="mt-1 text-signal">
            {errors.shared}
          </p>
        )}
        {draft.sharedDir.trim() !== "" && draft.sharedDir.trim() !== view.defaultSharedDir && (
          <button
            type="button"
            onClick={() => edit({ ...draft, sharedDir: view.defaultSharedDir })}
            className="mt-2 font-mono text-[11px] uppercase tracking-[0.1em] text-dim underline hover:text-text"
          >
            Use default
          </button>
        )}
      </section>

      <section className="border border-line bg-panel">
        <h2 className="border-b border-line px-4 py-2 font-mono text-[11px] uppercase tracking-[0.1em]">Harnesses</h2>
        <p className="border-b border-line px-4 py-2 text-dim">
          The folder each harness reads skills from, and how Ferrule puts a skill there. A new mode applies to skills you
          turn on from now on. Skills already on keep theirs; switch one with To copy or To link on its row.
        </p>
        <ul>
          {view.harnesses.map((h) => {
            const d = draft.harnesses[h.id];
            const error = errors[h.id];
            const warning = modeWarning(h, d.mode);
            const customDir = d.dir.trim() !== "" && d.dir.trim() !== (h.defaultSkillsDir ?? "");
            return (
              <li key={h.id} className="grid gap-x-4 gap-y-2 border-b border-line px-4 py-3 last:border-b-0 md:grid-cols-[180px_minmax(0,1fr)_220px]">
                <div className="min-w-0">
                  <p className="font-medium">{h.displayName}</p>
                  {h.note && <p className="mt-0.5 text-dim">{h.note}</p>}
                </div>
                <div className="min-w-0">
                  <label htmlFor={`dir-${h.id}`} className="sr-only">
                    {h.displayName} skills folder
                  </label>
                  <input
                    id={`dir-${h.id}`}
                    value={d.dir}
                    placeholder={h.defaultSkillsDir ?? "No default folder"}
                    aria-invalid={error ? true : undefined}
                    aria-describedby={error ? `dir-${h.id}-error` : undefined}
                    onChange={(e) => edit({ ...draft, harnesses: { ...draft.harnesses, [h.id]: { ...d, dir: e.target.value } } })}
                    spellCheck={false}
                    className={inputClass}
                  />
                  {error && (
                    <p id={`dir-${h.id}-error`} className="mt-1 text-signal">
                      {error}
                    </p>
                  )}
                  {customDir && (
                    <button
                      type="button"
                      onClick={() => edit({ ...draft, harnesses: { ...draft.harnesses, [h.id]: { ...d, dir: h.defaultSkillsDir ?? "" } } })}
                      className="mt-1 font-mono text-[11px] uppercase tracking-[0.1em] text-dim underline hover:text-text"
                    >
                      Use default
                    </button>
                  )}
                </div>
                <div className="min-w-0">
                  <label htmlFor={`mode-${h.id}`} className="sr-only">
                    {h.displayName} sync mode
                  </label>
                  <select
                    id={`mode-${h.id}`}
                    value={d.mode}
                    onChange={(e) =>
                      edit({ ...draft, harnesses: { ...draft.harnesses, [h.id]: { ...d, mode: e.target.value as LinkMode } } })
                    }
                    className="w-full border border-line bg-panel px-2 py-2 font-mono text-[12px] focus-visible:outline-1 focus-visible:outline-text"
                  >
                    {MODES.map((m) => (
                      <option key={m.value} value={m.value}>
                        {m.label}
                      </option>
                    ))}
                  </select>
                  {warning && <p className="mt-1 text-signal">{warning}</p>}
                </div>
              </li>
            );
          })}
        </ul>
      </section>

      {saveError && (
        <div role="alert" className="border border-signal bg-panel p-4">
          <p className="font-mono text-[11px] uppercase tracking-[0.1em] text-signal">Not saved</p>
          <p className="mt-1 text-dim">{saveError}</p>
        </div>
      )}

      <div className="flex items-center gap-3">
        <button
          type="button"
          disabled={!canSave}
          onClick={() => void save()}
          className="border border-text bg-text px-4 py-1.5 font-mono text-[11px] uppercase tracking-[0.1em] text-ink focus-visible:outline-1 focus-visible:outline-offset-2 focus-visible:outline-text disabled:cursor-not-allowed disabled:opacity-40"
        >
          {saving ? "Saving" : "Save"}
        </button>
        <button
          type="button"
          onClick={back}
          className={`border px-4 py-1.5 font-mono text-[11px] uppercase tracking-[0.1em] focus-visible:outline-1 focus-visible:outline-text ${
            armed ? "border-signal bg-signal text-ink" : "border-line hover:bg-panel-2"
          }`}
        >
          {armed ? "Discard changes" : dirty ? "Cancel" : "Back"}
        </button>
        <span role="status" className="font-mono text-[11px] uppercase tracking-[0.1em] text-dim">
          {saved ? "Saved" : dirty && Object.keys(errors).length > 0 ? "Fix the highlighted fields to save" : ""}
        </span>
      </div>

      <UpdateCheck />
    </div>
  );
}
