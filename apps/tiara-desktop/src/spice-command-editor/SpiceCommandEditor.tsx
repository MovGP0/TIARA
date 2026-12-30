import { useRef, useState } from "react";
import { Dialog } from "../shared/Dialog";
import type { SpiceCommandEditorAction, SpiceCommandInfo, SpiceCommandRow } from "./types";
import "./spice-command-editor.css";

interface Props
{
  initial: SpiceCommandInfo;
  onAction: (session: string, action: SpiceCommandEditorAction) => Promise<void>;
  onClose: () => void;
}

const emptyRow: SpiceCommandRow = { command: "", value: "" };

export function SpiceCommandEditor({ initial, onAction, onClose }: Props)
{
  const [rows, setRows] = useState(initial.rows);
  const [selected, setSelected] = useState(0);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [checked, setChecked] = useState(false);
  const pending = useRef(false);
  const annotation = initial.temporary ? initial.nativeAnnotation : null;
  const update = annotation === "update";
  const canAccept = !initial.temporary || update;
  const canPlace = canAccept || annotation === "add";
  const current = rows[selected].command;
  const choices = initial.syntaxHints.map(([command]) => command).filter((command) =>
    !rows.some((row) => row.command.toLowerCase() === command));
  if (current) { choices.push(current); }
  const hint = initial.syntaxHints.find(([command]) => command === current.toLowerCase())?.[1];

  function updateRow(index: number, field: keyof SpiceCommandRow, value: string)
  {
    setRows((draft) => draft.map((row, item) => item === index ? { ...row, [field]: value } : row));
    setError("");
    setChecked(false);
  }

  function removeRow()
  {
    const remaining = rows.length > 1 ? rows.slice(0, -1) : [emptyRow];
    setRows(remaining);
    setSelected(Math.min(selected, remaining.length - 1));
    setError("");
    setChecked(false);
  }

  async function send(action: SpiceCommandEditorAction)
  {
    if (pending.current) { return; }
    pending.current = true; setBusy(true); setError(""); setChecked(false);
    try {
      await onAction(initial.session, action);
      if (action.type === "check") { setChecked(true); }
      else { onClose(); }
    }
    catch (reason) { if (action.type === "cancel") { onClose(); } else { setError(String(reason)); } }
    finally { pending.current = false; setBusy(false); }
  }

  return <Dialog title="SPICE Command Editor" className="spice-command-editor" busy={busy} error={error}
    showHelp={false} helpAvailable={false} initialFocus="[data-spice-command]"
    onSubmit={() => void send({ type: "accept", rows })} onCancel={() => void send({ type: "cancel" })}
    submitDisabled={!canAccept}
    actions={<button type="button" disabled={busy || !canPlace} onClick={() => void send({ type: "place", rows })}>
      {update ? "Update on schematic" : "Add to schematic"}
    </button>}>
    {initial.temporary && (canPlace
      ? <p>Execute runs these commands once without changing the schematic. {update
        ? "Choose Update on schematic or OK to edit the existing SPICE note."
        : "Choose Add to schematic to attach the commands as a SPICE note."} Save the TSC file to keep the note.</p>
      : <p>These commands run once. {initial.rows.some((row) => row.command || row.value) &&
        "The draft comes from the schematic’s SPICE note. "}TIARA cannot add or edit SPICE notes on this sheet.</p>)}
    <div className="spice-command-controls">
      <label className="dialog-field">Choose command<select value="" disabled={busy} onChange={(event) => updateRow(selected, "command", event.target.value)}>
        <option value="" disabled>Command for row {selected + 1}</option>
        {choices.map((command) => <option key={command} value={command}>{command}</option>)}
      </select></label>
      <button type="button" disabled={busy} onClick={() => { setRows([...rows, emptyRow]); setError(""); setChecked(false); }}>Add</button>
      <button type="button" disabled={busy} onClick={removeRow}>Delete</button>
    </div>
    <div className="spice-command-grid"><table><thead><tr><th scope="col">Command</th><th scope="col">Value</th></tr></thead>
      <tbody>{rows.map((row, index) => <tr key={index} className={index === selected ? "selected" : undefined}>
        <td><input data-spice-command aria-label={`Command ${index + 1}`} value={row.command} spellCheck={false} disabled={busy}
          onFocus={() => setSelected(index)} onChange={(event) => updateRow(index, "command", event.target.value)} /></td>
        <td><input aria-label={`Value ${index + 1}`} value={row.value} spellCheck={false} disabled={busy}
          onFocus={() => setSelected(index)} onChange={(event) => updateRow(index, "value", event.target.value)} /></td>
      </tr>)}</tbody>
    </table></div>
    {hint && <output className="spice-command-hint" aria-live="polite">{hint}</output>}
    <div className="spice-command-controls" aria-label="SPICE processing">
      <button type="button" disabled={busy} onClick={() => void send({ type: "check", rows })}>Syntax check</button>
      <button type="button" disabled={busy} onClick={() => void send({ type: "execute", rows })}>Execute</button>
    </div>
    {checked && <output aria-live="polite">Syntax check passed.</output>}
  </Dialog>;
}
