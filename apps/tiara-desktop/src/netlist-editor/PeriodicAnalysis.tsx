import { useId, useMemo, useState } from "react";
import type { AnalysisRun } from "../analysis";
import { engineeringReading } from "../analysis-results/axes";
import { RunResults } from "../analysis-results/RunResults";
import { trapFocus, useModal } from "../shared/modal";
import { Controls, initial, titles, type Draft, type PeriodicSettings, type PeriodicReport, type Trace } from "./periodic/Controls";
import "./periodic/view.css";

export type { PeriodicSettings, PeriodicReport } from "./periodic/Controls";

function Results({ trace, kind }: { trace: Trace; kind: Draft["kind"] })
{
  const { columns, rows, start, stop, thdPercent } = trace;
  const [column, select] = useState(1);
  const [table, showTable] = useState(kind === "fourierSeries" || rows.length < 2);
  const [offset, setOffset] = useState(0);
  const series = kind === "fourierSeries";
  const steady = kind === "steadyState";
  const pageSize = 100;
  const labels = useMemo(() => columns.map((name, i) =>
  {
    if (!steady) { return name; }
    if (!i) { return "Time [s]"; }
    return name + (name.replace(/^Excitation /, "").startsWith("V(") ? " [V]" : " [A]");
  }), [columns, steady]);
  const run = useMemo<AnalysisRun>(() => ({
    title: titles[kind], engine: "TIARA", domain: steady ? "time" : "frequency", summary: labels[column],
    table: { columns: [labels[0], labels[column]], rows: [] },
    plots: [{ title: labels[column], xLabel: labels[0], yLabel: labels[column], logarithmic: false, frequencyTicks: !steady,
      curves: [{ name: labels[column], points: rows.map(row =>
      {
        const x = row[0];
        const y = row[column];
        return x === null || y === null ? null : [x, y];
      }) }] }]
  }), [kind, steady, labels, column, rows]);
  return <>
    <div className="transfer-controls">
      <span>{steady ? "Converged" : "Window"} · {engineeringReading(start, "s")} – {engineeringReading(stop, "s")}</span>
      {series && <span>THD · {thdPercent === null ? "Undefined" : Number(thdPercent.toPrecision(6)) + "%"}</span>}
      <span className="toolbar-spacer" />
      {!table && <label>Quantity<select value={column} onChange={event => select(Number(event.target.value))}>
        {labels.slice(1).map((text, i) => <option key={i} value={i + 1}>{text}</option>)}
      </select></label>}
      <button type="button" aria-pressed={!table} disabled={rows.length < 2} onClick={() => showTable(false)}>Curves</button>
      <button type="button" aria-pressed={table} onClick={() => showTable(true)}>Table</button>
    </div>
    {table ? <>
      <div className="run-results" key={offset}>
        <table aria-label="Analysis values"><thead><tr>{series && <th>Harmonic</th>}{labels.map((name, i) => <th key={i}>{name}</th>)}</tr></thead>
          <tbody>{rows.slice(offset, offset + pageSize).map((row, i) => <tr key={offset + i}>
            {series && <td>{offset + i}</td>}
            {row.map((v, j) => <td key={j} title={v?.toString()}>{v === null ? "Undefined" : Number(v.toPrecision(8))}</td>)}
          </tr>)}</tbody>
        </table>
      </div>
      {rows.length > pageSize && <div className="transfer-controls">
        <button type="button" disabled={!offset} onClick={() => setOffset(offset - pageSize)}>Previous</button>
        <span>{offset + 1}–{Math.min(offset + pageSize, rows.length)} of {rows.length}</span>
        <button type="button" disabled={offset + pageSize >= rows.length} onClick={() => setOffset(offset + pageSize)}>Next</button>
      </div>}
    </> : rows.every(row => row[column] === null) ? <p className="run-results">No defined values for this quantity.</p>
      : <RunResults key={column} run={run} mode="Curves" />}
  </>;
}

export function PeriodicAnalysis({ data, busy, run, close }: {
  data: PeriodicReport; busy: boolean; run: (settings: PeriodicSettings) => Promise<string>; close: () => void;
})
{
  const ref = useModal();
  const id = useId();
  const [edit, setEdit] = useState<{ owner: PeriodicReport; draft: Draft }>();
  const [error, setError] = useState("");
  const changed = edit?.owner === data;
  const draft = changed ? edit.draft : initial(data);
  const title = titles[data.kind];
  return <dialog ref={ref} className="workbench-dialog netlist-transfer netlist-periodic" aria-labelledby={id}
    onCancel={event => { event.preventDefault(); if (!busy) { close(); } }}
    onKeyDown={event => { event.stopPropagation(); trapFocus(event, ref.current!); }}>
    <header>
      <h2 id={id}>{title}</h2>
      <button type="button" aria-label={"Close " + title} disabled={busy} onClick={close}>×</button>
    </header>
    <form onSubmit={async event =>
    {
      event.preventDefault();
      if (busy) { return; }
      setError("");
      setError(await run(draft));
    }}>
      <fieldset disabled={busy}>
        <Controls draft={draft} outputs={data.outputs} change={next => { setError(""); setEdit({ owner: data, draft: next }); }} />
      </fieldset>
      {!changed && data.result && !busy && <Results key={JSON.stringify(draft)} trace={data.result} kind={data.kind} />}
      <footer>
        {error ? <span role="alert">{error}</span> : <span>{changed ? "Settings changed. Run again to update the result." : ""}</span>}
        <span className="toolbar-spacer" />
        <button type="submit" className="primary" disabled={busy}>{busy ? "Running…" : "Run"}</button>
        <button type="button" disabled={busy} onClick={close}>Close</button>
      </footer>
    </form>
  </dialog>;
}
