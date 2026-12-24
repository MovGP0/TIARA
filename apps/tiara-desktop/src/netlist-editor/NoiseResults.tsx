import { useId, useMemo, useState } from "react";
import type { AnalysisRun } from "../analysis";
import { engineeringReading } from "../analysis-results/axes";
import { RunResults } from "../analysis-results/RunResults";
import { trapFocus, useModal } from "../shared/modal";
import type { NoiseReply } from "./types";

export function NoiseResults({ data, close }: { data: NoiseReply; close: () => void })
{
  const ref = useModal();
  const id = useId();
  const [column, select] = useState(1);
  const [table, showTable] = useState(data.rows.length === 1);
  const [offset, setOffset] = useState(0);
  const { rows, columns, probe, source } = data;
  const pageSize = 100;
  const label = columns[column];
  const unit = label.slice(label.lastIndexOf("[") + 1, -1);
  const title = label.slice(0, label.lastIndexOf(" ["));
  const missing = rows.some(row => row[2] === null);
  const run = useMemo<AnalysisRun>(() => ({
    title: "Noise Analysis", engine: "TIARA", domain: "frequency", summary: probe,
    table: { columns: [columns[0], label], rows: [] },
    plots: [{ title, xLabel: columns[0], yLabel: label, logarithmic: true, frequencyTicks: true,
      curves: [{ name: column === 2 ? source : probe, points: rows.map(row =>
      {
        const value = row[column];
        return value === null ? null : [row[0], value];
      }) }] }]
  }), [column, columns, label, probe, rows, source, title]);
  const noInput = column === 2 && rows.every(row => row[2] === null);
  return <dialog ref={ref} className="workbench-dialog netlist-transfer" aria-labelledby={id}
    onCancel={event => { event.preventDefault(); close(); }}
    onKeyDown={event => { event.stopPropagation(); trapFocus(event, ref.current!); }}>
    <header>
      <h2 id={id}>Noise Analysis</h2>
      <button type="button" aria-label="Close noise results" onClick={close}>×</button>
    </header>
    <div className="transfer-controls">
      <label>Quantity <select value={column} onChange={event => select(Number(event.target.value))}>
        {columns.slice(1).map((text, i) => <option key={text} value={i + 1}>{text}</option>)}
      </select></label>
      <span>{source} → {probe} · {rows.length} {rows.length === 1 ? "sample" : "samples"}</span>
      <span className="toolbar-spacer" />
      <button type="button" aria-pressed={!table} disabled={rows.length === 1} onClick={() => showTable(false)}>Curves</button>
      <button type="button" aria-pressed={table} onClick={() => showTable(true)}>Table</button>
    </div>
    {table ? <div className="run-results" key={offset}>
      <table><thead><tr><th>{columns[0]}</th><th>{label}</th></tr></thead>
        <tbody>{rows.slice(offset, offset + pageSize).map(row =>
        {
          const value = row[column];
          return <tr key={row[0]}><td>{engineeringReading(row[0], "Hz")}</td>
            <td>{value === null ? "Undefined" : engineeringReading(value, unit)}</td></tr>;
        })}</tbody>
      </table>
    </div> : noInput ? <p className="run-results">No input-referred spectrum at zero gain.</p>
      : <RunResults key={column} run={run} mode="Curves" />}
    <footer>
      <span>{missing ? "Input noise is undefined at zero gain." : "One-sided noise at 27 °C"}</span>
      <span className="toolbar-spacer" />
      {table && rows.length > pageSize && <>
        <button type="button" disabled={!offset} onClick={() => setOffset(offset - pageSize)}>Previous</button>
        <span>{offset + 1}–{Math.min(offset + pageSize, rows.length)} of {rows.length}</span>
        <button type="button" disabled={offset + pageSize >= rows.length} onClick={() => setOffset(offset + pageSize)}>Next</button>
      </>}
      <button type="button" className="primary" onClick={close}>Close</button>
    </footer>
  </dialog>;
}
