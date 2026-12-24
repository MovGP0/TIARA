import { useState } from "react";
import { proteusAcSweep } from "../bridge";
import { parseQuantity } from "../instruments/controls/units";
import { analogSelection, type AnalysisProps } from "./OperatingPoint";
import { SweepPlot } from "./SweepPlot";

export interface Sweep
{
  source: number;
  output: number;
  start: number;
  stop: number;
  points: number;
  logarithmic: boolean;
}

export function AcSweep(props: AnalysisProps)
{
  const { drives, wipers, models, netName } = props;
  const [source, setSource] = useState<number>();
  const [output, setOutput] = useState<number>();
  const [low, setLow] = useState("10 Hz");
  const [high, setHigh] = useState("10 MHz");
  const [count, setCount] = useState("121");
  const [logarithmic, setLogarithmic] = useState(true);
  const selection = analogSelection(props, source, output);
  if (!selection) { return null; }
  const { sources, outputs, input, target } = selection;
  const start = parseQuantity(low, "Hz") ?? 0;
  const stop = parseQuantity(high, "Hz") ?? 0;
  const points = Number(count);
  const reason = selection.reason || (
    !(start > 0 && stop > start && Number.isFinite(stop * 2 * Math.PI)) ? "Enter positive, increasing frequencies." :
    !Number.isInteger(points) || points < 2 || points > 1001 ? "Enter 2 to 1001 points." : "");
  const sweep = { source: input.index, output: target, start, stop, points, logarithmic };
  return <details className="proteus-logic proteus-ac">
    <summary>AC sweep</summary>
    <div className="proteus-ac-setup">
      <label>AC source
        <select value={input.index} onChange={event => setSource(Number(event.target.value))}>
          {sources.map(s => <option key={s.index} value={s.index}>{s.reference}</option>)}
        </select>
      </label>
      <label>Output net
        <select value={target} onChange={event => setOutput(Number(event.target.value))}>
          {outputs.map(i => <option key={i} value={i}>{netName(i)}</option>)}
        </select>
      </label>
      <label>Start frequency<input value={low} onChange={event => setLow(event.target.value)} /></label>
      <label>Stop frequency<input value={high} onChange={event => setHigh(event.target.value)} /></label>
      <label>Points<input type="number" min="2" max="1001" value={count} onChange={event => setCount(event.target.value)} /></label>
      <label>Spacing
        <select value={logarithmic ? "log" : "linear"} onChange={event => setLogarithmic(event.target.value === "log")}>
          <option value="log">Logarithmic</option><option value="linear">Linear</option>
        </select>
      </label>
    </div>
    <SweepRun key={JSON.stringify([models, drives, wipers, input.index, target, low, high, count, logarithmic])}
      {...props} sweep={sweep} current={input.current} reason={reason} />
  </details>;
}

// Any change to the requested sweep or its confirmed bindings unmounts
// this instance. Even a late rejection after an edit and revert is isolated.
function SweepRun({ report, models, drives, wipers, net, trace, sweep, current, reason }:
  AnalysisProps & { sweep: Sweep; current: boolean; reason: string })
{
  const [rows, setRows] = useState<[number, number, number][]>([]);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  async function run()
  {
    setBusy(true);
    setRows([]);
    setError("");
    try
    {
      const result = await proteusAcSweep(report.session, models, drives, wipers, sweep);
      if (result.length !== sweep.points || result[0][0] !== sweep.start || result.at(-1)?.[0] !== sweep.stop ||
        result.some(([hz, re, im], i) => !Number.isFinite(hz) || !Number.isFinite(Math.hypot(re, im)) ||
          (i > 0 && hz <= result[i - 1][0])))
      {
        throw new Error("Missing or invalid AC samples.");
      }
      setRows(result);
    }
    catch (e) { setError(String(e)); }
    finally { setBusy(false); }
  }
  return <>
    <div className="proteus-drive">
      <button type="button" disabled={busy || !!reason} onClick={() => void run()}>{busy ? "Sweeping…" : "Run AC sweep"}</button>
      <span>{reason || (current ? "1 A in the selected direction · DC bias retained" : "1 V small signal · DC bias retained")}</span>
      <button type="button" aria-pressed={net === sweep.output} onClick={() => trace(sweep.output)}>Trace net #{sweep.output + 1}</button>
    </div>
    {error && <p role="alert" className="proteus-gap">{error}</p>}
    {!!rows.length && <SweepPlot rows={rows} current={current} />}
  </>;
}
