import { useEffect, useState } from "react";
import { errorText } from "../lib/manage";
import { appliedSummary, applySharpen, canPreview, canUndo, listSharpen, previewSharpen, revertSharpen, sharedNote, sharpenStatus } from "../lib/sharpen";
import type { SharpenItem, SharpenPreview, TriggerFile } from "../lib/types";
import { btn, btnPrimary, heading, label, section, status as statusText, toneText } from "../ui";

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
    <section className={section}>
      <h2 className={heading}>Sharpen descriptions</h2>
      <p className="mt-1 max-w-[72ch] text-dim">
        Codex, Antigravity and Paseo (which reads the shared .agents folder) have no prompt hook Ferrule can use. They pick a skill by matching your prompt against its description. This adds the
        keywords you saved for a skill to the end of its description. You see the change first, a backup is saved before anything is written, and Undo puts the old description back.
      </p>
      {error && (
        <p role="alert" className="mt-3 break-words text-problem">
          {error}
        </p>
      )}
      {message && (
        <p role="status" className="mt-3 break-words font-medium motion-safe:animate-enter">
          {message}
        </p>
      )}
      {!items && !error && <p className="mt-3 text-dim">Looking at your skills…</p>}
      {items?.length === 0 && <p className="mt-3 text-dim">No skills here are matched by description. Nothing to sharpen.</p>}
      {items && items.length > 0 && (
        <ul className="mt-3 border-t border-rule">
          {items.map((item) => {
            const status = sharpenStatus(item);
            const isOpen = open === item.id;
            const shared = sharedNote(item);
            return (
              <li key={item.id} className={`border-b border-rule transition-colors last:border-b-0 duration-150 ${isOpen ? "bg-raised" : "hover:bg-raised/60"}`}>
                <div className="flex min-h-12 items-center justify-between gap-4 px-3 py-1.5">
                  <div className="flex min-w-0 items-baseline gap-3">
                    <span className="truncate font-medium">{item.name}</span>
                    <span className={`inline-flex shrink-0 items-center gap-1.5 self-center ${statusText} ${toneText[status.tone]}`}>
                      <span aria-hidden className="size-1.5 bg-current" />
                      {status.label}
                    </span>
                    <span className="truncate text-[12px] text-dim">{item.matchedBy.join(", ")}</span>
                  </div>
                  {!isOpen && (
                    <div className="flex shrink-0 gap-2">
                      {canUndo(item) && (
                        <button type="button" disabled={busy} onClick={() => void undo(item)} aria-label={`Undo sharpening for ${item.name}`} className={`${btn} h-8`}>
                          Undo
                        </button>
                      )}
                      <button
                        type="button"
                        disabled={busy || !canPreview(item)}
                        onClick={() => void show(item)}
                        aria-label={`Preview sharpening for ${item.name}`}
                        className={`${btn} h-8`}
                      >
                        Preview
                      </button>
                    </div>
                  )}
                </div>
                {isOpen && (
                  <div className="space-y-4 px-3 pb-4 motion-safe:animate-enter">
                    {!preview && <p className="text-dim">Reading the skill…</p>}
                    {preview && (
                      <>
                        <div>
                          <p className={label}>Now</p>
                          <p className="mt-1 whitespace-pre-wrap break-words">{preview.current || <span className="text-dim">No description</span>}</p>
                        </div>
                        {preview.changed ? (
                          <>
                            <div>
                              <p className={label}>After</p>
                              <p className="mt-1 whitespace-pre-wrap break-words">
                                <Proposed text={preview.proposed} />
                              </p>
                            </div>
                            {preview.keywordsDropped.length > 0 && (
                              <p className="text-problem">Left out, because the description would pass 1024 characters: {preview.keywordsDropped.join(", ")}.</p>
                            )}
                            {preview.note && <p className="text-dim">{preview.note}</p>}
                            {shared && <p className="text-problem">{shared}</p>}
                            <p className="text-dim">Only the description line of SKILL.md changes. Ferrule saves the file as it is now before writing.</p>
                          </>
                        ) : (
                          <p className="text-dim">{preview.reason ?? "Nothing would change."}</p>
                        )}
                      </>
                    )}
                    <div className="flex gap-2">
                      {preview?.changed && (
                        <button type="button" disabled={busy} onClick={() => void write(item)} className={btnPrimary}>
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
                        className={btn}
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
      )}
    </section>
  );
}