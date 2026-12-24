import { useState } from "react";
import { proteusTransient } from "../bridge";
import { parseQuantity } from "../instruments/controls/units";
import { analogSelection, type AnalysisProps } from "./OperatingPoint";
import { TimePlot } from "./TimePlot";

type Waveform =
  | { kind: "constant"; value: number }
  | { kind: "sine"; offset: number; peak: number; frequency: number }
  | { kind: "pulse"; low: number; high: number; delay: number; rise: number; width: number; fall: number; period: number };

export interface Timing
{
  source: number;
  output: number;
  waveform: Waveform;
  stop: number;
  intervals: number;
  method: "trapezoidal" | "backwardEuler";
  zeroStorage: boolean;
}

const defaults = { value: "5 V", offset: "0 V", peak: "1 V", frequency: "1 kHz",
  low: "0 V", high: "5 V", delay: "200 µs", rise: "50 µs", width: "400 µs", fall: "50 µs", period: "1 ms" };
type Fields = typeof defaults;

function signal(kind: string, fields: Fields, unit: string): Waveform
{
  const read = (key: keyof Fields, suffix = unit) => parseQuantity(fields[key], suffix) ?? NaN;
  if (kind === "constant") { return { kind, value: read("value") }; }
  if (kind === "sine") { return { kind, offset: read("offset"), peak: read("peak"), frequency: read("frequency", "Hz") }; }
  return { kind: "pulse", low: read("low"), high: read("high"), delay: read("delay", "s"),
    rise: read("rise", "s"), width: read("width", "s"), fall: read("fall", "s"), period: read("period", "s") };
}

function problem({ waveform: w, stop, intervals }: Timing)
{
  if (!(stop > 0)) { return "Enter a positive duration."; }
  if (!Number.isInteger(intervals) || intervals < 2 || intervals > 10000) { return "Enter 2 to 10,000 intervals."; }
  if (Object.values(w).some(n => typeof n === "number" && !Number.isFinite(n))) { return "Check waveform values and units."; }
  if (w.kind === "pulse")
  {
    if (w.delay < 0 || w.rise <= 0 || w.width <= 0 || w.fall <= 0)
    {
      return "Use positive edge times, high time and a nonnegative delay.";
    }
    if (w.rise + w.width + w.fall > w.period * (1 + 16 * Number.EPSILON)) { return "Fit the rise, high time and fall inside one period."; }
  }
  if (w.kind === "sine")
  {
    if (w.peak < 0 || w.frequency <= 0) { return "Use a nonnegative peak and positive frequency."; }
    if (w.frequency * stop * 4 > intervals) { return "Allow at least four intervals per cycle."; }
  }
  return "";
}

