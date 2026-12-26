import { useState } from "react";
import { PanelKey } from "./controls/PanelControls";
import { readingText } from "./controls/units";
import { downloadCsv } from "./csv";
import { tickSeconds, type Tick } from "./powerClock";
import type { PowerControl } from "./powerTypes";
import "./supply-recorder.css";

const quantities = {
  voltage: ["Voltage", "volts", "V"],
  current: ["Current", "amperes", "A"],
  power: ["Power", "watts", "W"],
} as const;
type Quantity = keyof typeof quantities;
type Sample = { seconds: number; atPs?: Tick; channels: { volts: number; amperes: number; watts: number }[] };
type Window = { channel: number; quantity: Quantity; startSeconds: number; endSeconds: number };
type Analysis = Window & { count: number; mean: number; variance: number; minimum: number; maximum: number; range: number };
export type RecorderControl = { start: number } | "stop" | "clear" | { analyze: Window };
export interface RecorderReport
{
  running: boolean;
  periodSeconds: number;
  stop: "manual" | "full" | "clockLimit" | null;
  samples: Sample[];
  analysis: Analysis | null;
}
type Props = { recorder?: RecorderReport; send: (action: PowerControl) => Promise<void> };
type Point = { seconds: number; atPs?: Tick; value: number };

const idle: RecorderReport = { running: false, periodSeconds: 1, stop: null, samples: [], analysis: null };

function download(samples: Sample[])
{
  const timed = samples.some(row => row.atPs !== undefined);
  downloadCsv("supply-record.csv", "elapsed_s,channel,volts,amperes,watts" + (timed ? ",time_ps,time_s" : ""),
    samples.flatMap(row =>
    {
      const time = row.atPs === undefined ? ["", ""] : [row.atPs, tickSeconds(row.atPs)];
      return row.channels.map((p, index) => [row.seconds, index + 1, p.volts, p.amperes, p.watts, ...(timed ? time : [])]);
    }));
}

function Graph({ points, index, unit, label }: { points: Point[]; index: number; unit: string; label: string })
{
  const values = points.map(p => p.value);
  const low = Math.min(...values);
  const high = Math.max(...values);
  const pad = (high - low || Math.abs(high) || 1) * 0.1;
  const first = points[0].seconds;
  const span = points.at(-1)!.seconds - first;
  const x = (i: number) => span ? 4 + 392 * (points[i].seconds - first) / span : 200;
  const y = (v: number) => 120 * ((high - v + pad) / (high - low + 2 * pad));
  return <div className="recorder-graph">
    <div><span>{readingText(high + pad, unit)}</span><b>{label}</b></div>
    <svg role="img" aria-label={label + " versus elapsed time"} viewBox="0 0 400 120" preserveAspectRatio="none">
      <polyline fill="none" stroke="currentColor" strokeWidth="2"
        points={values.map((v, i) => x(i) + "," + y(v)).join(" ")} />
      <line x1={x(index)} x2={x(index)} y1="0" y2="120" stroke="#e1eff8" strokeDasharray="3 4" />
      {values.length <= 64 && values.map((v, i) => <circle key={i} cx={x(i)} cy={y(v)} r="2.8" fill="currentColor" />)}
      <circle cx={x(index)} cy={y(values[index])} r="4" fill="white" />
    </svg>
    <div><span>{readingText(low - pad, unit)}</span><span>{points[0].seconds} – {points.at(-1)!.seconds} s</span></div>
  </div>;
}

function Table({ points, index, unit, label }: { points: Point[]; index: number; unit: string; label: string })
{
  const first = Math.max(0, Math.min(points.length - 5, index - 2));
  return <table aria-label="Recorded samples">
    <thead><tr><th>Sample</th><th>Elapsed (s)</th><th>{label} ({unit})</th></tr></thead>
    <tbody>{points.slice(first, first + 5).map((row, i) =>
      <tr key={row.seconds} aria-current={first + i === index}>
        <td>{first + i + 1}</td><td>{row.seconds}</td><td>{Number(row.value.toPrecision(10))}</td>
      </tr>)}</tbody>
  </table>;
}

