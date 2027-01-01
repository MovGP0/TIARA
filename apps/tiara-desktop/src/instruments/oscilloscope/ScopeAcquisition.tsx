import { useEffect, useRef, useState } from "react";
import { Rsx } from "../Rsx";
import { readingText } from "../controls/units";
import type { Acquisition, FrameStatus, Scope, ScopeControl, ScopeSettings, Vertical } from "../scopeTypes";
import "../scopeAcquisition.css";

interface Props {
  settings: ScopeSettings;
  change: (settings: ScopeSettings) => void;
  scope?: Scope;
  selected: number;
  send: (command: ScopeControl) => void;
}

const initial: Acquisition = {
  mode: "normal", depth: 0, averages: 16, frameLimit: 16, intervalSeconds: 0, timeoutSeconds: 1,
};

export function ScopeAcquisition({ settings, scope, selected, change, send }: Props) {
  const v = settings.channels[selected];
  const a = { ...initial, ...settings.acquisition };
  const adjust = (item: Partial<Vertical>) => change({ ...settings,
    channels: settings.channels.map((c, i) => i === selected ? { ...c, ...item } : c) });
  const configure = (item: Partial<Acquisition>) => change({ ...settings, acquisition: { ...a, ...item } });
  const capture = scope?.capture;
  const depth = capture?.channels.find(t => t != null)?.volts.length ?? 0;
  const history = scope?.frames;
  const segments = a.mode === "segments";
  const dt = capture?.sourceStepSeconds ?? settings.secondsPerDiv * 10 / ((a.depth || 501) - 1);
  type AcquisitionCommand = { Label: string } | { Unit: Vertical["unit"] } | { Coupling: Vertical["coupling"] }
    | { Loaded: boolean } | { Probe: number } | { Bias: number } | { Skew: number } | { Invert: boolean }
    | { Bandwidth: boolean } | { Mode: Acquisition["mode"] } | { Depth: string } | { Averages: string }
    | { Frames: number } | { Timeout: number } | { Interval: number };
  function dispatch(c: AcquisitionCommand) {
    if ("Label" in c) return adjust({ label: c.Label });
    if ("Unit" in c) return adjust({ unit: c.Unit });
    if ("Coupling" in c) return adjust({ coupling: c.Coupling });
    if ("Loaded" in c) return adjust({ loaded: c.Loaded });
    if ("Probe" in c) return adjust({ probeRatio: c.Probe });
    if ("Bias" in c) return adjust({ bias: c.Bias });
    if ("Skew" in c) return adjust({ skewNs: c.Skew });
    if ("Invert" in c) return adjust({ inverted: c.Invert });
    if ("Bandwidth" in c) return adjust({ bandwidthLimit: c.Bandwidth });
    if ("Mode" in c) return configure({ mode: c.Mode });
    if ("Depth" in c) return configure({ depth: Number(c.Depth) });
    if ("Averages" in c) return configure({ averages: Number(c.Averages) });
    if ("Frames" in c) return configure({ frameLimit: c.Frames });
    if ("Timeout" in c) return configure({ timeoutSeconds: c.Timeout });
    configure({ intervalSeconds: c.Interval });
  }
  const summary = capture && depth + " points · " + readingText(1 / capture.stepSeconds, "Sa/s")
    + " · Δt " + readingText(capture.stepSeconds, "s") + " · " + readingText((depth - 1) * capture.stepSeconds, "s") + " span";
  return <Rsx view="ScopeAcquisition" send={dispatch} snapshot={{ channel: v, settings: a, selected,
    disabled: !scope || !!history?.recording || history?.selected != null, dt, summary, depth, averaged: capture?.averaged ?? 0 }}
    slots={{ playback: history && <Playback frames={history} segmentMode={segments} selected={selected} send={send} /> }} />;
}

