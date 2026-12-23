import { useLayoutEffect, useRef } from "react";
import { logicDisplay, pulseLevels } from "../pulseLevels";
import type { PulseLevel, PulseRow } from "../types";

interface Props
{
  rows: PulseRow[];
  fileName: string;
  repeat: boolean;
  rowText: string;
  onRepeat: (enabled: boolean) => void;
  onRowText: (text: string) => void;
  onFile: (action: "load" | "save") => void;
  onChange: (rows: PulseRow[]) => void;
}

export function PulseSequence({ rows, fileName, repeat, rowText, onRepeat, onRowText, onChange, onFile }: Props)
{
  const body = useRef<HTMLTableSectionElement>(null);
  const focusRow = useRef<number | null>(null);
  useLayoutEffect(() =>
  {
    if (focusRow.current === null) { return; }
    body.current?.rows[focusRow.current]?.querySelector<HTMLElement>("input:not([readonly]), select")?.focus();
    focusRow.current = null;
  }, [rows]);

  function update(index: number, patch: Partial<PulseRow>)
  {
    onChange(rows.map((row, i) => i === index ? { ...row, ...patch } : row));
  }

  function insert(index: number)
  {
    focusRow.current = index + 1;
    const next: PulseRow = { time: "", level: rows[index].level === "low" ? "high" : "low" };
    onChange([...rows.slice(0, index + 1), next, ...rows.slice(index + 1)]);
  }

  function remove(index: number)
  {
    focusRow.current = Math.min(index, rows.length - 2);
    onChange(rows.filter((_, i) => i !== index));
  }

  // PsgForm.AddNew (013f89d0) appends an editable zero/low point.
  function addNew()
  {
    focusRow.current = rows.length;
    onChange([...rows, { time: "0", level: "low" }]);
  }

  // PsgForm.RemoveLast (013f8bf0) preserves the initial point.
  function removeLast()
  {
    if (rows.length === 1) { return; }
    focusRow.current = 0;
    onChange(rows.slice(0, -1));
  }

  // PsgForm.Clear (013f8d10) resets only the working sequence.
  function clearSequence()
  {
    focusRow.current = 0;
    onChange([{ time: "0", level: "low" }]);
  }

  return <section className="pulse-sequence">
    <h3>Pulse sequence</h3>
    <p>Row 1 sets the default level. Row 2 can start at zero. {repeat
      ? "Each following time must be later than the previous one."
      : "If several rows have the same time, the last level applies."} Enter 200u for 200 µs.</p>
    <div className="pulse-rows">
      <table aria-label="Pulse sequence">
        <thead><tr><th scope="col">Row</th><th scope="col">Time (s)</th><th scope="col">Level</th><th scope="col">Actions</th></tr></thead>
        <tbody ref={body}>{rows.map(({ time, level }, index) =>
          <tr key={index}>
            <th scope="row">{index + 1}</th>
            <td><input aria-label={`Time for row ${index + 1}`} value={time} maxLength={256} readOnly={index === 0}
              onChange={(event) => update(index, { time: event.target.value })} /></td>
            <td><select aria-label={`Level for row ${index + 1}`} value={level}
              onChange={(event) => update(index, { level: event.target.value as PulseLevel })}>
              {pulseLevels.map((state) => <option key={state} value={state}>{logicDisplay[state].option}</option>)}
            </select></td>
            <td>
              <button type="button" aria-label={`Insert after row ${index + 1}`} onClick={() => insert(index)}>Insert</button>
              <button type="button" aria-label={`Remove row ${index + 1}`} disabled={index === 0} onClick={() => remove(index)}>Remove</button>
            </td>
          </tr>)}</tbody>
      </table>
    </div>
    <div className="pulse-actions">
      <button type="button" onClick={addNew}>Add New</button>
      <button type="button" onClick={removeLast} disabled={rows.length === 1}>Remove Last</button>
      <button type="button" onClick={clearSequence}>Clear</button>
      <span className="toolbar-spacer" />
      <button type="button" onClick={() => onFile("load")}>Load…</button>
      <button type="button" onClick={() => onFile("save")}>Save As…</button>
    </div>
    {fileName && <output className="pulse-file">{fileName}</output>}
    <div className="pulse-repeat">
      <label><input type="checkbox" checked={repeat} onChange={(event) => onRepeat(event.target.checked)} /> Repeat</label>
      <label>From row <input aria-label="Repeat from row" inputMode="numeric" disabled={!repeat} value={rowText}
        maxLength={10} onChange={(event) => onRowText(event.target.value)} /></label>
    </div>
    {repeat && <p>After the last row, playback loops from the selected row. The circuit stores this setting. PSG files store only the rows.</p>}
  </section>;
}
