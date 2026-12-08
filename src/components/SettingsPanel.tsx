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
import { Problem } from "./Notice";
import { btn, btnDanger, btnPrimary, fieldMono, heading, label, link, section, select } from "../ui";

interface Props {
  /** Leave the screen. */
  onClose: () => void;
  /** Settings were written, so the library should rescan. */
  onSaved: () => void;
}

const MODES: Array<{ value: LinkMode; label: string }> = [
  { value: "junction", label: "Junction (no admin)" },
  { value: "symlink", label: "Symlink (Developer Mode)" },
  { value: "copy", label: "Real copy" },
];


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
      <div>
        <Problem title="Could not load settings" className="px-4">
          {loadError}
        </Problem>
        <button type="button" onClick={onClose} className={`${btn} mt-4`}>
          Back
        </button>
      </div>
    );
  }
  if (!view || !draft) return <p className="text-dim">Loading settings…</p>;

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
    <div>
      <section className={section}>
        <label htmlFor="shared-dir" className={heading}>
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
          className={`${fieldMono} mt-3`}
        />
        {errors.shared && (
          <p id="shared-dir-error" className="mt-1 text-problem">
            {errors.shared}
          </p>
        )}
        {draft.sharedDir.trim() !== "" && draft.sharedDir.trim() !== view.defaultSharedDir && (
          <button
            type="button"
            onClick={() => edit({ ...draft, sharedDir: view.defaultSharedDir })}
            className={`${link} mt-2`}
          >
            Use default
          </button>
        )}
      </section>

      <section className={section}>
        <h2 className={heading}>Harnesses</h2>
        <p className="mt-1 text-dim">
          The folder each harness reads skills from, and how Ferrule puts a skill there. A new mode applies to skills you
          turn on from now on. Skills already on keep theirs; switch one with To copy or To link on its row.
        </p>
        <ul className="mt-4 border-t border-rule">
          {view.harnesses.map((h) => {
            const d = draft.harnesses[h.id];
            const error = errors[h.id];
            const warning = modeWarning(h, d.mode);
            const customDir = d.dir.trim() !== "" && d.dir.trim() !== (h.defaultSkillsDir ?? "");
            return (
              <li key={h.id} className="grid gap-x-4 gap-y-2 border-b border-rule py-3 md:grid-cols-[150px_minmax(0,1fr)_250px]">
                <div className="min-w-0">
                  <p className={label}>{h.displayName}</p>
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
                    className={fieldMono}
                  />
                  {error && (
                    <p id={`dir-${h.id}-error`} className="mt-1 text-problem">
                      {error}
                    </p>
                  )}
                  {customDir && (
                    <button
                      type="button"
                      onClick={() => edit({ ...draft, harnesses: { ...draft.harnesses, [h.id]: { ...d, dir: h.defaultSkillsDir ?? "" } } })}
                      className={`${link} mt-1`}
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
                    className={select}
                  >
                    {MODES.map((m) => (
                      <option key={m.value} value={m.value}>
                        {m.label}
                      </option>
                    ))}
                  </select>
                  {warning && <p className="mt-1 text-problem">{warning}</p>}
                </div>
              </li>
            );
          })}
        </ul>
      </section>

      {saveError && (
        <Problem title="Not saved" className="mb-4 px-4">
          {saveError}
        </Problem>
      )}

      <div className="flex items-center gap-3 pb-8">
        <button
          type="button"
          disabled={!canSave}
          onClick={() => void save()}
          className={btnPrimary}
        >
          {saving ? "Saving" : "Save"}
        </button>
        <button
          type="button"
          onClick={back}
          className={armed ? btnDanger : btn}
        >
          {armed ? "Discard changes" : dirty ? "Cancel" : "Back"}
        </button>
        <span role="status" className="text-dim">
          {saved ? "Saved" : dirty && Object.keys(errors).length > 0 ? "Fix the highlighted fields to save" : ""}
        </span>
      </div>

      <div className="border-t border-rule pt-6">
        <UpdateCheck />
      </div>
    </div>
  );
}
