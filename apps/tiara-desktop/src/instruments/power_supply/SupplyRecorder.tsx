import { useState } from "react";
import { Rsx } from "../Rsx";
import { readingText } from "../controls/units";
import { downloadCsv } from "../csv";
import { tickSeconds, type Tick } from "../powerClock";
import type { PowerControl } from "../powerTypes";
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

function graph(points: Point[], index: number, unit: string)
{
  const values = points.map(p => p.value);
  const low = Math.min(...values);
  const high = Math.max(...values);
  const pad = (high - low || Math.abs(high) || 1) * 0.1;
  const first = points[0].seconds;
  const span = points.at(-1)!.seconds - first;
  const x = (i: number) => span ? 4 + 392 * (points[i].seconds - first) / span : 200;
  const y = (v: number) => 120 * ((high - v + pad) / (high - low + 2 * pad));
  const trace = values.map((value, i) => [x(i), y(value)]);
  return { high: readingText(high + pad, unit), low: readingText(low - pad, unit),
    interval: first + " – " + points.at(-1)!.seconds + " s", trace: trace.map(p => p.join(",")).join(" "),
    dots: trace.length <= 64 ? trace : [], cursor: trace[index] };
}

type AnalyzerCommand =
  | { type: "SelectChannelCommand" | "MoveCursorCommand"; value: number }
  | { type: "SelectQuantityCommand"; value: Quantity }
  | { type: "StartCommand" | "EndCommand"; value: string }
  | { type: "DisplayCommand"; table: boolean } | { type: "AnalyzeCommand" };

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
  const first = Math.max(0, Math.min(points.length - 5, index - 2));
  function dispatch(command: AnalyzerCommand) {
    switch (command.type) {
      case "SelectChannelCommand": return select(command.value);
      case "SelectQuantityCommand": return choose(command.value);
      case "MoveCursorCommand": return move(command.value);
      case "StartCommand": setStart(command.value); return move(0);
      case "EndCommand": setEnd(command.value); return move(0);
      case "DisplayCommand": return showTable(command.table);
      case "AnalyzeCommand": return send({ recorder: { analyze: { channel, quantity, startSeconds, endSeconds } } });
    }
  }
  return <Rsx view="SupplyAnalysis" send={dispatch} snapshot={{
    channel, quantity, label, unit, start, end, lower: samples[0].seconds, upper: samples.at(-1)!.seconds, table,
    current: current && { time, elapsed: current.seconds, value: readingText(current.value, unit), index, total: points.length,
      graph: !table ? graph(points, index, unit) : null,
      rows: !table ? [] : points.slice(first, first + 5).map((p, i) =>
        ({ index: i + first, elapsed: p.seconds, value: String(Number(p.value.toPrecision(10))) })),
      result: result && { mean: readingText(result.mean, unit), variance: String(Number(result.variance.toPrecision(7))),
        range: readingText(result.range, unit), count: result.count,
        minimum: readingText(result.minimum, unit), maximum: readingText(result.maximum, unit) },
    },
  }} />;
}

type RecorderCommand = { type: "SetPeriodCommand"; value: string }
  | { type: "ToggleRecordingCommand" | "ExportRecordCommand" | "ClearRecordCommand" };

export function SupplyRecorder({ recorder = idle, send }: Props)
{
  const { samples, periodSeconds, running, stop } = recorder;
  const [draft, setDraft] = useState(String(periodSeconds));
  const period = Number(draft);
  const valid = Number.isInteger(period) && period >= 1 && period <= 99999;
  const ready = samples.length > 0;
  function dispatch(command: RecorderCommand) {
    switch (command.type) {
      case "SetPeriodCommand": return setDraft(command.value);
      case "ToggleRecordingCommand": return send({ recorder: running ? "stop" : { start: period } });
      case "ExportRecordCommand": return download(samples);
      case "ClearRecordCommand": return send({ recorder: "clear" });
    }
  }
  return <div className="supply-recorder"><Rsx view="SupplyRecorder" send={dispatch} snapshot={{
    running, valid, stop, period: running || ready ? String(periodSeconds) : draft,
    count: samples.length, elapsed: samples.at(-1)?.seconds ?? 0,
  }} />
    {ready && !running && <Analyzer report={recorder} send={send} />}
  </div>;
}
