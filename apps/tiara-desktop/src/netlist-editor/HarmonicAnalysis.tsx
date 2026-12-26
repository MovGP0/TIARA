import { useId, useMemo, useState } from "react";
import type { AnalysisRun, PhasorVector, TransientSettings } from "../analysis";
import { engineeringReading } from "../analysis-results/axes";
import { RunResults } from "../analysis-results/RunResults";
import { trapFocus, useModal } from "../shared/modal";
import "./harmonic-analysis.css";

type Tones = {
  kind: "acMultisine"; source?: string | null; output?: string | null; startFrequency?: string; endFrequency?: string;
  points?: string; sweepType?: "linear" | "logarithmic"; amplitude?: string; cycles?: number; settling?: string;
  startingPoint?: TransientSettings["startingPoint"]; impulseWidth?: string | null;
};
export type HarmonicSettings = Tones | { kind: "acVectorDiagram"; frequency?: string | null }
  | { kind: "acTimeFunction"; frequency?: string | null; cycles?: number | null };
type Result = { type: "phasors"; frequency: number; vectors: PhasorVector[] }
  | { type: "waveforms"; frequency: number; columns: string[]; rows: number[][] }
  | { type: "response"; rows: number[][] };
export type HarmonicReport = HarmonicSettings & { sources: string[]; nodes: string[]; result: Result | null };
type Props = {
  data: HarmonicReport;
  busy: boolean;
  run: (settings: HarmonicSettings) => Promise<string>;
  close: () => void;
};

const titles = { acVectorDiagram: "Phasor Diagram", acTimeFunction: "AC Time Function", acMultisine: "AC Multisine Analysis" };

function ToneFields({ data }: { data: Extract<HarmonicReport, Tones> })
{
  return <>
    <label>Voltage source<select name="source" defaultValue={data.source ?? data.sources[0]} required>
      {data.sources.map(name => <option key={name}>{name}</option>)}
    </select></label>
    <label>Output node<select name="output" defaultValue={data.output ?? data.nodes.at(-1)} required>
      {data.nodes.map(name => <option key={name}>{name}</option>)}
    </select></label>
    <label>Start frequency [Hz]<input name="startFrequency" defaultValue={data.startFrequency} required /></label>
    <label>End frequency [Hz]<input name="endFrequency" defaultValue={data.endFrequency} required /></label>
    <label>Tones<input type="number" min={2} max={64} name="points" defaultValue={data.points} required /></label>
    <label>Spacing<select name="sweepType" defaultValue={data.sweepType}>
      <option value="linear">Linear</option><option value="logarithmic">Logarithmic</option>
    </select></label>
    <label>Peak amplitude [V]<input name="amplitude" defaultValue={data.amplitude} required /></label>
    <label>Cycles at start frequency<input name="cycles" type="number" min={1} max={128} defaultValue={data.cycles} required /></label>
    <label>Settling time [s]<input name="settling" defaultValue={data.settling} required /></label>
    <label>Starting point<select name="startingPoint" defaultValue={data.startingPoint}>
      <option value="calculateOperatingPoint">Operating point</option>
      <option value="zeroInitialValues">Zero initial values</option>
      <option value="useInitialConditions">Initial conditions</option>
    </select></label>
    <label>Impulse width [s]<input name="impulseWidth" placeholder="Optional" defaultValue={data.impulseWidth ?? ""} /></label>
    <p>Leave the width blank for a sum of tones. Each tone must complete a whole number of cycles in the measurement window.</p>
  </>;
}

function request(kind: HarmonicSettings["kind"], form: FormData): HarmonicSettings
{
  const field = (name: string) => String(form.get(name) ?? "").trim();
  const frequency = field("frequency");
  const cycles = Number(field("cycles"));
  if (kind === "acVectorDiagram") { return { kind, frequency }; }
  if (kind === "acTimeFunction") { return { kind, frequency, cycles }; }
  return {
    kind, source: field("source"), output: field("output"), startFrequency: field("startFrequency"),
    endFrequency: field("endFrequency"), points: field("points"), amplitude: field("amplitude"), cycles,
    sweepType: field("sweepType") as Tones["sweepType"], settling: field("settling"),
    startingPoint: field("startingPoint") as Tones["startingPoint"], impulseWidth: field("impulseWidth") || null,
  };
}

