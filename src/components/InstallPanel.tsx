import { useEffect, useMemo, useRef, useState } from "react";
import { harnessMark } from "../lib/chart";
import {
  browseArchive,
  browseFolder,
  defaultTargets,
  filterPreview,
  folderNameProblem,
  installSkill,
  installSummary,
  looksLikeLink,
  previewInstall,
  suggestFolder,
  type InstallSummary,
} from "../lib/install";
import { errorText } from "../lib/manage";
import type { HarnessInfo, Preview, PreviewSkill } from "../lib/types";
import { btn, btnPrimary, field, fieldMono, heading, link, section } from "../ui";
import { Problem } from "./Notice";
import { Mark, toneFill } from "./Tile";

interface Props {
  harnesses: HarnessInfo[];
  /** Told when an install starts and stops, so the header's Back can wait for it. */
  onBusyChange: (busy: boolean) => void;
  /** A skill was installed, so the library should rescan. */
  onInstalled: () => void;
}

/** More skills than this in one source and the list gets a filter. */
const FILTER_FROM = 6;

const statusLabel = (s: PreviewSkill["status"]) =>
  s === "installed" ? "Already installed" : s === "conflict" ? "Name taken" : undefined;

function Check({ className = "" }: { className?: string }) {
  return (
    <svg aria-hidden viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="2" className={`size-3 ${className}`}>
      <path d="m3.5 8.5 3 3 6-7" />
    </svg>
  );
}

