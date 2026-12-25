import { useId, useMemo, useState } from "react";
import type { AnalysisRun } from "../analysis";
import { engineeringReading } from "../analysis-results/axes";
import { resultPlots } from "../analysis-results/resultPlot";
import { RunResults } from "../analysis-results/RunResults";
import { trapFocus, useModal } from "../shared/modal";
import type { TransientReply } from "./types";

type Data = Extract<TransientReply, { type: "transientResults" }>;
const PAGE = 8;

function groups(columns: string[])
{
  const outputs = new Map<string, number[]>();
  columns.forEach((name, i) =>
  {
    if (i === 0) { return; }
    const group = /^(?:Excitation )?V\(/.test(name) ? "Voltages" : "Currents";
    const indexes = outputs.get(group);
    if (indexes) { indexes.push(i); }
    else { outputs.set(group, [i]); }
  });
  return outputs;
}

export function TransientResults({ data, close }: { data: Data; close: () => void })
{
  const ref = useModal();
  const id = useId();
  const outputs = useMemo(() => groups(data.columns), [data.columns]);
  const [output, setOutput] = useState(() => [...outputs.keys()][0]);
  const [mode, setMode] = useState<"Curves" | "Table">("Curves");
  const [start, setStart] = useState(0);
  const family = outputs.get(output)!;
  const unit = output === "Voltages" ? "V" : "A";
  const run = useMemo<AnalysisRun>(() =>
  {
    const keys = [0, ...family.slice(start, start + PAGE)];
    const columns = keys.map(i => data.columns[i].replace(/^Excitation (.+)$/, "$1 · excitation"));
    const analysis: AnalysisRun = { title: "Transient Analysis", engine: "TIARA", domain: "time", summary: output,
      table: { columns, rows: data.rows.map(row => keys.map(i => row[i])) } };
    const omitted = data.omitted;
    if (omitted?.length)
    {
      // A gap belongs to the plot only. Never interpolate a current
      // or voltage through an unbounded edge or invent a table row.
      analysis.plots = resultPlots(analysis);
      for (const curve of analysis.plots[0].curves)
      {
        const points: typeof curve.points = [];
        let cursor = 0;
        for (const point of curve.points)
        {
          if (point && cursor < omitted.length && omitted[cursor] < point[0])
          {
            if (points.length) { points.push(null); }
            while (cursor < omitted.length && omitted[cursor] < point[0]) { cursor++; }
          }
          points.push(point);
        }
        curve.points = points;
      }
    }
    return analysis;
  }, [data, output, family, start]);
  const { rows } = run.table;
  return <dialog ref={ref} className="workbench-dialog netlist-transfer" aria-labelledby={id}
    onCancel={event => { event.preventDefault(); close(); }}
    onKeyDown={event => { event.stopPropagation(); trapFocus(event, ref.current!); }}>
    <header>
      <h2 id={id}>{run.title}</h2>
      <button type="button" aria-label="Close transient results" onClick={close}>×</button>
    </header>
    <div className="transfer-controls">
      {outputs.size > 1 ? <label>Output <select value={output} onChange={event => { setOutput(event.target.value); setStart(0); }}>
        {[...outputs.keys()].map(name => <option key={name}>{name}</option>)}
      </select></label> : <span>{output}</span>}
      <span>{rows.length} {rows.length === 1 ? "sample" : "samples"} · {engineeringReading(rows[0][0], "s")}
        {rows.length > 1 && " – " + engineeringReading(rows[rows.length - 1][0], "s")}</span>
      <span className="toolbar-spacer" />
      {(["Curves", "Table"] as const).map(item => <button key={item} type="button"
        aria-pressed={mode === item} onClick={() => setMode(item)}>{item}</button>)}
    </div>
    {data.omitted?.length ? <div role="status" className="transfer-controls">
      Line response unbounded at {data.omitted.slice(0, 3).map(time => engineeringReading(time, "s")).join(", ")}
      {data.omitted.length > 3 ? ` and ${data.omitted.length - 3} more times` : ""}.
      {" "}Use a finite rise or fall time to include these samples.
    </div> : null}
    <RunResults key={output + start} run={run} mode={mode}
      axisLabels={{ xLabel: "Time [s]", yLabel: output + " [" + unit + "]" }} />
    <footer>
      {mode === "Table" ? <span>Table units · Time [s] · {output} [{unit}]</span>
        : <span>{output === "Voltages" ? "Node voltages are relative to node 0." : "Positive source current enters the positive terminal."}</span>}
      <span className="toolbar-spacer" />
      {family.length > PAGE && <>
        <button type="button" disabled={start === 0} onClick={() => setStart(start - PAGE)}>Previous curves</button>
        <span>{start + 1}–{Math.min(start + PAGE, family.length)} of {family.length}</span>
        <button type="button" disabled={start + PAGE >= family.length} onClick={() => setStart(start + PAGE)}>Next curves</button>
      </>}
      <button type="button" className="primary" onClick={close}>Close</button>
    </footer>
  </dialog>;
}