function Setup({ data, busy, run, close }: Props)
{
  const ref = useModal();
  const id = useId();
  const [error, setError] = useState("");
  return <dialog ref={ref} className="workbench-dialog" aria-labelledby={id}
    onCancel={e => { e.preventDefault(); close(); }}
    onKeyDown={e => { e.stopPropagation(); trapFocus(e, ref.current!); }}>
    <header><h2 id={id}>{titles[data.kind]}</h2><button type="button" aria-label="Close settings" disabled={busy} onClick={close}>×</button></header>
    <form onSubmit={async e =>
    {
      e.preventDefault();
      if (!busy) { setError(await run(request(data.kind, new FormData(e.currentTarget)))); }
    }}>
      <fieldset className="netlist-harmonic-fields" disabled={busy}>
        {data.kind === "acMultisine" ? <ToneFields data={data} /> : <>
          <label>Frequency [Hz]<input name="frequency" defaultValue={data.frequency ?? "1k"} required /></label>
          {data.kind === "acTimeFunction" && <label>Cycles<input type="number" name="cycles" min={1} max={100} defaultValue={data.cycles ?? 2} required /></label>}
          <p>Node voltages use the peak AC values in the netlist, a cosine reference and node 0 as ground.</p>
        </>}
        {error && <p className="dialog-error" role="alert">{error}</p>}
      </fieldset>
      <footer><span className="toolbar-spacer" /><button type="button" disabled={busy} onClick={close}>Cancel</button>
        <button type="submit" disabled={busy} className="primary">{busy ? "Running…" : "Run"}</button></footer>
    </form>
  </dialog>;
}

function analysis(data: HarmonicReport, result: Result): AnalysisRun
{
  const common = { title: titles[data.kind], engine: "TIARA" };
  if (result.type === "phasors")
  {
    return { ...common, domain: "point", table: { columns: [], rows: [] },
      summary: engineeringReading(result.frequency, "Hz") + " · Peak voltage · Cosine reference",
      phasorDiagram: { frequency: result.frequency, basis: "cosine", vectors: result.vectors } };
  }
  if (result.type === "waveforms")
  {
    return { ...common, domain: "time", table: result,
      summary: engineeringReading(result.frequency, "Hz") + " · " + result.rows.length + " steady-state samples" };
  }
  const { rows } = result;
  const label = data.kind === "acMultisine" ? "V(" + data.output + ") / " + data.source : "";
  const columns = ["Frequency [Hz]", "Gain [V/V]", "Phase [°]"];
  return { ...common, domain: "frequency", table: { columns, rows }, summary: label + " · " + rows.length + " tones",
    plots: [1, 2].map(index => ({
      title: columns[index], xLabel: columns[0], yLabel: columns[index], frequencyTicks: true,
      logarithmic: data.kind === "acMultisine" && data.sweepType === "logarithmic",
      curves: [{ name: label, points: rows.map(row => [row[0], row[index]]) }],
    })) };
}

function Results({ data, result, close, edit }: Pick<Props, "data" | "close"> & { result: Result; edit: () => void })
{
  const ref = useModal();
  const id = useId();
  const [mode, setMode] = useState<"Curves" | "Table">("Curves");
  const run = useMemo(() => analysis(data, result), [data, result]);
  return <dialog ref={ref} className="workbench-dialog netlist-transfer" aria-labelledby={id}
    onCancel={e => { e.preventDefault(); close(); }}
    onKeyDown={e => { e.stopPropagation(); trapFocus(e, ref.current!); }}>
    <header><h2 id={id}>{run.title}</h2><button type="button" aria-label="Close analysis" onClick={close}>×</button></header>
    <div className="transfer-controls">
      <span>{run.summary}</span><span className="toolbar-spacer" />
      {(["Curves", "Table"] as const).map(item => <button key={item} type="button" aria-pressed={mode === item}
        onClick={() => setMode(item)}>{item === "Curves" && run.phasorDiagram ? "Diagram" : item}</button>)}
    </div>
    <RunResults run={run} mode={mode} axisLabels={run.domain === "time" ? { xLabel: "Time [s]", yLabel: "Voltage [V]" } : undefined} />
    <footer><span>Voltages relative to node 0</span><span className="toolbar-spacer" />
      <button type="button" onClick={edit}>Settings</button>
      <button type="button" onClick={close} className="primary">Close</button></footer>
  </dialog>;
}

export function HarmonicAnalysis(props: Props)
{
  const [editing, setEditing] = useState<HarmonicReport | null>(null);
  const { data } = props;
  return data.result && editing !== data
    ? <Results data={data} result={data.result} close={props.close} edit={() => setEditing(data)} />
    : <Setup {...props} />;
}
