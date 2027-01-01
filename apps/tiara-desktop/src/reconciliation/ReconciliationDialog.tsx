import { useEffect, useRef, useState } from "react";
import { commitReconciliation, discardReconciliation, pickReconciliation, stageReconciliation } from "../bridge";
import type { ReconciliationReview, ReconciliationRow } from "../bridge";
import { Rsx } from "../instruments/Rsx";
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

type ReconciliationCommand = { type: "pick" } | { type: "stage"; ids: number[] };

function localize(row: ReconciliationRow)
{
  const modified = row.modifiedMs !== null && Math.abs(row.modifiedMs) <= 8.64e15
    ? date.format(row.modifiedMs) : "Date unknown";
  return { ...row, modified };
}

export function ReconciliationDialog({ initial, name, stale, busy, run, onClose }: Props)
{
  const [{ review, revision, picked }, setReview] = useState({ review: initial, revision: 0, picked: false });
  const [error, setError] = useState("");
  const pending = useRef(false);
  const { token, current, selected, file, changed } = review;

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

  async function dispatch(command: ReconciliationCommand)
  {
    const next = command.type === "pick"
      ? await pickReconciliation(token)
      : await stageReconciliation(token, command.ids);
    if (next) { setReview({ review: next, revision: revision + 1, picked: command.type === "pick" }); }
  }

  async function accept()
  {
    const snapshot = await commitReconciliation(token);
    onClose(changed.length ? snapshot : undefined);
  }

  return <Dialog title="Schematic Reconciliation" className="reconcile-dialog" error={error}
    busy={busy || stale} initialFocus=".reconcile-picker" showHelp={false} helpAvailable={false}
    onCancel={cancel} onSubmit={() => void send(accept)}>
    <Rsx<ReconciliationCommand> view="ReconciliationDialog"
      snapshot={{ name, current: current.map(localize), selected: selected.map(localize), file, changed, revision, picked }}
      send={command => void send(() => dispatch(command))} />
  </Dialog>;
}
