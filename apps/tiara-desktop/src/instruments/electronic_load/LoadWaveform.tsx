import { useState } from "react";
import { Rsx } from "../Rsx";
import { readingText } from "../controls/units";
import { downloadCsv } from "../csv";
import { LoadField } from "../LoadField";
import type { LoadSettings } from "../powerTypes";
import { tickPs, tickSeconds, tickReading, toTick, type Tick } from "../powerClock";
import "./load-waveform.css";

type Sample = { atPs: Tick; volts: number; amperes: number; gap: boolean };
type Data = "current" | "voltage" | "power" | "resistance";
type View = { mode: "roll" | "fast"; seconds: number; quantity: Data };
export type WaveformPanel = View & { enabled: boolean; paused: boolean; samples: Sample[] };
export type WaveformControl = { enabled: boolean } | { paused: boolean } | { view: View };

const units = { current: "A", voltage: "V", resistance: "Ω", power: "W" };


function resistance({ volts, amperes }: Sample)
{
  const ohms = volts / amperes;
  return Number.isFinite(ohms) ? ohms : null;
}

function measured(point: Sample, data: Data)
{
  switch (data)
  {
    case "current": return point.amperes;
    case "voltage": return point.volts;
    case "resistance": return resistance(point);
    case "power": return point.volts * point.amperes;
  }
}

function capture(samples: Sample[])
{
  downloadCsv("load-waveform.csv", "time_ps,time_s,volts,amperes,watts,ohms,gap",
    samples.map(p => [p.atPs, tickSeconds(p.atPs), p.volts, p.amperes, p.volts * p.amperes, resistance(p) ?? "", Number(p.gap)]));
}

function time(seconds: number)
{
  if (seconds >= 7200) { return Number((seconds / 3600).toPrecision(4)) + " h"; }
  if (seconds >= 120) { return Number((seconds / 60).toPrecision(4)) + " min"; }
  return readingText(seconds, "s");
}

function trace({ samples, quantity, seconds, cursor }: WaveformPanel & { cursor: number })
{
  const end = tickPs(samples.at(-1)?.atPs ?? 0);
  const position = (point: Sample) => 432 - Number(end - tickPs(point.atPs)) / (seconds * 1e12) * 360;
  const values = samples.map(p => measured(p, quantity));
  const finite = values.filter(v => v != null);
  const low = Math.min(0, ...finite);
  const high = Math.max(0, ...finite) || (low < 0 ? 0 : 1);
  const path: string[] = [];
  let previous = false;
  const markers: [number, number][] = [];
  samples.forEach((point, index) =>
  {
    const value = values[index];
    if (value == null) { previous = false; return; }
    const x = position(point);
    const y = 116 - (value - low) / (high - low) * 100;
    const connected = previous && !point.gap;
    path.push((connected ? "L" : "M") + x.toFixed(2) + "," + y.toFixed(2));
    // An isolated move draws no stroke. Mark a single-point segment
    // explicitly, including resistance samples between zero currents.
    if (index === samples.length - 1 || (!connected && (values[index + 1] == null || samples[index + 1]?.gap)))
    {
      markers.push([x, y]);
    }
    previous = true;
  });
  return { path: path.join(" "), markers, duration: time(seconds), half: time(seconds/2),
    labels: [high, (high+low)/2, low].map(v => readingText(v, units[quantity])),
    cursor: samples[cursor] && position(samples[cursor]) };
}

type WaveCommand = { type: "EnableCommand" | "PauseCommand" | "CaptureCommand" }
  | { type: "QuantityCommand"; quantity: Data }
  | { type: "ModeCommand"; fast: boolean }
  | { type: "TimeCommand"; seconds: number };

function waveDisplay(waveform: WaveformPanel, picked: Tick | null)
{
  const { samples, paused, mode, quantity } = waveform;
  const found = picked === null ? -1 : samples.findIndex(p => p.atPs === picked);
  const index = found < 0 ? samples.length - 1 : found;
  const current = samples[index];
  const value = current && measured(current, quantity);
  const previous = samples[index - 1];
  const delta = previous ? toTick(tickPs(current.atPs) - tickPs(previous.atPs)) : null;
  const label = current ? tickSeconds(current.atPs) + " s · " +
    (value == null ? "—" : readingText(value, units[quantity])) : "";
  return { ...trace({ ...waveform, cursor: index }), index, label, count: samples.length,
    status: paused ? "PAUSED" : mode.toUpperCase(), seconds: waveform.seconds,
    time: tickSeconds(samples.at(-1)?.atPs ?? 0), fast: mode === "fast", paused, quantity,
    interval: delta === null ? null : (current.gap ? "Gap · " : "") + "Δt " + tickReading(delta) };
}

export function LoadWaveform({ waveform, settings, display }: {
  waveform?: WaveformPanel; settings: LoadSettings; display: (control: WaveformControl) => void;
})
{
  const continuous = settings.dynamic && (settings.program?.kind ?? "continuous") === "continuous";
  function view(patch: Partial<View>)
  {
    if (!waveform) { return; }
    const { mode, seconds, quantity } = waveform;
    display({ view: { mode, seconds, quantity, ...patch } });
  }
  const [picked, pick] = useState<Tick | null>(null);
  function send(command: WaveCommand | { type: "CursorCommand"; index: number })
  {
    if (command.type === "EnableCommand") { pick(null); display({ enabled: !waveform?.enabled }); return; }
    if (!waveform) { return; }
    switch (command.type)
    {
      case "PauseCommand": display({ paused: !waveform.paused }); break;
      case "CaptureCommand": capture(waveform.samples); break;
      case "QuantityCommand": view({ quantity: command.quantity }); break;
      case "ModeCommand": view(command.fast ? { mode: "fast", seconds: 0.005 } : { mode: "roll", seconds: 8 }); break;
      case "TimeCommand": view({ seconds: command.seconds }); break;
      case "CursorCommand":
        pick(command.index === waveform.samples.length - 1 ? null : waveform.samples[command.index]?.atPs ?? null);
    }
  }
  return <Rsx view="LoadWaveform" snapshot={{ continuous: !!continuous,
    wave: waveform?.enabled ? waveDisplay(waveform, picked) : null }} send={send}
    slots={{ range: waveform && <LoadField label="Time range" min={8} max={288000} unit="s"
      value={waveform.seconds} change={seconds => view({ seconds })} /> }} />;
}
