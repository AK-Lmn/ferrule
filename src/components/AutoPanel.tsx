import { useEffect, useMemo, useState } from "react";
import {
  actionFor,
  getAutoView,
  getTriggers,
  joinLines,
  parseKeywords,
  parseLines,
  rulesSummary,
  saveTriggers,
  setAuto,
  statusFor,
  switchableHarnesses,
  testAutoPrompt,
  uniqueSkillNames,
} from "../lib/auto";
import { errorText } from "../lib/manage";
import type { AutoView, Skill, TestMatch, TriggerFile, Triggers } from "../lib/types";
import { area, btn, btnPrimary, field, heading, label, section, select, status as statusText, toneText } from "../ui";
import { Problem } from "./Notice";
import { SharpenPanel } from "./SharpenPanel";

interface Props {
  skills: Skill[];
  onClose: () => void;
}


const blank: Triggers = { keywords: [], regex: [], globs: [], muted: false };

export function AutoPanel({ skills, onClose }: Props) {
  const [view, setView] = useState<AutoView | undefined>();
  const [triggers, setTriggers] = useState<TriggerFile | undefined>();
  const [error, setError] = useState<string | undefined>();
  const [busyId, setBusyId] = useState<string | undefined>();

  const [testHarness, setTestHarness] = useState("claude-code");
  const [prompt, setPrompt] = useState("");
  const [testing, setTesting] = useState(false);
  const [results, setResults] = useState<TestMatch[] | undefined>();

  const [editing, setEditing] = useState<string | undefined>();
  const [keywords, setKeywords] = useState("");
  const [regex, setRegex] = useState("");
  const [globs, setGlobs] = useState("");
  const [muted, setMuted] = useState(false);
  const [saving, setSaving] = useState(false);
  const [ruleError, setRuleError] = useState<string | undefined>();

  const names = useMemo(() => uniqueSkillNames(skills), [skills]);

  useEffect(() => {
    let live = true;
    Promise.all([getAutoView(), getTriggers()])
      .then(([v, t]) => {
        if (!live) return;
        setView(v);
        setTriggers(t);
      })
      .catch((e) => live && setError(errorText(e)));
    return () => {
      live = false;
    };
  }, []);

  const toggle = async (id: string, on: boolean) => {
    setBusyId(id);
    setError(undefined);
    try {
      setView(await setAuto(id, on));
    } catch (e) {
      setError(errorText(e));
    } finally {
      setBusyId(undefined);
    }
  };

  const runTest = async () => {
    setTesting(true);
    setError(undefined);
    try {
      setResults(await testAutoPrompt(testHarness, prompt));
    } catch (e) {
      setError(errorText(e));
    } finally {
      setTesting(false);
    }
  };

  const startEdit = (name: string) => {
    const t = triggers?.skills[name.toLowerCase()] ?? blank;
    setEditing(name);
    setKeywords(t.keywords.join(", "));
    setRegex(joinLines(t.regex));
    setGlobs(joinLines(t.globs));
    setMuted(t.muted);
    setRuleError(undefined);
  };

  const save = async () => {
    if (!editing) return;
    setSaving(true);
    setRuleError(undefined);
    try {
      setTriggers(await saveTriggers(editing, { keywords: parseKeywords(keywords), regex: parseLines(regex), globs: parseLines(globs), muted }));
      setEditing(undefined);
      setResults(undefined); // an old test no longer reflects the rules
    } catch (e) {
      setRuleError(errorText(e));
    } finally {
      setSaving(false);
    }
  };

  const switchable = switchableHarnesses(view);
  const testTarget = switchable.find((h) => h.id === testHarness) ?? switchable[0];
  const testName = testTarget?.displayName ?? "Claude Code";
  const running = switchable.filter((h) => h.enabled);

  return (
    <div>
      {error && (
        <Problem title="Could not continue" className="mb-6 px-4">
          {error}
        </Problem>
      )}

      <section className={section}>
        <h2 className={heading}>Auto-trigger by harness</h2>
        {!view && !error && <p className="mt-2 text-dim">Checking harnesses…</p>}
        <ul className="mt-3 border-t border-rule">
          {view?.harnesses
            .filter((h) => h.id !== "agents")
            .map((h) => {
              const status = statusFor(h);
              const action = actionFor(h);
              return (
                <li key={h.id} className="flex items-start justify-between gap-6 border-b border-rule py-3">
                  <div className="min-w-0">
                    <p className="flex flex-wrap items-baseline gap-x-3">
                      <span className={label}>{h.displayName}</span>
                      <span className={`${statusText} ${toneText[status.tone]}`}>{status.label}</span>
                    </p>
                    <p className="mt-0.5 text-dim">{h.explain}</p>
                    {h.blocker && !h.enabled && <p className="mt-0.5 break-words text-problem">{h.blocker}</p>}
                    {h.error && <p className="mt-0.5 break-words text-problem">{h.error}</p>}
                  </div>
                  {action && (
                    <button
                      type="button"
                      disabled={busyId !== undefined}
                      onClick={() => void toggle(h.id, action.on)}
                      className={action.on ? btnPrimary : btn}
                    >
                      {busyId === h.id ? "Working" : action.label}
                    </button>
                  )}
                </li>
              );
            })}
        </ul>
        {running.map((h) => (
          <p key={h.id} className="mt-3 text-dim">
            {h.id === "opencode"
              ? "To see it work in OpenCode, start a new session and send a prompt that fits one of your skills. OpenCode does not keep the added text in the chat, so a skill is present only for the prompt that matched. If nothing happens, restart OpenCode once."
              : "To see it work, start a new Claude Code chat and send a prompt that fits one of your skills. The skill text is added before Claude answers."}
          </p>
        ))}
      </section>

      <section className={section}>
        <label htmlFor="auto-test" className={heading}>
          Try a prompt
        </label>
        <p className="mt-1 text-dim">See what {testName} would load or suggest for it, with the rules saved below. Nothing is sent anywhere.</p>
        <div className="mt-3 flex gap-2">
          {switchable.length > 1 && (
            <select
              aria-label="Harness to test"
              value={testTarget?.id}
              onChange={(e) => {
                setTestHarness(e.target.value);
                setResults(undefined);
              }}
              className={`${select} w-44`}
            >
              {switchable.map((h) => (
                <option key={h.id} value={h.id}>
                  {h.displayName}
                </option>
              ))}
            </select>
          )}
          <input
            id="auto-test"
            value={prompt}
            onChange={(e) => {
              setPrompt(e.target.value);
              setResults(undefined);
            }}
            onKeyDown={(e) => {
              if (e.key === "Enter" && prompt.trim() && !testing) void runTest();
            }}
            placeholder="Extract the text from this PDF"
            className={field}
          />
          <button type="button" disabled={!prompt.trim() || testing} onClick={() => void runTest()} className={btnPrimary}>
            {testing ? "Testing" : "Test"}
          </button>
        </div>
        {results && (
          <div role="status" className="mt-3">
            {results.length === 0 ? (
              <p className="text-dim">Nothing would fire. {testName} would use its own matching.</p>
            ) : (
              <ul className="border-t border-rule">
                {results.map((r) => (
                  <li key={r.name} className="grid grid-cols-[80px_minmax(0,220px)_minmax(0,1fr)] items-baseline gap-x-4 border-b border-rule py-2">
                    <span className={`${statusText} ${r.action === "load" ? "text-el-oc" : "text-dim"}`}>{r.action === "load" ? "Loads" : "Suggests"}</span>
                    <span className="truncate font-semibold">{r.name}</span>
                    <span className="text-dim">{r.reason}</span>
                  </li>
                ))}
              </ul>
            )}
          </div>
        )}
      </section>

      <SharpenPanel triggers={triggers} />

      <section className={section}>
        <h2 className={heading}>Rules per skill</h2>
        <p className="mt-1 text-dim">
          With no rules, a skill is matched on its name and description. Add keywords, patterns or file patterns to say exactly when it should load. Rules are kept in Ferrule&apos;s own
          folder, never in the skill.
        </p>
        {names.length === 0 && <p className="mt-3 text-dim">No skills found yet.</p>}
        <ul className="mt-3 border-t border-rule">
          {names.map((name, i) => {
            const open = editing === name;
            return (
              <li key={name} className={`border-b border-rule ${open ? "bg-raised" : ""}`}>
                <div className="flex min-h-12 items-center justify-between gap-4 px-3 py-1.5">
                  <div className="flex min-w-0 items-baseline gap-3">
                    <span className="truncate font-semibold">{name}</span>
                    <span className="truncate text-dim">{rulesSummary(triggers?.skills[name.toLowerCase()])}</span>
                  </div>
                  {!open && (
                    <button
                      type="button"
                      disabled={saving || !triggers}
                      onClick={() => startEdit(name)}
                      aria-label={`Edit rules for ${name}`}
                      className={`${btn} h-8`}
                    >
                      Edit
                    </button>
                  )}
                </div>
                {open && (
                  <div className="space-y-4 px-3 pb-4">
                    <div>
                      <label htmlFor={`kw-${i}`} className={label}>
                        Keywords
                      </label>
                      <textarea id={`kw-${i}`} rows={2} value={keywords} onChange={(e) => setKeywords(e.target.value)} placeholder="pdf, acrobat" className={`${area} mt-1`} />
                    </div>
                    <div>
                      <label htmlFor={`re-${i}`} className={label}>
                        Patterns, one per line
                      </label>
                      <textarea id={`re-${i}`} rows={2} value={regex} onChange={(e) => setRegex(e.target.value)} placeholder={"\\bABC-\\d+\\b"} spellCheck={false} className={`${area} mt-1`} />
                    </div>
                    <div>
                      <label htmlFor={`gl-${i}`} className={label}>
                        File patterns, one per line
                      </label>
                      <textarea id={`gl-${i}`} rows={2} value={globs} onChange={(e) => setGlobs(e.target.value)} placeholder="**/*.pdf" spellCheck={false} className={`${area} mt-1`} />
                    </div>
                    <label className="flex items-center gap-2">
                      <input type="checkbox" checked={muted} onChange={(e) => setMuted(e.target.checked)} />
                      <span>Never trigger this skill automatically</span>
                    </label>
                    {ruleError && (
                      <p role="alert" className="break-words text-problem">
                        {ruleError}
                      </p>
                    )}
                    <div className="flex gap-2">
                      <button type="button" disabled={saving} onClick={() => void save()} className={btnPrimary}>
                        {saving ? "Saving" : "Save rules"}
                      </button>
                      <button type="button" disabled={saving} onClick={() => setEditing(undefined)} className={btn}>
                        Cancel
                      </button>
                    </div>
                  </div>
                )}
              </li>
            );
          })}
        </ul>
      </section>

      <div className="border-t border-rule pt-6">
        <button type="button" onClick={onClose} className={btn}>
          Done
        </button>
      </div>
    </div>
  );
}