export function Transient(props: AnalysisProps)
{
  const [source, setSource] = useState<number>();
  const [output, setOutput] = useState<number>();
  const [duration, setDuration] = useState("3 ms");
  const [count, setCount] = useState("600");
  const [zeroStorage, setZeroStorage] = useState(false);
  const [method, setMethod] = useState<Timing["method"]>("trapezoidal");
  const [kind, setKind] = useState("pulse");
  const [volts, setVolts] = useState(defaults);
  const [amps, setAmps] = useState({ ...defaults, low: "0 A", high: "1 mA", value: "1 mA", offset: "0 A", peak: "1 mA" });
  const selection = analogSelection(props, source, output);
  if (!selection) { return null; }
  const { sources, outputs, input, target } = selection;
  const { models, drives, wipers, netName } = props;
  const unit = input.current ? "A" : "V";
  const fields = input.current ? amps : volts;
  const setFields = input.current ? setAmps : setVolts;
  const field = (key: keyof Fields, label: string) => <label>{label}
    <input value={fields[key]} onChange={event => setFields({ ...fields, [key]: event.target.value })} />
  </label>;
  const timing = { source: input.index, output: target, waveform: signal(kind, fields, unit),
    stop: parseQuantity(duration, "s") ?? NaN, intervals: Number(count), method, zeroStorage };
  return <details className="proteus-logic proteus-transient">
    <summary>Transient analysis</summary>
    <div className="proteus-ac-setup">
      <label>Transient source
        <select value={input.index} onChange={event => setSource(Number(event.target.value))}>
          {sources.map(s => <option key={s.index} value={s.index}>{s.reference}</option>)}
        </select>
      </label>
      <label>Measure net
        <select value={target} onChange={event => setOutput(Number(event.target.value))}>
          {outputs.map(i => <option key={i} value={i}>{netName(i)}</option>)}
        </select>
      </label>
      <label>Duration<input value={duration} onChange={event => setDuration(event.target.value)} /></label>
      <label>Intervals<input type="number" min="2" max="10000" value={count} onChange={event => setCount(event.target.value)} /></label>
      <label>Initial state
        <select value={zeroStorage ? "zero" : "bias"} onChange={event => setZeroStorage(event.target.value === "zero")}>
          <option value="bias">DC bias</option><option value="zero">Zero storage</option>
        </select>
      </label>
      <label>Integration
        <select value={method} onChange={event => setMethod(event.target.value === "trapezoidal" ? "trapezoidal" : "backwardEuler")}>
          <option value="trapezoidal">Trapezoidal</option><option value="backwardEuler">Backward Euler</option>
        </select>
      </label>
    </div>
    <div className="proteus-ac-setup">
      <label>Waveform ({unit})
        <select value={kind} onChange={event => setKind(event.target.value)}>
          <option value="pulse">Pulse</option><option value="sine">Sine</option><option value="constant">Constant</option>
        </select>
      </label>
      {kind === "constant" && field("value", "Level")}
      {kind === "sine" && <>{field("offset", "Offset")}{field("peak", "Peak")}{field("frequency", "Frequency")}</>}
      {kind === "pulse" && <>{field("low", "Low")}{field("high", "High")}{field("delay", "Delay")}
        {field("rise", "Rise")}{field("width", "High time")}{field("fall", "Fall")}{field("period", "Period")}</>}
    </div>
    <TimeRun key={JSON.stringify([models, drives, wipers, input.index, target, duration, count, zeroStorage, method, kind, fields])}
      {...props} timing={timing} unit={unit} reason={selection.reason || problem(timing)} />
  </details>;
}

function TimeRun({ report, models, drives, wipers, timing, unit, reason, net, trace }:
  AnalysisProps & { timing: Timing; unit: string; reason: string })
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
      const result = await proteusTransient(report.session, models, drives, wipers, timing);
      if (!Array.isArray(result)) { throw new Error("Missing transient data."); }
      const steps = result.length - (timing.zeroStorage ? 0 : 1);
      if (steps < timing.intervals || steps > 10000 ||
        Math.abs(result[result.length - 1][0] - timing.stop) > 4 * Number.EPSILON * timing.stop ||
        (timing.zeroStorage ? result[0][0] <= 0 : result[0][0] !== 0) ||
        result.some(([t, drive, v], i) => ![t, drive, v].every(Number.isFinite) || (i > 0 && t <= result[i - 1][0])))
      {
        throw new Error("Missing or invalid transient samples.");
      }
      setRows(result);
    }
    catch (e) { setError(String(e)); }
    finally { setBusy(false); }
  }
  return <>
    <div className="proteus-drive">
      <button type="button" disabled={busy || !!reason} onClick={() => void run()}>{busy ? "Simulating…" : "Run transient"}</button>
      <span>{reason || (timing.zeroStorage ? "Zero initial charge and flux · first sample after 0 s" : "DC bias from the waveform at 0 s")}</span>
      <button type="button" aria-pressed={net === timing.output} onClick={() => trace(timing.output)}>Trace net #{timing.output + 1}</button>
    </div>
    {error && <p role="alert" className="proteus-gap">{error}</p>}
    {!!rows.length && <TimePlot rows={rows} unit={unit} />}
  </>;
}
