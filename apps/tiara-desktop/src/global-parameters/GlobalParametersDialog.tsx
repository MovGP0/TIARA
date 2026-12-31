import { useEffect, useRef, useState } from "react";
import { Dialog } from "../shared/Dialog";
import { deleteParameterRow, insertParameterRow, parameterNameIsLocked } from "./domain";
import type { Point } from "../types";
import type { GlobalParameterAction, GlobalParameterInfo, GlobalParameterReply, ParameterResult, ParameterRow } from "./types";
import "./global-parameters.css";

interface Props
{
  initial: GlobalParameterInfo;
  at: Point;
  onAction: (session: string, action: GlobalParameterAction) => Promise<GlobalParameterReply>;
  onClose: () => void;
}

export function GlobalParametersDialog({ initial, at, onAction, onClose }: Props)
{
  const [rows, setRows] = useState(() => structuredClone(initial.rows));
  const [placement] = useState(() => ({ ...at }));
  const [selected, setSelected] = useState(0);
  const [results, setResults] = useState<ParameterResult[] | null>(null);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const running = useRef(false);
  const nextRow = useRef(1);
  const values = useRef(new Map<string, HTMLInputElement>());
  const [focus, setFocus] = useState<{ id: string } | null>(null);
  const attached = initial.attached != null;
  const canPlace = !attached && (initial.canPlace ?? initial.canApply);
  const canChangeVisibility = attached ? initial.canApply : canPlace;
  useEffect(() => { if (focus) { values.current.get(focus.id)?.focus(); } }, [focus]);

  function change(index: number, update: Partial<ParameterRow>)
  {
    setRows((current) => current.map((row, item) => item === index ? { ...row, ...update } : row));
    setError(""); setResults(null);
  }
  function editRows(remove: boolean)
  {
    const next = remove ? deleteParameterRow(rows, selected) : insertParameterRow(rows, selected, `new-${nextRow.current++}`);
    setRows(next.rows); setSelected(next.selected); setFocus({ id: next.rows[next.selected].id });
    setError(""); setResults(null);
  }
  async function send(action: GlobalParameterAction)
  {
    if (running.current) { return; }
    running.current = true; setBusy(true); setError("");
    try
    {
      const reply = await onAction(initial.session, action);
      if (reply.closed) { onClose(); }
      else { setResults(reply.results); }
    }
    catch (reason) { if (action.type === "cancel") { onClose(); } else { setError(String(reason)); } }
    finally { running.current = false; setBusy(false); }
  }
  return <Dialog title="Global Parameter Editor" className="global-parameters-dialog" busy={busy} error={error}
    initialFocus="[data-parameter-value]" showHelp={false} helpAvailable={false}
    onSubmit={() => void send({ type: "accept", rows })} submitDisabled={!initial.canApply}
    onCancel={() => void send({ type: "cancel" })}
    actions={<><button type="button" disabled={busy} onClick={() => void send({ type: "check", rows })}>Syntax check</button>
      {!attached && <button type="button" disabled={busy || !canPlace} onClick={() => void send({ type: "place", rows, at: placement })}>Add to schematic</button>}</>}>
    {canChangeVisibility && <p className="dialog-hint">{attached
      ? "Names and values apply to the circuit. Visibility changes only this annotation."
      : "Choose the rows to show when you add a new annotation. Double-click an existing annotation to change its visible rows."}</p>}
    <div className="parameter-grid-scroll"><table className="parameter-grid"><thead><tr><th scope="col">Row</th><th scope="col">Name</th><th scope="col">Value</th><th scope="col">Visible</th></tr></thead>
      <tbody>{rows.map((row, index) =>
      {
        const locked = parameterNameIsLocked(row.name, initial.lockedNames);
        return <tr key={row.id} className={selected === index ? "selected" : ""}>
          <td><button type="button" aria-label={`Select parameter row ${index + 1}`} aria-pressed={selected === index} onClick={() => setSelected(index)}>{index + 1}</button></td>
          <td><input aria-label={`Parameter name ${index + 1}`} disabled={locked} title={locked ? "This name belongs to a runtime parameter object" : undefined}
            value={row.name} onFocus={() => setSelected(index)} onChange={(event) => change(index, { name: event.target.value })} /></td>
          <td><input data-parameter-value aria-label={`Parameter value ${index + 1}`} ref={(element) => { if (element) { values.current.set(row.id, element); } else { values.current.delete(row.id); } }}
            value={row.value} onFocus={() => setSelected(index)} onChange={(event) => change(index, { value: event.target.value })} /></td>
          <td><input type="checkbox" aria-label={`Show parameter ${index + 1}`} disabled={!canChangeVisibility} checked={row.visible} onChange={(event) => change(index, { visible: event.target.checked })} /></td>
        </tr>;
      })}</tbody></table></div>
    <div className="parameter-row-actions"><button type="button" onClick={() => editRows(false)}>Add</button><button type="button" disabled={rows.length <= 1} onClick={() => editRows(true)}>Delete</button></div>
    {results && <output className="parameter-results" aria-live="polite">Syntax check passed.{results.map((result) => <span key={result.name}>{result.name} = {result.value}</span>)}</output>}
    {!initial.canApply && <p className="dialog-hint">This circuit’s native parameter definitions are unavailable for editing. Syntax check uses temporary rows.</p>}
    <p className="dialog-hint">Syntax check uses this global parameter set. Circuit symbol contexts and the runtime parameter object editor are not available yet.</p>
  </Dialog>;
}
