import { useId, useMemo, useState } from "react";
import type { AnalysisRun } from "../analysis";
import { engineeringReading } from "../analysis-results/axes";
import { RunResults } from "../analysis-results/RunResults";
import { trapFocus, useModal } from "../shared/modal";
import type { AcTransferReply } from "./types";

type Data = Extract<AcTransferReply, { type: "acResults" }>;

export function AcTransferResults({ data, close }: { data: Data; close: () => void })
{
  const ref = useModal();
  const id = useId();
  const [current, setCurrent] = useState(false);
  const [mode, setMode] = useState<"Curves" | "Table">(data.voltage.plots.length ? "Curves" : "Table");
  const response = current && data.current ? data.current : data.voltage;
  const { rows, columns, plots } = response;
  const run = useMemo<AnalysisRun>(() =>
  {
    const headers = columns.map((name, i) => i === 0 ? "Frequency [Hz]"
      : i % 2 ? name + (current ? " [A]" : " [V]") : "Phase " + columns[i - 1] + " [°]");
    return { title: "AC Transfer Characteristic", engine: "TIARA", domain: "frequency",
      summary: current ? "Voltage-source currents" : "Node voltages", table: { columns: headers, rows },
      plots: plots.map(plot => ({ ...plot, frequencyTicks: plot.xLabel === "Frequency [Hz]" })) };
  }, [columns, rows, plots, current]);
  return <dialog ref={ref} className="workbench-dialog netlist-transfer" aria-labelledby={id}
    onCancel={event => { event.preventDefault(); close(); }}
    onKeyDown={event => { event.stopPropagation(); trapFocus(event, ref.current!); }}>
    <header>
      <h2 id={id}>{run.title}</h2>
      <button type="button" aria-label="Close transfer results" onClick={close}>×</button>
    </header>
    <div className="transfer-controls">
      {data.current ? <label>Output <select value={current ? "current" : "voltage"} onChange={event => setCurrent(event.target.value === "current")}>
        <option value="voltage">Node voltages</option>
        <option value="current">Voltage-source currents</option>
      </select></label> : <span>Node voltages</span>}
      <span>{rows.length} {rows.length === 1 ? "sample" : "samples"} · {engineeringReading(rows[0][0], "Hz")}
        {rows.length > 1 && " – " + engineeringReading(rows[rows.length - 1][0], "Hz")}</span>
      <span className="toolbar-spacer" />
      {(["Curves", "Table"] as const).map(item => <button key={item} type="button"
        disabled={item === "Curves" && !plots.length} aria-pressed={mode === item} onClick={() => setMode(item)}>{item}</button>)}
    </div>
    <RunResults key={run.summary} run={run} mode={mode} />
    <footer>
      <span>{current ? "Positive current enters the positive terminal of the source." : "Voltages are relative to node 0."}</span>
      <span className="toolbar-spacer" />
      <button type="button" className="primary" onClick={close}>Close</button>
    </footer>
  </dialog>;
}