function Analyzer({ report, send }: { report: RecorderReport; send: Props["send"] })
{
  const { samples, analysis } = report;
  const [channel, select] = useState(analysis?.channel ?? 1);
  const [quantity, choose] = useState<Quantity>(analysis?.quantity ?? "voltage");
  const [start, setStart] = useState(String(analysis?.startSeconds ?? samples[0].seconds));
  const [end, setEnd] = useState(String(analysis?.endSeconds ?? samples.at(-1)!.seconds));
  const [table, showTable] = useState(false);
  const [position, move] = useState(0);
  const [name, property, unit] = quantities[quantity];
  const label = "CH" + channel + " " + name;
  const startSeconds = Number(start);
  const endSeconds = Number(end);
  const valid = Number.isInteger(startSeconds) && Number.isInteger(endSeconds)
    && startSeconds >= samples[0].seconds && endSeconds <= samples.at(-1)!.seconds && startSeconds <= endSeconds;
  const points = valid ? samples.filter(row => row.seconds >= startSeconds && row.seconds <= endSeconds)
    .map(row => ({ seconds: row.seconds, atPs: row.atPs, value: row.channels[channel - 1][property] })) : [];
  const index = Math.min(points.length - 1, position);
  const current = points[index];
  const time = current?.atPs === undefined ? "" : "t = " + tickSeconds(current.atPs) + " s";
  const result = analysis?.channel === channel && analysis.quantity === quantity
    && analysis.startSeconds === startSeconds && analysis.endSeconds === endSeconds ? analysis : null;
  const view = { points, unit, label, index };
  return <>
    <div className="recorder-grid">
      <label>Channel<select value={channel} onChange={event => select(Number(event.target.value))}>
        {[1, 2, 3].map(n => <option key={n} value={n}>CH{n}</option>)}
      </select></label>
      <label>Quantity<select value={quantity} onChange={event => choose(event.target.value as Quantity)}>
        {Object.entries(quantities).map(([id, [title]]) => <option key={id} value={id}>{title}</option>)}
      </select></label>
      <label>Start (s)<input type="number" min={samples[0].seconds} max={samples.at(-1)!.seconds} value={start}
        onChange={event => { setStart(event.target.value); move(0); }} /></label>
      <label>End (s)<input type="number" min={samples[0].seconds} max={samples.at(-1)!.seconds} value={end}
        onChange={event => { setEnd(event.target.value); move(0); }} /></label>
    </div>
    <div className="power-keys">
      <PanelKey pressed={!table} onPress={() => showTable(false)}>Graph</PanelKey>
      <PanelKey pressed={table} onPress={() => showTable(true)}>Table</PanelKey>
      <PanelKey disabled={!current} onPress={() => send({ recorder: { analyze: { channel, quantity, startSeconds, endSeconds } } })}>
        Analyze
      </PanelKey>
    </div>
    {!current ? <small role="alert">Choose whole seconds from {samples[0].seconds} to {samples.at(-1)!.seconds} containing at least one sample.</small> :
      <div className="recorder-display" data-channel={channel}>
        {table ? <Table {...view} /> : <Graph {...view} />}
        <div className="recorder-cursor">
          <span>{current.seconds} s · {readingText(current.value, unit)}</span>
          <input type="range" min={0} max={points.length - 1} aria-label="Current sample" value={index}
            aria-valuetext={[current.seconds + " s", readingText(current.value, unit), time].filter(Boolean).join(", ")}
            onChange={event => move(Number(event.target.value))} />
        </div>
        {time && <small>{time}</small>}
        {result && <div className="recorder-stats" role="status">
          <span>Mean <b>{readingText(result.mean, unit)}</b></span>
          <span>Variance <b>{Number(result.variance.toPrecision(7))} {unit}²</b></span>
          <span>Range <b>{readingText(result.range, unit)}</b></span>
          <span>{result.count} samples · {readingText(result.minimum, unit)} to {readingText(result.maximum, unit)}</span>
        </div>}
      </div>}
  </>;
}

export function SupplyRecorder({ recorder = idle, send }: Props)
{
  const { samples, periodSeconds, running, stop } = recorder;
  const [draft, setDraft] = useState(String(periodSeconds));
  const period = Number(draft);
  const valid = Number.isInteger(period) && period >= 1 && period <= 99999;
  const ready = samples.length > 0;
  return <div className="supply-recorder">
    <div className="power-keys">
      <label>Period (s)<input type="number" min={1} max={99999} disabled={running || ready}
        aria-invalid={!valid} value={running || ready ? periodSeconds : draft} onChange={event => setDraft(event.target.value)} /></label>
      <PanelKey disabled={!running && (!valid || ready)}
        onPress={() => send({ recorder: running ? "stop" : { start: period } })}>
        {running ? "Stop recorder" : "Start recorder"}
      </PanelKey>
      <PanelKey disabled={!ready || running} onPress={() => download(samples)}>Export record</PanelKey>
      <PanelKey disabled={running || !ready} onPress={() => send({ recorder: "clear" })}>Clear record</PanelKey>
    </div>
    <div className="recorder-summary">
      <strong>{running ? "Recording" : stop === "full" ? "Memory full" : ready ? "Stopped" : "Ready"}</strong>
      <span>{samples.length} / 2048 samples · {samples.at(-1)?.seconds ?? 0} s</span>
    </div>
    {!valid && <small role="alert">Enter a whole period from 1 to 99999 seconds.</small>}
    {stop === "clockLimit" && <small role="alert">The next sample exceeds the simulation clock. Recording stopped.</small>}
    {ready && !running ? <Analyzer report={recorder} send={send} /> :
      <small>All three channels are sampled together every period. Disabled outputs read zero.
        {running && " Stop the recorder to analyze the samples."}</small>}
  </div>;
}
