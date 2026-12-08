import { useEffect, useMemo, useState } from "react";
import {
  actionFor,
  filterNames,
  getAutoView,
  getTriggers,
  hasRules,
  joinLines,
  parseKeywords,
  parseLines,
  resultTally,
  rulesSummary,
  saveTriggers,
  setAuto,
  statusFor,
  switchableHarnesses,
  testAutoPrompt,
  uniqueSkillNames,
  type Tone,
} from "../lib/auto";
import { harnessMark } from "../lib/chart";
import { errorText } from "../lib/manage";
import type { AutoView, HarnessAutoView, Skill, TestMatch, TriggerFile, Triggers } from "../lib/types";
import { area, btn, btnPrimary, field, heading, label, section, status as statusText, toneText } from "../ui";
import { Problem } from "./Notice";
import { SharpenPanel } from "./SharpenPanel";
import { Chevron } from "./SkillChart";
import { Mark, toneFill } from "./Tile";

interface Props {
  skills: Skill[];
}

const blank: Triggers = { keywords: [], regex: [], globs: [], muted: false };

const HOW_TO_SEE: Record<string, string> = {
  opencode:
    "To see it work in OpenCode, start a new session and send a prompt that fits one of your skills. OpenCode does not keep the added text in the chat, so a skill is present only for the prompt that matched. If nothing happens, restart OpenCode once.",
  "claude-code": "To see it work, start a new Claude Code chat and send a prompt that fits one of your skills. The skill text is added before Claude answers.",
};

/** Coloured status text led by a small square in the same colour. */
function Status({ tone, children }: { tone: Tone; children: string }) {
  return (
    <span className={`inline-flex items-center gap-1.5 ${statusText} ${toneText[tone]}`}>
      <span aria-hidden className="size-1.5 shrink-0 bg-current" />
      {children}
    </span>
  );
}

function HarnessTile({ h, size }: { h: HarnessAutoView; size: "row" | "chip" }) {
  const mark = harnessMark(h.id, h.displayName);
  const box = size === "row" ? "size-9" : "size-5";
  const logo = size === "row" ? "size-5" : "size-3";
  return (
    <span aria-hidden className={`flex shrink-0 items-center justify-center ${box} ${toneFill[mark.tone]}`}>
      <Mark id={h.id} symbol={mark.symbol} className={logo} />
    </span>
  );
}

/** The harnesses a prompt can be tried against, as one control. The ink block slides to the chosen one. */
function HarnessSwitch({ harnesses, value, onChange }: { harnesses: HarnessAutoView[]; value: string | undefined; onChange: (id: string) => void }) {
  const at = Math.max(0, harnesses.findIndex((h) => h.id === value));
  return (
    <fieldset className="w-fit min-w-0">
      <legend className="sr-only">Harness to test</legend>
      <div className="relative grid border border-rule bg-raised" style={{ gridTemplateColumns: `repeat(${harnesses.length}, minmax(0, 1fr))` }}>
        <span
          aria-hidden
          style={{ width: `${100 / harnesses.length}%`, transform: `translateX(${at * 100}%)` }}
          className="absolute inset-y-0 left-0 bg-ink transition-transform duration-200 ease-[var(--ease-settle)]"
        />
        {harnesses.map((h) => (
          <label
            key={h.id}
            className="relative flex h-9 cursor-pointer items-center justify-center gap-2 px-3.5 whitespace-nowrap transition-colors duration-200 has-checked:text-raised has-focus-visible:outline-2 has-focus-visible:outline-offset-2 has-focus-visible:outline-ink [&:not(:has(:checked))]:hover:bg-ground"
          >
            <input type="radio" name="auto-test-harness" value={h.id} checked={h.id === value} onChange={() => onChange(h.id)} className="sr-only" />
            <HarnessTile h={h} size="chip" />
            {h.displayName}
          </label>
        ))}
      </div>
    </fieldset>
  );
}

