import { useId, useMemo, useState } from "react";
import type { AnalysisRun } from "../analysis";
import { engineeringReading } from "../analysis-results/axes";
import { RunResults } from "../analysis-results/RunResults";
import { trapFocus, useModal } from "../shared/modal";
import type { TransferReply } from "./types";

type Data = Extract<TransferReply, { type: "results" }>;
const PAGE = 8;

function unit(name: string) { return name === "TEMP" ? "°C" : /^i/i.test(name) ? "A" : /^r/i.test(name) ? "Ω" : "V"; }

function curveLabel(name: string, exact = false)
{
  return name.replace(/\[([^=\]]+)=([^ \]]+)/, (_, source: string, value: string) =>
    "[" + source + " = " + (exact || source === "TEMP" ? value + " " + unit(source) : engineeringReading(Number(value), unit(source))));
}

function outputs(columns: string[])
{
  const groups = new Map<string, number[]>();
  for (let i = 1; i < columns.length; ++i)
  {
    const name = columns[i].split(" [", 1)[0];
    const indexes = groups.get(name);
    if (indexes) { indexes.push(i); }
    else { groups.set(name, [i]); }
  }
  return groups;
}

export function TransferResults({ data, close }: { data: Data; close: () => void })
{
  const ref = useModal();
  const id = useId();
  const groups = useMemo(() => outputs(data.columns), [data.columns]);
  const names = [...groups.keys()];
  const [output, setOutput] = useState(() => names.find(name => /^V\((?:out|output|vout)\)$/i.test(name)) ?? names[0]);
  const [mode, setMode] = useState<"Curves" | "Table">("Curves");
  const [start, setStart] = useState(0);
  const family = groups.get(output)!;
  // Limit rendering work on wide nested sweeps. Every sample remains available.
  const run = useMemo<AnalysisRun>(() =>
  {
    const keys = [0, ...family.slice(start, start + PAGE)];
    const columns = keys.map(i => data.columns[i]);
    if (/^r/i.test(columns[0]) || columns[0] === "TEMP") { columns[0] += " (" + unit(columns[0]) + ")"; }
    const labels = columns.map(name => curveLabel(name));
    // Keep distinct setpoints distinguishable when six digits round alike.
    return { title: "DC Transfer Characteristic", engine: "TIARA", domain: "sweep", summary: output,
      table: { columns: new Set(labels).size === labels.length ? labels : columns.map(name => curveLabel(name, true)), rows: data.rows.map(row => keys.map(i => row[i])) } };
  }, [data, output, family, start]);
  return <dialog ref={ref} className="workbench-dialog netlist-transfer" aria-labelledby={id}
    onCancel={event => { event.preventDefault(); close(); }}
    onKeyDown={event => { event.stopPropagation(); trapFocus(event, ref.current!); }}>
    <header>
      <h2 id={id}>DC Transfer Characteristic</h2>
      <button type="button" aria-label="Close transfer results" onClick={close}>×</button>
    </header>
    <div className="transfer-controls">
      <label>Output <select value={output} onChange={event => { setOutput(event.target.value); setStart(0); }}>
        {names.map(name => <option key={name}>{name}</option>)}
      </select></label>
      <span>{data.rows.length} {data.rows.length === 1 ? "sample" : "samples"} · {family.length} {family.length === 1 ? "curve" : "curves"}</span>
      <span className="toolbar-spacer" />
      {(["Curves", "Table"] as const).map(item => <button key={item} type="button"
        aria-pressed={mode === item} onClick={() => setMode(item)}>{item}</button>)}
    </div>
    <RunResults key={output + ":" + start} run={run} mode={mode}
      axisLabels={{ xLabel: data.columns[0] + " (" + unit(data.columns[0]) + ")", yLabel: output + " (" + unit(output) + ")" }} />
    <footer>
      <span>{data.columns[0]} ({unit(data.columns[0])}) · {output} ({unit(output)})</span>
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
