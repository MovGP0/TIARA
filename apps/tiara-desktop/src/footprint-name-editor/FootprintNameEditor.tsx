import { useId, useMemo, useState } from "react";
import { Dialog } from "../shared/Dialog";
import type { FootprintChange, FootprintRow } from "../types";
import "./footprint-name-editor.css";

interface Props
{
  rows: FootprintRow[];
  busy: boolean;
  renumber: { disabled: boolean; reason: string };
  helpAvailable: boolean;
  onHelp: () => void;
  onLocate: (ids: number[]) => void;
  onEdit: (changes?: FootprintChange[]) => Promise<void>;
  onClose: () => void;
}

function related(row: FootprintRow, other: FootprintRow)
{
  return row.id === other.id || (row.label !== "" && row.label === other.label &&
    row.component === other.component && row.class === other.class && row.unit !== other.unit);
}

export function FootprintNameEditor({ rows, busy, renumber, helpAvailable, onHelp, onLocate, onEdit, onClose }: Props)
{
  const [draft, setDraft] = useState(new Map<number, FootprintChange>());
  const [error, setError] = useState("");
  const hint = useId();
  const swapHint = useId();
  const cues = useMemo(() =>
  {
    const key = (row: FootprintRow) => JSON.stringify([row.class, row.component, row.label || row.id]);
    const groups = new Map<string, { first: number; linked: boolean; swapped: boolean }>();
    for (const row of rows)
    {
      const id = key(row);
      const group = groups.get(id) ?? { first: row.unit, linked: false, swapped: false };
      group.linked ||= row.unit !== group.first;
      group.swapped ||= !!row.swapped;
      groups.set(id, group);
    }
    const result = new Map<number, string>();
    for (const row of rows)
    {
      const group = groups.get(key(row));
      if (row.swapped) { result.set(row.id, "Saved pad swaps"); }
      else if (group?.swapped && group.linked) { result.set(row.id, "Linked to swapped unit"); }
      else if (group?.linked || row.unit > 1) { result.set(row.id, "Multi-unit package"); }
    }
    return result;
  }, [rows]);
  const scope = draft.size ? "Apply or discard footprint changes before renumbering." : renumber.reason;

  function change(row: FootprintRow, footprint: string)
  {
    setError("");
    const next = new Map(draft);
    for (const target of rows.filter(other => related(row, other)))
    {
      if (target.restriction) { setError(target.restriction); return; }
      const previous = draft.get(target.id)?.previous ?? target.footprint;
      if (previous === footprint) { next.delete(target.id); }
      else { next.set(target.id, { id: target.id, previous, footprint }); }
    }
    setDraft(next);
  }

  async function submit(renumberNow: boolean)
  {
    setError("");
    try
    {
      if (renumberNow) { await onEdit(); return; }
      if (draft.size) { await onEdit([...draft.values()]); }
      onClose();
    }
    catch (reason)
    {
      const message = String(reason);
      setError(message.includes("Invalid native package identity")
        ? "Invalid native package name. Use printable ASCII without parentheses or outer spaces. NOPCB and TIARA are reserved. Each name must fit its component record."
        : message);
    }
  }

  return <Dialog title="Footprint Name Editor" className="footprint-names" busy={busy}
    helpAvailable={helpAvailable} onHelp={onHelp} initialFocus="input:enabled"
    error={error} onSubmit={() => void submit(false)} onCancel={onClose}
    actions={<button type="button" disabled={busy || !!draft.size || renumber.disabled}
      title={scope} aria-describedby={hint}
      onClick={() => void submit(true)}>Renumber</button>}>
    {cues.size > 0
      ? <p id={swapHint}>For marked rows, the active PCB library must map both the current and replacement footprints. TIARA checks all units and saved pad swaps together.</p>
      : <p>Enter footprint names for this sheet. Pad connections depend on the selected PCB library.</p>}
    <div className="footprint-list">
      <table>
        <thead><tr><th>Label</th><th>Footprint name</th><th aria-label="Actions" /></tr></thead>
        <tbody>{rows.map(row =>
        {
          const label = row.label || row.component + " #" + row.id;
          const name = label + (row.unit > 1 ? " unit " + row.unit : "");
          const cue = cues.get(row.id);
          return <tr key={row.id}>
            <th scope="row">{label}<small>{row.component} · Unit {row.unit}</small></th>
            <td><input aria-label={"Footprint for " + name} disabled={!!row.restriction}
              aria-describedby={cue ? swapHint + "-" + row.id + " " + swapHint : undefined}
              placeholder="Unassigned" spellCheck={false} autoComplete="off"
              title={"Up to " + (251 - row.component.length) + " ASCII characters. Leave out the component suffix."}
              value={draft.get(row.id)?.footprint ?? row.footprint} onChange={event => change(row, event.target.value)} />
              {cue && <small id={swapHint + "-" + row.id} className="swap-cue">{cue}</small>}
              {row.restriction && <small>{row.restriction}</small>}</td>
            <td><button type="button" aria-label={"Locate " + name}
              onClick={() => onLocate(rows.filter(other => related(row, other)).map(other => other.id))}>Locate</button></td>
          </tr>;
        })}</tbody>
      </table>
    </div>
    <p id={hint} className="renumber-scope">{scope}</p>
  </Dialog>;
}