export function InstallPanel({ harnesses, onBusyChange, onInstalled }: Props) {
  const [input, setInput] = useState("");
  const [looking, setLooking] = useState(false);
  const [preview, setPreview] = useState<Preview | undefined>();
  const [error, setError] = useState<string | undefined>();
  const [picked, setPicked] = useState(0);
  const [query, setQuery] = useState("");
  const [folder, setFolder] = useState("");
  const [targets, setTargets] = useState<string[]>([]);
  const [installing, setInstalling] = useState(false);
  const [summary, setSummary] = useState<InstallSummary | undefined>();
  const inputRef = useRef<HTMLInputElement>(null);

  const choices = useMemo(() => harnesses.filter((h) => h.skillsDir !== null), [harnesses]);
  const shown = useMemo(() => (preview ? filterPreview(preview.skills, query) : []), [preview, query]);
  const skill = preview?.skills[picked];
  const renaming = skill?.status === "conflict";
  const folderProblem = renaming ? folderNameProblem(folder) : undefined;
  const busy = looking || installing;

  useEffect(() => {
    onBusyChange(installing);
  }, [installing, onBusyChange]);
  const canInstall = !!skill && targets.length > 0 && !folderProblem && !busy && !summary;

  const choose = (s: PreviewSkill | undefined) => setFolder(s ? suggestFolder(s.folder, s.status) : "");

  const lookUp = async (value = input) => {
    setLooking(true);
    setError(undefined);
    setPreview(undefined);
    setSummary(undefined);
    setQuery("");
    try {
      const p = await previewInstall(value.trim());
      setPreview(p);
      setPicked(0);
      choose(p.skills[0]);
      setTargets(defaultTargets(harnesses));
    } catch (e) {
      setError(errorText(e));
    } finally {
      setLooking(false);
    }
  };

  const install = async () => {
    if (!skill) return;
    setInstalling(true);
    setError(undefined);
    try {
      const result = await installSkill({
        input: input.trim(),
        subpath: skill.subpath || undefined,
        folderName: renaming ? folder : undefined,
        harnessIds: targets,
      });
      setSummary(installSummary(result, harnesses));
      onInstalled();
    } catch (e) {
      setError(errorText(e));
    } finally {
      setInstalling(false);
    }
  };

  const browse = async (pick: () => Promise<string | undefined>) => {
    try {
      const path = await pick();
      if (path === undefined) return;
      setInput(path);
      await lookUp(path);
    } catch (e) {
      setError(errorText(e));
    }
  };

  const edit = (value: string) => {
    setInput(value);
    setPreview(undefined);
    setSummary(undefined);
    setError(undefined);
  };

  const startOver = () => {
    edit("");
    inputRef.current?.focus();
  };

  const toggleTarget = (id: string) =>
    setTargets((cur) => (cur.includes(id) ? cur.filter((t) => t !== id) : [...cur, id]));

  const targetNames = choices.filter((h) => targets.includes(h.id)).map((h) => h.displayName);

  return (
    <div>
      <section className={section}>
        <label htmlFor="install-link" className={heading}>
          GitHub link, folder or archive
        </label>
        <p className="mt-1 max-w-[72ch] text-dim">
          A GitHub repo or owner/repo@skill, a skill folder, or a .zip or .skill file. Ferrule lists the skills it finds and installs only what you pick.
        </p>
        <div className="mt-3 flex">
          <input
            ref={inputRef}
            id="install-link"
            value={input}
            placeholder="https://github.com/owner/repo or C:\path\to\skill"
            onChange={(e) => edit(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter" && looksLikeLink(input) && !busy) void lookUp();
            }}
            spellCheck={false}
            disabled={installing}
            className={`${fieldMono} relative focus-visible:z-10`}
          />
          <button type="button" disabled={!looksLikeLink(input) || busy} onClick={() => void lookUp()} className={`${btnPrimary} -ml-px min-w-28`}>
            {looking ? "Looking up" : "Look up"}
          </button>
        </div>
        <p className="mt-2.5 flex flex-wrap items-baseline gap-x-3 gap-y-1 text-dim">
          <span>Or browse this PC for</span>
          <button type="button" disabled={busy} onClick={() => void browse(browseFolder)} className={link}>
            a folder
          </button>
          <button type="button" disabled={busy} onClick={() => void browse(browseArchive)} className={link}>
            a .zip or .skill file
          </button>
        </p>
        {looking && (
          <p role="status" className="mt-4 flex items-center gap-2 text-dim motion-safe:animate-fade">
            <span aria-hidden className="size-1.5 bg-ink" />
            Reading the source and listing its skills…
          </p>
        )}
      </section>

      {error && (
        <Problem title="Could not continue" onDismiss={() => setError(undefined)} className="mb-6 px-4">
          {error}
        </Problem>
      )}

      {summary && (
        <div role="status" className={`mb-6 border px-4 py-4 motion-safe:animate-enter ${summary.ok ? "border-rule bg-raised" : "border-problem bg-problem-soft"}`}>
          <div className="flex items-start gap-3">
            <span aria-hidden className={`mt-0.5 flex size-5 shrink-0 items-center justify-center text-raised ${summary.ok ? "bg-ink" : "bg-problem"}`}>
              {summary.ok ? <Check /> : <span className="text-[12px] font-semibold leading-none">!</span>}
            </span>
            <div className="min-w-0">
              <p className="font-medium">{summary.text}</p>
              {summary.problems.length > 0 && (
                <ul className="mt-1 space-y-0.5 text-ink">
                  {summary.problems.map((p) => (
                    <li key={p}>Could not turn it on in {p}</li>
                  ))}
                </ul>
              )}
              <button type="button" onClick={startOver} className={`${btn} mt-4`}>
                Install another
              </button>
            </div>
          </div>
        </div>
      )}

      {preview && !summary && (
        <div className="motion-safe:animate-enter">
          <fieldset className={section}>
            <legend className="sr-only">Skill to install</legend>
            <div className="flex flex-wrap items-end justify-between gap-x-6 gap-y-3">
              <h2 className={`${heading} min-w-0 break-words`}>
                {preview.skills.length === 1 ? "Found in" : `${preview.skills.length} skills in`} <span className="font-mono text-[14px]">{preview.source}</span>
              </h2>
              {preview.skills.length > FILTER_FROM && (
                <div className="w-56">
                  <label htmlFor="install-filter" className="sr-only">
                    Filter skills
                  </label>
                  <input id="install-filter" type="search" value={query} onChange={(e) => setQuery(e.target.value)} placeholder="Filter skills" className={field} />
                </div>
              )}
            </div>
            {query.trim() && (
              <p className="mt-2 text-[12px] text-dim">
                Showing {shown.length} of {preview.skills.length}
                {skill && !shown.some((x) => x.index === picked) ? `. ${skill.name} is still picked.` : ""}
              </p>
            )}
            <ul className="mt-3 border-t border-rule">
              {shown.map(({ skill: s, index: i }) => {
                const tag = statusLabel(s.status);
                return (
                  <li key={s.subpath || "root"} className="border-b border-rule last:border-b-0">
                    <label className="group flex cursor-pointer items-start gap-3 px-3 py-3 transition-colors duration-150 hover:bg-raised/60 has-checked:bg-raised has-focus-visible:outline-2 has-focus-visible:-outline-offset-2 has-focus-visible:outline-ink">
                      <input
                        type="radio"
                        name="skill"
                        checked={picked === i}
                        onChange={() => {
                          setPicked(i);
                          choose(s);
                        }}
                        className="sr-only"
                      />
                      <span
                        aria-hidden
                        className="mt-0.5 flex size-4 shrink-0 items-center justify-center rounded-full border border-rule-strong bg-raised transition-colors duration-150 group-hover:border-ink group-has-checked:border-ink"
                      >
                        <span className="size-2 scale-0 rounded-full bg-ink transition-transform duration-200 ease-[var(--ease-settle)] group-has-checked:scale-100" />
                      </span>
                      <span className="min-w-0 flex-1">
                        <span className="flex flex-wrap items-baseline gap-x-3">
                          <span className="truncate font-medium">{s.name}</span>
                          {tag && (
                            <span className={`inline-flex items-center gap-1.5 self-center text-[12px] font-medium ${s.status === "conflict" ? "text-problem" : "text-dim"}`}>
                              <span aria-hidden className="size-1.5 bg-current" />
                              {tag}
                            </span>
                          )}
                        </span>
                        <span className="mt-0.5 block text-dim">{s.description || "No description"}</span>
                        {s.subpath && <span className="mt-1 block font-mono text-[12px] text-dim">{s.subpath}</span>}
                      </span>
                    </label>
                  </li>
                );
              })}
            </ul>
            {shown.length === 0 && <p className="mt-3 text-dim">No skills match.</p>}
          </fieldset>

          {renaming && (
            <section key={picked} className={`${section} motion-safe:animate-enter`}>
              <label htmlFor="install-folder" className={heading}>
                Folder name
              </label>
              <p className="mt-1 text-dim">The shared folder already has a different skill called {skill?.folder}. Pick another name for this one.</p>
              <input
                id="install-folder"
                value={folder}
                onChange={(e) => setFolder(e.target.value)}
                aria-invalid={folderProblem ? true : undefined}
                aria-describedby={folderProblem ? "install-folder-error" : undefined}
                spellCheck={false}
                className={`${fieldMono} mt-3 max-w-md`}
              />
              {folderProblem && (
                <p id="install-folder-error" className="mt-1 text-problem">
                  {folderProblem}
                </p>
              )}
            </section>
          )}

          <fieldset className={section}>
            <legend className={`${heading} float-left w-full`}>Turn on in</legend>
            <ul className="clear-both grid grid-cols-[repeat(auto-fill,minmax(190px,1fr))] gap-2 pt-3">
              {choices.map((h) => {
                const on = targets.includes(h.id);
                const mark = harnessMark(h.id, h.displayName);
                return (
                  <li key={h.id}>
                    <label
                      className={`flex h-full cursor-pointer items-center gap-3 border px-3 py-2.5 transition-[background-color,border-color] duration-150 has-focus-visible:outline-2 has-focus-visible:outline-offset-2 has-focus-visible:outline-ink ${
                        on ? "border-ink bg-raised" : "border-rule hover:border-rule-strong hover:bg-raised/60"
                      }`}
                    >
                      <input type="checkbox" checked={on} onChange={() => toggleTarget(h.id)} className="sr-only" />
                      <span aria-hidden className={`flex size-7 shrink-0 items-center justify-center transition-colors duration-200 ${on ? toneFill[mark.tone] : "bg-ground text-rule-strong"}`}>
                        <Mark id={h.id} symbol={mark.symbol} className="size-4" />
                      </span>
                      <span className="min-w-0 flex-1">
                        <span className="block truncate font-medium">{h.displayName}</span>
                        {!h.detected && <span className="block text-[12px] text-dim">Not found on this PC</span>}
                      </span>
                      <span aria-hidden className={`flex size-4 shrink-0 items-center justify-center border transition-colors duration-150 ${on ? "border-ink bg-ink text-raised" : "border-rule-strong bg-raised text-transparent"}`}>
                        <Check />
                      </span>
                    </label>
                  </li>
                );
              })}
            </ul>
          </fieldset>

          <div className="sticky bottom-0 z-10 -mx-8 flex items-center gap-4 border-t border-rule bg-ground px-8 py-3">
            <button type="button" disabled={!canInstall} onClick={() => void install()} className={`${btnPrimary} min-w-24`}>
              {installing ? "Installing" : "Install"}
            </button>
            <span role="status" className="min-w-0 truncate text-dim">
              {targets.length === 0 ? (
                <span className="text-problem">Pick at least one harness, or the skill would not show up anywhere</span>
              ) : folderProblem ? (
                <span className="text-problem">Pick another folder name to install</span>
              ) : skill ? (
                <>
                  <span className="font-medium text-ink">{skill.name}</span> into {targetNames.join(", ")}
                </>
              ) : (
                ""
              )}
            </span>
          </div>
        </div>
      )}
    </div>
  );
}