function Playback({ frames, segmentMode, selected, send }: {
  frames: FrameStatus; segmentMode: boolean; selected: number; send: Props["send"];
}) {
  const { times, recording, reason, selected: current } = frames;
  const [direction, play] = useState(0);
  const [loop, repeat] = useState(false);
  const [low, from] = useState(0), [high, to] = useState(Infinity);
  const end = Math.min(times.length - 1, high), start = Math.min(low, end);
  const command = useRef(send);
  command.current = send;
  const seek = (index: number) => { play(0); send({ selectFrame: index }); };
  useEffect(() => {
    if (!direction || current === null || recording) { return; }
    const timer = window.setTimeout(() => {
      const index = current + direction;
      if (index >= start && index <= end) { command.current({ selectFrame: index }); }
      else if (loop && start !== end) { command.current({ selectFrame: direction === 1 ? start : end }); }
      else { play(0); }
    }, 250);
    return () => clearTimeout(timer);
  }, [direction, loop, start, end, current, recording]);
  const startPlay = (step: number) => {
    if (current === null || current < start || current > end || (step === 1 ? current === end : current === start)) {
      send({ selectFrame: step === 1 ? start : end });
    }
    play(step);
  };
  type PlaybackCommand = "Stop" | "Record" | "Clear" | "First" | "Reverse" | "Pause" | "Forward" | "Loop" | "Exit"
    | { From: number } | { To: number } | { Seek: string };
  function dispatch(c: PlaybackCommand) {
    switch (c) {
      case "Stop": return send(frames.segmented ? "stop" : "stopFrames");
      case "Record": play(0); return send("recordFrames");
      case "Clear": play(0); return send("clearFrames");
      case "First": return seek(start);
      case "Reverse": return startPlay(-1);
      case "Pause": return play(0);
      case "Forward": return startPlay(1);
      case "Loop": return repeat(!loop);
      case "Exit": play(0); return send("liveFrame");
    }
    if ("From" in c) return from(c.From - 1);
    if ("To" in c) return to(c.To - 1);
    seek(Number(c.Seek));
  }
  return <Rsx view="ScopePlayback" send={dispatch} snapshot={{
    recording, segments: segmentMode, current, count: times.length, start: Math.max(0, start), end,
    summary: times.length + (frames.limit ? "/" + frames.limit : "") + " frames · " + (reason ?? (recording ? "Recording" : "Ready")),
    capacity: frames.capacity, frame: current === null ? "—" : (current + 1) + " · " + readingText(times[current], "s"), repeat: loop,
  }} slots={{ segments: frames.previews.length > 0 && <SegmentView frames={frames} channel={selected} seek={seek} /> }} />;
}

function SegmentView({ frames, channel, seek }: { frames: FrameStatus; channel: number; seek: (index: number) => void }) {
  const [layout, set] = useState("Adjacent");
  const first = Math.floor((frames.selected ?? 0) / 16) * 16;
  const traces = frames.previews.slice(first, first + 16).map(row => row[channel] ?? []);
  const extent = Math.max(1e-20, ...traces.flat().map(Math.abs));
  const n = traces.length;
  const cols = layout === "Mosaic" ? Math.ceil(Math.sqrt(n)) : layout === "Adjacent" ? n : 1;
  const rows = layout === "Waterfall" ? n : layout === "Mosaic" ? Math.ceil(n / cols) : 1;
  const perspective = layout === "Perspective";
  const lines = traces.map((samples, i) => {
    const w = (perspective ? 196 : 256) / cols, h = (perspective ? 98 : 146) / rows;
    const x = perspective ? i * 55 / n : w * (i % cols), y = perspective ? i * 45 / n : h * Math.floor(i / cols);
    const points = samples.map((v, j) => (x + 1 + j * (w - 2) / Math.max(1, samples.length - 1))
      + "," + (y + h * (0.5 - 0.44 * v / extent))).join(" ");
    return { points, stroke: frames.selected === first + i ? "#ffcf72" : "hsl(" + (168 + 115 * i / n) + ", 82%, 73%)" };
  });
  type SegmentCommand = { Layout: string } | { Seek: number };
  return <Rsx view="ScopeSegments" snapshot={{ layout, first, channel, lines }}
    send={(c: SegmentCommand) => "Layout" in c ? set(c.Layout) : seek(c.Seek)} />;
}
