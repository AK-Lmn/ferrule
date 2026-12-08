import { useMemo, useState } from "react";
import {
  browseArchive,
  browseFolder,
  defaultTargets,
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
import { btn, btnPrimary, fieldMono, heading, label, section } from "../ui";
import { Problem } from "./Notice";

interface Props {
  harnesses: HarnessInfo[];
  /** Leave the screen. */
  onClose: () => void;
  /** A skill was installed, so the library should rescan. */
  onInstalled: () => void;
}

const statusLabel = (s: PreviewSkill["status"]) =>
  s === "installed" ? "Already installed" : s === "conflict" ? "Name taken" : undefined;

export function InstallPanel({ harnesses, onClose, onInstalled }: Props) {
  const [input, setInput] = useState("");
  const [looking, setLooking] = useState(false);
  const [preview, setPreview] = useState<Preview | undefined>();
  const [error, setError] = useState<string | undefined>();
  const [picked, setPicked] = useState(0);
  const [folder, setFolder] = useState("");
  const [targets, setTargets] = useState<string[]>([]);
  const [installing, setInstalling] = useState(false);
  const [summary, setSummary] = useState<InstallSummary | undefined>();

  const choices = useMemo(() => harnesses.filter((h) => h.skillsDir !== null), [harnesses]);
  const skill = preview?.skills[picked];
  const renaming = skill?.status === "conflict";
  const folderProblem = renaming ? folderNameProblem(folder) : undefined;
  const busy = looking || installing;
  const canInstall = !!skill && targets.length > 0 && !folderProblem && !busy && !summary;

  const choose = (s: PreviewSkill | undefined) => setFolder(s ? suggestFolder(s.folder, s.status) : "");

  const lookUp = async (value = input) => {
    setLooking(true);
    setError(undefined);
    setPreview(undefined);
    setSummary(undefined);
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

  const toggleTarget = (id: string) =>
    setTargets((cur) => (cur.includes(id) ? cur.filter((t) => t !== id) : [...cur, id]));

  return (
    <div>
      <section className={section}>
        <label htmlFor="install-link" className={heading}>
          GitHub link, folder or archive
        </label>
        <p className="mt-1 text-dim">
          A GitHub repo or owner/repo@skill, a skill folder, or a .zip or .skill file. Ferrule lists the skills it finds and installs only what you pick.
        </p>
        <div className="mt-3 flex gap-2">
          <input
            id="install-link"
            value={input}
            placeholder="https://github.com/owner/repo or C:\path\to\skill"
            onChange={(e) => edit(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter" && looksLikeLink(input) && !busy) void lookUp();
            }}
            spellCheck={false}
            disabled={installing}
            className={fieldMono}
          />
          <button type="button" disabled={!looksLikeLink(input) || busy} onClick={() => void lookUp()} className={btnPrimary}>
            {looking ? "Looking up" : "Look up"}
          </button>
        </div>
        <div className="mt-2 flex gap-2">
          <button type="button" disabled={busy} onClick={() => void browse(browseFolder)} className={btn}>
            Browse folder
          </button>
          <button type="button" disabled={busy} onClick={() => void browse(browseArchive)} className={btn}>
            Browse zip or .skill
          </button>
        </div>
      </section>

      {error && (
        <Problem title="Could not continue" className="mb-6 px-4">
          {error}
        </Problem>
      )}

      {preview && !summary && (
        <>
          <fieldset className={section}>
            <legend className="sr-only">Skill to install</legend>
            <h2 className={heading}>
              {preview.skills.length === 1 ? "Found in" : `${preview.skills.length} skills in`} {preview.source}
            </h2>
            <ul className="mt-3 border-t border-rule">
              {preview.skills.map((s, i) => (
                <li key={s.subpath || "root"} className="border-b border-rule">
                  <label className={`flex cursor-pointer items-start gap-3 px-3 py-3 hover:bg-raised ${picked === i ? "bg-raised" : ""}`}>
                    <input
                      type="radio"
                      name="skill"
                      checked={picked === i}
                      onChange={() => {
                        setPicked(i);
                        choose(s);
                      }}
                      className="mt-1"
                    />
                    <span className="min-w-0">
                      <span className="flex items-baseline gap-3">
                        <span className="truncate font-semibold">{s.name}</span>
                        {statusLabel(s.status) && (
                          <span className={`text-[12px] font-semibold ${s.status === "conflict" ? "text-problem" : "text-dim"}`}>{statusLabel(s.status)}</span>
                        )}
                      </span>
                      <span className="mt-0.5 block text-dim">{s.description || "No description"}</span>
                      {s.subpath && <span className="mt-0.5 block font-mono text-[12px] text-dim">{s.subpath}</span>}
                    </span>
                  </label>
                </li>
              ))}
            </ul>
          </fieldset>

          {renaming && (
            <section className={section}>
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
                className={`${fieldMono} mt-3`}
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
            <ul className="clear-both flex flex-wrap gap-x-6 gap-y-2 pt-3">
              {choices.map((h) => (
                <li key={h.id}>
                  <label className="flex cursor-pointer items-center gap-2">
                    <input type="checkbox" checked={targets.includes(h.id)} onChange={() => toggleTarget(h.id)} />
                    <span className={label}>{h.displayName}</span>
                    {!h.detected && <span className="text-dim">not found</span>}
                  </label>
                </li>
              ))}
            </ul>
            {targets.length === 0 && <p className="mt-2 text-problem">Pick at least one, or the skill would not show up anywhere.</p>}
          </fieldset>
        </>
      )}

      {summary && (
        <div role="status" className={`mb-6 px-4 py-3 ${summary.ok ? "bg-raised" : "bg-problem-soft"}`}>
          <p className="font-semibold">{summary.text}</p>
          {summary.problems.length > 0 && (
            <ul className="mt-1 space-y-0.5 text-ink">
              {summary.problems.map((p) => (
                <li key={p}>Could not turn it on in {p}</li>
              ))}
            </ul>
          )}
        </div>
      )}

      <div className="flex items-center gap-3 border-t border-rule pt-6">
        {!summary && preview && (
          <button type="button" disabled={!canInstall} onClick={() => void install()} className={btnPrimary}>
            {installing ? "Installing" : "Install"}
          </button>
        )}
        <button type="button" disabled={installing} onClick={onClose} className={btn}>
          {summary ? "Done" : "Back"}
        </button>
      </div>
    </div>
  );
}