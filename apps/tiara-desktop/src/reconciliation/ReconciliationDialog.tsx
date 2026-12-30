import { useEffect, useRef, useState } from "react";
import { commitReconciliation, discardReconciliation, pickReconciliation, stageReconciliation } from "../bridge";
import type { ReconciliationReview, ReconciliationRow } from "../bridge";
import { Dialog } from "../shared/Dialog";
import type { Snapshot } from "../types";
import "./reconciliation.css";

interface Props
{
  initial: ReconciliationReview;
  name: string;
  stale: boolean;
  busy: boolean;
  run: (operation: () => Promise<void>) => Promise<void>;
  onClose: (snapshot?: Snapshot, error?: string) => void;
}

const date = new Intl.DateTimeFormat(undefined, { dateStyle: "medium", timeStyle: "medium" });

function Block({ row, staged }: { row: ReconciliationRow; staged?: boolean })
{
  const modified = row.modifiedMs !== null && Math.abs(row.modifiedMs) <= 8.64e15
    ? date.format(row.modifiedMs) : "Date unknown";
  return <span className="reconcile-block">
    <span><strong>{row.reference}</strong> {row.name}
      {staged && <b>Staged</b>}
      {row.recommended && !row.reason && <b>Newer</b>}
    </span>
    <small>{row.parts} {row.parts === 1 ? "part" : "parts"} · {modified}</small>
    {row.reason && <small>{row.reason}</small>}
  </span>;
}

export function ReconciliationDialog({ initial, name, stale, busy, run, onClose }: Props)
{
  const [review, setReview] = useState(initial);
  const [checked, setChecked] = useState(new Set<number>());
  const [error, setError] = useState("");
  const pending = useRef(false);
  const { token, current, selected, file, changed } = review;
  const staged = new Set(changed);

  async function send(operation: () => Promise<void>)
  {
    if (pending.current || busy || stale) { return; }
    pending.current = true;
    setError("");
    try { await run(operation); }
    catch (why) { setError(String(why)); }
    finally { pending.current = false; }
  }

  function cancel()
  {
    if (pending.current || busy) { return; }
    pending.current = true;
    void run(() => discardReconciliation(token)).then(() => onClose(), why => onClose(undefined, String(why)));
  }
  useEffect(() => { if (stale) { cancel(); } }, [stale, busy, token]);

  async function pick()
  {
    const next = await pickReconciliation(token);
    if (!next) { return; }
    setReview(next);
    setChecked(new Set(next.selected.filter(row => row.recommended && !row.reason).map(row => row.id)));
  }

  function toggle(id: number, include: boolean)
  {
    const next = new Set(checked);
    if (include) { next.add(id); }
    else { next.delete(id); }
    setChecked(next);
  }

  async function copy()
  {
    setReview(await stageReconciliation(token, [...checked]));
    setChecked(new Set());
  }

  async function accept()
  {
    const snapshot = await commitReconciliation(token);
    onClose(changed.length ? snapshot : undefined);
  }

  return <Dialog title="Schematic Reconciliation" className="reconcile-dialog" error={error}
    busy={busy || stale} initialFocus=".reconcile-picker" showHelp={false} helpAvailable={false}
    onCancel={cancel} onSubmit={() => void send(accept)}>
    <div className="reconcile-source">
      <p>Compare blocks by reference and name. Newer compatible blocks are checked automatically.</p>
      <button type="button" className="reconcile-picker" onClick={() => void send(pick)}>Choose circuit…</button>
    </div>
    <div className="reconcile-lists">
      <section aria-label="Current circuit">
        <h3>Current circuit</h3>
        <p title={name}>{name}</p>
        <ul tabIndex={0} aria-label="Working copy">
          {current.map((row, i) => <li key={i}><Block row={row} staged={staged.has(row.id)} /></li>)}
          {!current.length && <li>No editable blocks on this sheet.</li>}
        </ul>
      </section>
      <section aria-label="Selected circuit">
        <h3>Selected circuit</h3>
        <p title={file ?? undefined}>{file || "Choose a circuit in the same format"}</p>
        <ul tabIndex={0} aria-label="Blocks to copy">
          {selected.map((row, i) => <li key={i}>
            <label>
              <input type="checkbox" disabled={!!row.reason} checked={checked.has(row.id)}
                onChange={event => toggle(row.id, event.target.checked)} />
              <Block row={row} />
            </label>
          </li>)}
          {!selected.length && <li>{file ? "No blocks in this circuit." : "Choose a circuit to see its blocks."}</li>}
        </ul>
      </section>
    </div>
    <div className="reconcile-copy">
      <span role="status">{staged.size} {staged.size === 1 ? "block" : "blocks"} staged</span>
      <button type="button" disabled={!checked.size} onClick={() => void send(copy)}>
        <span aria-hidden="true">← </span>Copy selected{checked.size > 0 && ` (${checked.size})`}
      </button>
    </div>
    <p>Copy selected blocks to stage them. OK applies only staged changes in one undo step. Cancel discards them.</p>
  </Dialog>;
}
