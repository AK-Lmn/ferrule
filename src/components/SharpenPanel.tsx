import { useEffect, useState } from "react";
import { errorText } from "../lib/manage";
import { appliedSummary, applySharpen, canPreview, canUndo, listSharpen, previewSharpen, revertSharpen, sharedNote, sharpenStatus } from "../lib/sharpen";
import type { Tone } from "../lib/auto";
import type { SharpenItem, SharpenPreview, TriggerFile } from "../lib/types";

const buttonClass =
  "border px-4 py-1.5 font-mono text-[11px] uppercase tracking-[0.1em] focus-visible:outline-1 focus-visible:outline-text disabled:cursor-not-allowed disabled:opacity-40";
const labelClass = "font-mono text-[11px] uppercase tracking-[0.1em] text-dim";
const toneClass: Record<Tone, string> = {
  on: "border-text bg-text text-ink",
  off: "border-line text-dim",
  warn: "border-signal text-signal",
  blocked: "border-signal text-signal",
  native: "border-line text-dim",
};

const LEAD = "Use when the user mentions: ";

/** The description with the sentence Ferrule adds in bold, so the change is easy to see. */
function Proposed({ text }: { text: string }) {
  const at = text.lastIndexOf(LEAD);
  if (at < 0) return <>{text}</>;
  return (
    <>
      {text.slice(0, at)}
      <strong className="font-semibold">{text.slice(at)}</strong>
    </>
  );
}

interface Props {
  /** The saved rules. The list is read again when they change. */
  triggers: TriggerFile | undefined;
}

export function SharpenPanel({ triggers }: Props) {
  const [items, setItems] = useState<SharpenItem[] | undefined>();
  const [error, setError] = useState<string | undefined>();
  const [open, setOpen] = useState<string | undefined>();
  const [preview, setPreview] = useState<SharpenPreview | undefined>();
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState<string | undefined>();

  const reload = async () => {
    try {
      setItems(await listSharpen());
    } catch (e) {
      setError(errorText(e));
    }
  };

  useEffect(() => {
    setOpen(undefined);
    setPreview(undefined);
    void reload();
  }, [triggers]);

  const run = async (work: () => Promise<void>) => {
    setBusy(true);
    setError(undefined);
    try {
      await work();
    } catch (e) {
      setError(errorText(e));
    } finally {
      setBusy(false);
    }
  };

  const show = (item: SharpenItem) =>
    run(async () => {
      setMessage(undefined);
      setPreview(undefined);
      setOpen(item.id);
      setPreview(await previewSharpen(item.id));
    });

  const write = (item: SharpenItem) =>
    run(async () => {
      if (!preview) return;
      const done = await applySharpen(item.id, preview.baseHash);
      setMessage(`${item.name}: ${appliedSummary(done)}`);
      setOpen(undefined);
      setPreview(undefined);
      await reload();
    });

  const undo = (item: SharpenItem) =>
    run(async () => {
      setMessage(undefined);
      const done = await revertSharpen(item.id);
      setMessage(`${item.name}: original description put back. ${appliedSummary(done)}`);
      setOpen(undefined);
      setPreview(undefined);
      await reload();
    });

  return (
    <section className="border border-line bg-panel">
      <h2 className="border-b border-line px-4 py-2 font-mono text-[11px] uppercase tracking-[0.1em]">Sharpen descriptions</h2>
      <p className="border-b border-line px-4 py-2 text-dim">
        Codex, Antigravity and Paseo (which reads the shared .agents folder) have no prompt hook Ferrule can use. They pick a skill by matching your prompt against its description. This adds the
        keywords you saved for a skill to the end of its description. You see the change first, a backup is saved before anything is written, and Undo puts the old description back.
      </p>
      {error && (
        <p role="alert" className="break-words border-b border-line px-4 py-2 text-signal">
          {error}
        </p>
      )}
      {message && (
        <p role="status" className="break-words border-b border-line px-4 py-2">
          {message}
        </p>
      )}
      {!items && !error && <p className="p-4 text-dim">Looking at your skills…</p>}
      {items?.length === 0 && <p className="p-4 text-dim">No skills here are matched by description. Nothing to sharpen.</p>}
      <ul>
        {items?.map((item) => {
          const status = sharpenStatus(item);
          const isOpen = open === item.id;
          const shared = sharedNote(item);
          return (
            <li key={item.id} className="border-b border-line last:border-b-0">
              <div className="flex items-center justify-between gap-4 px-4 py-2">
                <div className="min-w-0">
                  <span className="truncate font-medium">{item.name}</span>
                  <span className={`ml-3 border px-1.5 font-mono text-[10px] uppercase tracking-[0.1em] ${toneClass[status.tone]}`}>{status.label}</span>
                  <span className="ml-3 text-dim">{item.matchedBy.join(", ")}</span>
                </div>
                {!isOpen && (
                  <div className="flex shrink-0 gap-2">
                    {canUndo(item) && (
                      <button type="button" disabled={busy} onClick={() => void undo(item)} aria-label={`Undo sharpening for ${item.name}`} className={`${buttonClass} border-line hover:bg-panel-2`}>
                        Undo
                      </button>
                    )}
                    <button
                      type="button"
                      disabled={busy || !canPreview(item)}
                      onClick={() => void show(item)}
                      aria-label={`Preview sharpening for ${item.name}`}
                      className={`${buttonClass} border-line hover:bg-panel-2`}
                    >
                      Preview
                    </button>
                  </div>
                )}
              </div>
              {isOpen && (
                <div className="space-y-3 border-t border-line bg-panel-2 px-4 py-3">
                  {!preview && <p className="text-dim">Reading the skill…</p>}
                  {preview && (
                    <>
                      <div>
                        <p className={labelClass}>Now</p>
                        <p className="mt-1 whitespace-pre-wrap break-words">{preview.current || <span className="text-dim">No description</span>}</p>
                      </div>
                      {preview.changed ? (
                        <>
                          <div>
                            <p className={labelClass}>After</p>
                            <p className="mt-1 whitespace-pre-wrap break-words">
                              <Proposed text={preview.proposed} />
                            </p>
                          </div>
                          {preview.keywordsDropped.length > 0 && (
                            <p className="text-signal">Left out, because the description would pass 1024 characters: {preview.keywordsDropped.join(", ")}.</p>
                          )}
                          {preview.note && <p className="text-dim">{preview.note}</p>}
                          {shared && <p className="text-signal">{shared}</p>}
                          <p className="text-dim">Only the description line of SKILL.md changes. Ferrule saves the file as it is now before writing.</p>
                        </>
                      ) : (
                        <p className="text-dim">{preview.reason ?? "Nothing would change."}</p>
                      )}
                    </>
                  )}
                  <div className="flex gap-2">
                    {preview?.changed && (
                      <button type="button" disabled={busy} onClick={() => void write(item)} className={`${buttonClass} border-text bg-text text-ink`}>
                        {busy ? "Writing" : "Save backup and write"}
                      </button>
                    )}
                    <button
                      type="button"
                      disabled={busy}
                      onClick={() => {
                        setOpen(undefined);
                        setPreview(undefined);
                      }}
                      className={`${buttonClass} border-line hover:bg-panel-2`}
                    >
                      {preview?.changed ? "Cancel" : "Close"}
                    </button>
                  </div>
                </div>
              )}
            </li>
          );
        })}
      </ul>
    </section>
  );
}
