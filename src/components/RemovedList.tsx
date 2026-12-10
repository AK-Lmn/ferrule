import { useCallback, useEffect, useState } from "react";
import { errorText } from "../lib/manage";
import { listRemoved, restoredSummary, undoRemove } from "../lib/remove";
import type { RemovedSkill } from "../lib/types";
import { btn, heading, section } from "../ui";
import { Problem } from "./Notice";

/** Skills removed from the library. Their backups stay until restored, so any of them can come back. */
export function RemovedList({ onRestored }: { onRestored: () => void }) {
  const [items, setItems] = useState<RemovedSkill[] | undefined>();
  const [busy, setBusy] = useState<string | undefined>();
  const [message, setMessage] = useState<string | undefined>();
  const [error, setError] = useState<string | undefined>();

  const load = useCallback(async () => {
    try {
      setItems(await listRemoved());
    } catch (e) {
      setError(errorText(e));
    }
  }, []);
  useEffect(() => void load(), [load]);

  const restore = async (item: RemovedSkill) => {
    setBusy(item.backupId);
    setError(undefined);
    setMessage(undefined);
    try {
      setMessage(restoredSummary(item.name, await undoRemove(item.backupId)));
      onRestored();
    } catch (e) {
      setError(`${item.name}: ${errorText(e)}`);
    } finally {
      setBusy(undefined);
      await load();
    }
  };

  if (!items || (items.length === 0 && !message && !error)) return null;
  return (
    <section className={section}>
      <h2 className={heading}>Removed skills</h2>
      <p className="mt-1 text-dim">Backups of skills you removed. Restoring puts the folder back and links it where it was.</p>
      {error && (
        <Problem title="Not restored" className="mt-3 px-4">
          {error}
        </Problem>
      )}
      {message && (
        <p role="status" className="mt-3">
          {message}
        </p>
      )}
      <ul className="mt-3 border-t border-rule">
        {items.map((item) => (
          <li key={item.backupId} className="grid grid-cols-[minmax(0,180px)_minmax(0,1fr)_auto] items-center gap-x-4 border-b border-rule py-2">
            <span className="truncate font-medium">{item.name}</span>
            <span className="truncate font-mono text-[12px] text-dim" title={item.skillId}>
              {item.removedAt.replace("T", " ").replace("Z", " UTC")}
            </span>
            <button type="button" disabled={busy !== undefined} onClick={() => void restore(item)} className={`${btn} h-8`}>
              {busy === item.backupId ? "Restoring" : "Restore"}
            </button>
          </li>
        ))}
      </ul>
    </section>
  );
}