export function AutoPanel({ skills }: Props) {
  const [view, setView] = useState<AutoView | undefined>();
  const [triggers, setTriggers] = useState<TriggerFile | undefined>();
  const [error, setError] = useState<string | undefined>();
  const [busyId, setBusyId] = useState<string | undefined>();

  const [testHarness, setTestHarness] = useState("claude-code");
  const [prompt, setPrompt] = useState("");
  const [testing, setTesting] = useState(false);
  const [results, setResults] = useState<TestMatch[] | undefined>();
  const [runs, setRuns] = useState(0);

  const [filter, setFilter] = useState("");
  const [editing, setEditing] = useState<string | undefined>();
  const [keywords, setKeywords] = useState("");
  const [regex, setRegex] = useState("");
  const [globs, setGlobs] = useState("");
  const [muted, setMuted] = useState(false);
  const [saving, setSaving] = useState(false);
  const [ruleError, setRuleError] = useState<string | undefined>();

  const names = useMemo(() => uniqueSkillNames(skills), [skills]);
  const shown = useMemo(() => filterNames(names, filter), [names, filter]);
  const ruled = useMemo(() => names.filter((n) => hasRules(triggers?.skills[n.toLowerCase()])).length, [names, triggers]);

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
      setRuns((n) => n + 1);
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

  return (
    <div>
      {error && (
        <Problem title="Could not continue" onDismiss={() => setError(undefined)} className="mb-6 px-4">
          {error}
        </Problem>
      )}

      <section className={section}>
        <h2 className={heading}>Auto-trigger by harness</h2>
        <p className="mt-1 max-w-[72ch] text-dim">Ferrule adds a matching skill to the prompt before the harness answers. Harnesses without a hook pick skills from their descriptions.</p>
        {!view && !error && <p className="mt-3 text-dim">Checking harnesses…</p>}
        <ul className="mt-4 border-t border-rule">
          {view?.harnesses
            .filter((h) => h.id !== "agents")
            .map((h) => {
              const status = statusFor(h);
              const action = actionFor(h);
              const howTo = h.enabled ? HOW_TO_SEE[h.id] : undefined;
              return (
                <li key={h.id} className="grid grid-cols-[auto_minmax(0,1fr)_auto] items-start gap-x-4 border-b border-rule py-4 last:border-b-0">
                  <HarnessTile h={h} size="row" />
                  <div className="min-w-0">
                    <p className="flex flex-wrap items-center gap-x-3 gap-y-1">
                      <span className={label}>{h.displayName}</span>
                      <Status tone={status.tone}>
                        {status.label}
                      </Status>
                    </p>
                    <p className="mt-0.5 max-w-[72ch] text-dim">{h.explain}</p>
                    {h.blocker && !h.enabled && <p className="mt-1 break-words text-problem">{h.blocker}</p>}
                    {h.error && <p className="mt-1 break-words text-problem">{h.error}</p>}
                    {howTo && <p className="mt-2 max-w-[72ch] text-[12px] text-dim motion-safe:animate-enter">{howTo}</p>}
                  </div>
                  {action ? (
                    <button
                      type="button"
                      disabled={busyId !== undefined}
                      onClick={() => void toggle(h.id, action.on)}
                      aria-label={`${action.label} auto-trigger for ${h.displayName}`}
                      className={`${action.on ? btnPrimary : btn} min-w-24`}
                    >
                      {busyId === h.id ? "Working" : action.label}
                    </button>
                  ) : (
                    <span />
                  )}
                </li>
              );
            })}
        </ul>
      </section>

      <section className={section}>
        <label htmlFor="auto-test" className={heading}>
          Try a prompt
        </label>
        <p className="mt-1 text-dim">See what {testName} would load or suggest for it, with the rules saved below. Nothing is sent anywhere.</p>
        {switchable.length > 1 && (
          <div className="mt-3">
            <HarnessSwitch
              harnesses={switchable}
              value={testTarget?.id}
              onChange={(id) => {
                setTestHarness(id);
                setResults(undefined);
              }}
            />
          </div>
        )}
        <div className="mt-3 flex">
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
            className={`${field} relative focus-visible:z-10`}
          />
          <button type="button" disabled={!prompt.trim() || testing} onClick={() => void runTest()} className={`${btnPrimary} -ml-px min-w-20`}>
            {testing ? "Testing" : "Test"}
          </button>
        </div>
        {results && (
          <div key={runs} role="status" className="mt-4 motion-safe:animate-fade">
            {results.length === 0 ? (
              <p className="text-dim">Nothing would fire. {testName} would use its own matching.</p>
            ) : (
              <>
                <p className="text-[12px] text-dim">{resultTally(results)}</p>
                <ul className="mt-2 border-t border-rule">
                  {results.map((r, i) => (
                    <li
                      key={r.name}
                      style={{ animationDelay: `${i * 40}ms` }}
                      className="grid grid-cols-[96px_minmax(0,220px)_minmax(0,1fr)] items-baseline gap-x-4 border-b border-rule py-2.5 last:border-b-0 motion-safe:animate-enter"
                    >
                      <Status tone={r.action === "load" ? "on" : "off"}>{r.action === "load" ? "Loads" : "Suggests"}</Status>
                      <span className="truncate font-medium">{r.name}</span>
                      <span className="text-dim">{r.reason}</span>
                    </li>
                  ))}
                </ul>
              </>
            )}
          </div>
        )}
      </section>

      <SharpenPanel triggers={triggers} />

      <section className={section}>
        <div className="flex flex-wrap items-end justify-between gap-x-6 gap-y-3">
          <div className="min-w-0">
            <h2 className={heading}>Rules per skill</h2>
            <p className="mt-1 max-w-[72ch] text-dim">
              With no rules, a skill is matched on its name and description. Add keywords, patterns or file patterns to say exactly when it should load. Rules are kept in Ferrule&apos;s own
              folder, never in the skill.
            </p>
          </div>
          {names.length > 0 && (
            <div className="w-56">
              <label htmlFor="rule-filter" className="sr-only">
                Filter skills
              </label>
              <input id="rule-filter" type="search" value={filter} onChange={(e) => setFilter(e.target.value)} placeholder="Filter skills" className={field} />
            </div>
          )}
        </div>
        {names.length === 0 && <p className="mt-3 text-dim">No skills found yet.</p>}
        {names.length > 0 && (
          <p className="mt-3 text-[12px] text-dim">
            {filter.trim() ? `Showing ${shown.length} of ${names.length}. ` : ""}
            {ruled} of {names.length} skill{names.length === 1 ? " has" : "s have"} rules.
          </p>
        )}
        {names.length > 0 && shown.length === 0 && <p className="mt-3 text-dim">No skill names match.</p>}
        <ul className="mt-2 border-t border-rule">
          {shown.map((name, i) => {
            const open = editing === name;
            const saved = triggers?.skills[name.toLowerCase()];
            const set = hasRules(saved);
            return (
              <li key={name} className={`border-b border-rule transition-colors duration-150 ${open ? "bg-raised" : "hover:bg-raised/60"}`}>
                <button
                  type="button"
                  disabled={saving || !triggers}
                  aria-expanded={open}
                  aria-controls={open ? `rules-${i}` : undefined}
                  onClick={() => (open ? setEditing(undefined) : startEdit(name))}
                  className="group flex min-h-11 w-full items-center gap-3 px-3 py-2 text-left disabled:cursor-not-allowed"
                >
                  <span aria-hidden className={`size-1.5 shrink-0 ${set ? "bg-ink" : ""}`} />
                  <span className="flex min-w-0 flex-1 items-baseline gap-3">
                    <span className="truncate font-medium">{name}</span>
                    {set && <span className="truncate text-[12px] text-dim">{rulesSummary(saved)}</span>}
                  </span>
                  <Chevron />
                </button>
                {open && (
                  <div id={`rules-${i}`} className="space-y-4 px-3 pt-1 pb-4 pl-7.5 motion-safe:animate-enter">
                    <div>
                      <label htmlFor={`kw-${i}`} className={label}>
                        Keywords
                      </label>
                      <textarea id={`kw-${i}`} rows={2} value={keywords} onChange={(e) => setKeywords(e.target.value)} placeholder="pdf, acrobat" className={`${area} mt-1`} />
                    </div>
                    <div className="grid gap-4 md:grid-cols-2">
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
                    </div>
                    <label className="flex w-fit cursor-pointer items-center gap-2">
                      <input type="checkbox" checked={muted} onChange={(e) => setMuted(e.target.checked)} className="size-4 accent-ink" />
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
    </div>
  );
}
