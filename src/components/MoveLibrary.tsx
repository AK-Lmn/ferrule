import { useState } from "react";
import { errorText } from "../lib/manage";
import { actionLabel, applyImport, exportLibrary, importSummary, pickLibraryFile, planSummary, previewImport } from "../lib/portable";
import type { Imported, PlanItem } from "../lib/types";
import { btn, btnPrimary, heading, section } from "../ui";
import { Problem } from "./Notice";

interface Props {
  harnessName: (id: string) => string;
  /** The import changed skills, so the library should rescan. */
  onImported: () => void;
}

/** Export the library to a file, and import one made on another PC: preview first, then apply. */
export function MoveLibrary({ harnessName, onImported }: Props) {
  const [busy, setBusy] = useState<"export" | "preview" | "import" | undefined>();
  const [message, setMessage] = useState<string | undefined>();
  const [error, setError] = useState<string | undefined>();
  const [pending, setPending] = useState<{ path: string; plan: PlanItem[] } | undefined>();
  const [result, setResult] = useState<Imported | undefined>();

  const run = async (kind: NonNullable<typeof busy>, work: () => Promise<void>) => {
    setBusy(kind);
    setError(undefined);
    setMessage(undefined);
    try {
      await work();
    } catch (e) {
      setError(errorText(e));
    } finally {
      setBusy(undefined);
    }
  };

  const doExport = () =>
    run("export", async () => {
      const n = await exportLibrary();
      if (n !== undefined) setMessage(`Saved ${n} skill${n === 1 ? "" : "s"} and your auto-trigger rules.`);
    });

  const doPreview = () =>
    run("preview", async () => {
      setResult(undefined);
      const path = await pickLibraryFile();
      if (path) setPending({ path, plan: await previewImport(path) });
    });

  const doImport = () =>
    pending &&
    run("import", async () => {
      const r = await applyImport(pending.path);
      setResult(r);
      setPending(undefined);
      setMessage(importSummary(r));
      onImported();
    });

  const changes = pending?.plan.filter((p) => p.action === "install" || p.action === "link").length ?? 0;
  const failed = result?.items.filter((i) => !i.ok) ?? [];

  return (
    <section className={section}>
      <h2 className={heading}>Move to another PC</h2>
      <p className="mt-1 max-w-[72ch] text-dim">
        Export saves which skills you have, where each came from and which harnesses use it, plus your auto-trigger rules. Importing it on another PC
        installs the skills from GitHub and links them the same way. Skills from a local folder have to be copied over by hand.
      </p>
      <div className="mt-4 flex flex-wrap items-center gap-3">
        <button type="button" disabled={busy !== undefined} onClick={() => void doExport()} className={btn}>
          {busy === "export" ? "Exporting" : "Export library"}
        </button>
        <button type="button" disabled={busy !== undefined} onClick={() => void doPreview()} className={btn}>
          {busy === "preview" ? "Reading" : "Import a library file"}
        </button>
        {message && (
          <span role="status" className="text-dim">
            {message}
          </span>
        )}
      </div>
      {error && (
        <Problem title="That did not work" className="mt-3 px-4">
          {error}
        </Problem>
      )}
      {pending && (
        <div className="mt-4">
          <p className="font-medium">{planSummary(pending.plan)}</p>
          <ul className="mt-2 border-t border-rule">
            {pending.plan.map((p) => (
              <li key={p.folder} className="grid grid-cols-[minmax(0,200px)_minmax(0,1fr)] gap-x-4 border-b border-rule py-2">
                <span className="truncate font-medium">{p.name}</span>
                <span className={p.action === "missing" ? "text-problem" : "text-dim"}>
                  {actionLabel(p, harnessName)}
                  {p.notHere.length > 0 && `. Skips ${p.notHere.map(harnessName).join(", ")}, not set up here`}
                </span>
              </li>
            ))}
          </ul>
          <div className="mt-3 flex items-center gap-3">
            <button type="button" disabled={busy !== undefined || changes === 0} onClick={() => void doImport()} className={btnPrimary}>
              {busy === "import" ? "Importing" : changes === 0 ? "Nothing to import" : `Import ${changes} skill${changes === 1 ? "" : "s"}`}
            </button>
            <button type="button" disabled={busy !== undefined} onClick={() => setPending(undefined)} className="text-dim underline underline-offset-2 hover:text-ink">
              Cancel
            </button>
          </div>
        </div>
      )}
      {failed.length > 0 && (
        <ul className="mt-3 border-t border-rule">
          {failed.map((f) => (
            <li key={f.folder} className="grid grid-cols-[minmax(0,200px)_minmax(0,1fr)] gap-x-4 border-b border-rule py-2">
              <span className="truncate font-medium">{f.folder}</span>
              <span className="text-problem">{f.message}</span>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
