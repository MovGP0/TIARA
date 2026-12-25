import { useEffect, useRef, useState } from "react";
import { PanelKey } from "./controls/PanelControls";
import { readingText } from "./controls/units";
import type { Acquisition, FrameStatus, Scope, ScopeControl, ScopeSettings, Vertical } from "./scopeTypes";
import "./scopeAcquisition.css";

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

function Numeric({ label, value, min, max, set, integer }: {
  label: string; value: number; min: number; max: number; set: (value: number) => void; integer?: boolean;
}) {
  return <label>{label}<input type="number" key={value} min={min} max={max} step={integer ? 1 : "any"}
    defaultValue={value} required onBlur={event => {
      const field = event.currentTarget;
      if (!field.checkValidity()) { field.reportValidity(); field.value = String(value); }
      else if (field.valueAsNumber !== value) { set(field.valueAsNumber); }
    }} onKeyDown={event => { if (event.key === "Enter") { event.currentTarget.blur(); } }} /></label>;
}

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
  const roll = a.mode === "roll";
  const dt = capture?.sourceStepSeconds ?? settings.secondsPerDiv * 10 / ((a.depth || 501) - 1);
  return <div className="scope-acquisition">
    <fieldset disabled={!scope || history?.recording || history?.selected != null} key={selected}>
      <legend>CH{selected + 1} input</legend>
      <div className="scope-pair">
        <label>Channel label<input type="text" key={v.label} defaultValue={v.label ?? ""} maxLength={32}
          placeholder={"CH" + (selected + 1)} onKeyDown={event => { if (event.key === "Enter") { event.currentTarget.blur(); } }}
          onBlur={event => { if (event.target.value !== (v.label ?? "")) { adjust({ label: event.target.value }); } }} /></label>
        <label>Unit<select value={v.unit ?? "V"} onChange={event => adjust({ unit: event.target.value as Vertical["unit"] })}>
          {["V", "A", "W", "U"].map(u => <option key={u}>{u}</option>)}
        </select></label>
        <label>Coupling<select value={v.coupling ?? "dc"} onChange={event => adjust({ coupling: event.target.value as Vertical["coupling"] })}>
          <option value="dc">DC</option><option value="ac">AC · 10 Hz</option><option value="ground">Ground</option>
        </select></label>
        <label>Input load<select value={v.loaded ? "loaded" : "ideal"} onChange={event => adjust({ loaded: event.target.value === "loaded" })}>
          <option value="ideal">Ideal</option><option value="loaded">1 MΩ</option>
        </select></label>
        <Numeric label="Probe ratio ×" min={1e-6} max={1e6} value={v.probeRatio ?? 1} set={probeRatio => adjust({ probeRatio })} />
        <Numeric label={"Bias (" + (v.unit ?? "V") + ")"} min={-1e30} max={1e30} value={v.bias ?? 0} set={bias => adjust({ bias })} />
        <Numeric label="Deskew (ns)" min={-100} max={100} value={v.skewNs ?? 0} set={skewNs => adjust({ skewNs })} />
        <div className="scope-bits">
          <label><input type="checkbox" checked={!!v.inverted} onChange={e => adjust({ inverted: e.target.checked })} /> Invert</label>
          <label><input type="checkbox" checked={!!v.bandwidthLimit} onChange={e => adjust({ bandwidthLimit: e.target.checked })} /> 20 MHz limit</label>
        </div>
      </div>
      {v.loaded && <small>Waveform solver only. The shunt stays connected while stopped or hidden.</small>}
      {v.bandwidthLimit && dt >= 25e-9 && <small role="alert">Source rate ≤40 MSa/s. This record cannot resolve the 20 MHz cutoff.</small>}
      <details><summary>Input conversion</summary>
        AC blocks DC at 10 Hz. Both filters use one-pole exponential responses. Ground reads zero without shorting the input.
        The signed probe gain is applied before bias. Positive skew advances a delayed probe using linear interpolation.
        Only overlapping samples are kept.
      </details>
      <div className="scope-bank">
        <div className="scope-pair">
          <label>Acquisition<select value={a.mode} onChange={e => configure({ mode: e.target.value as Acquisition["mode"] })}>
            <option value="normal">Normal</option><option value="peak">Peak detect</option><option value="average">Average</option>
            <option value="segments">Segments</option><option value="roll">Roll</option>
          </select></label>
          <label>Record depth<select value={a.depth} onChange={e => configure({ depth: Number(e.target.value) })}>
            {[...new Set([0, 101, 501, 1001, 2001, 4097, 8193, 16385, 32768, a.depth])].map(n =>
              <option key={n} value={n}>{n || "Auto"}</option>)}
          </select></label>
          {a.mode === "average" && <label>Averages<select value={a.averages} onChange={e => configure({ averages: Number(e.target.value) })}>
            {Array.from({ length: 16 }, (_, i) => <option key={i}>{2 ** (i + 1)}</option>)}
          </select></label>}
          <Numeric label="Frame count" value={a.frameLimit} min={1} max={1024} integer set={frameLimit => configure({ frameLimit })} />
          {segments ? <Numeric label="Timeout (s)" value={a.timeoutSeconds} min={0} max={9000} set={timeoutSeconds => configure({ timeoutSeconds })} /> :
            <Numeric label="Interval (s)" value={a.intervalSeconds} min={0} max={9000} set={intervalSeconds => configure({ intervalSeconds })} />}
        </div>
      </div>
    </fieldset>
    {capture && <output>{depth} points · {readingText(1 / capture.stepSeconds, "Sa/s")} · Δt {readingText(capture.stepSeconds, "s")}
      {" · "}{readingText((depth - 1) * capture.stepSeconds, "s")} span</output>}
    {a.depth > 0 && capture && !roll && depth < a.depth && <small>Fewer samples available on the shared simulation clock.</small>}
    {a.mode === "average" && <small>{capture?.averaged ?? 0}/{a.averages} trigger-aligned sweeps</small>}
    {a.mode === "peak" && <small>Extrema include available samples only. Events faster than the source clock may go undetected.</small>}
    {roll && <small>Roll scrolls by simulation time. Triggering, XY, zoom and segments are unavailable.</small>}
    {segments && <small>Run collects one segment per trigger. Single and free running are unavailable. A zero timeout waits indefinitely.</small>}
    {history && <Playback frames={history} segmentMode={segments} selected={selected} send={send} />}
  </div>;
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
  return <div className="scope-bank">
    <div className="scope-row">
      {recording ? <PanelKey onPress={() => send(frames.segmented ? "stop" : "stopFrames")}>Stop recording</PanelKey>
        : !segmentMode && <PanelKey disabled={current !== null} onPress={() => { play(0); send("recordFrames"); }}>Record frames</PanelKey>}
      {!recording && times.length > 0 && <PanelKey onPress={() => { play(0); send("clearFrames"); }}>Clear frames</PanelKey>}
    </div>
    <output>{times.length}{frames.limit ? "/" + frames.limit : ""} frames · {reason ?? (recording ? "Recording" : "Ready")}</output>
    <small>32 MiB per device · up to {frames.capacity} frames at this depth</small>
    {!recording && times.length > 0 && <>
      <div className="scope-pair">
        <Numeric label="First frame" value={start + 1} min={1} max={end + 1} integer set={n => from(n - 1)} />
        <Numeric label="Last frame" value={end + 1} min={start + 1} max={times.length} integer set={n => to(n - 1)} />
      </div>
      <label>Frame {current === null ? "—" : (current + 1) + " · " + readingText(times[current], "s")}
        <input type="range" min={start} max={end} value={current ?? start} onChange={e => seek(e.target.valueAsNumber)} />
      </label>
      <div className="scope-row">
        <PanelKey onPress={() => seek(start)}>First</PanelKey>
        <PanelKey onPress={() => startPlay(-1)}>Reverse</PanelKey>
        <PanelKey onPress={() => play(0)}>Pause</PanelKey>
        <PanelKey onPress={() => startPlay(1)}>Forward</PanelKey>
        <PanelKey pressed={loop} onPress={() => repeat(!loop)}>Loop</PanelKey>
        <PanelKey disabled={current === null} onPress={() => { play(0); send("liveFrame"); }}>Exit replay</PanelKey>
      </div>
      {frames.previews.length > 0 && <SegmentView frames={frames} channel={selected} seek={seek} />}
    </>}
  </div>;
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
  return <>
    <label>Segment view<select value={layout} onChange={e => set(e.target.value)}>
      {["Adjacent", "Overlay", "Waterfall", "Perspective", "Mosaic"].map(s => <option key={s}>{s}</option>)}
    </select></label>
    <svg viewBox="0 0 256 146" role="img" aria-label={layout + " segment overview"}>
      {traces.map((samples, i) => {
        const w = (perspective ? 196 : 256) / cols, h = (perspective ? 98 : 146) / rows;
        const x = perspective ? i * 55 / n : w * (i % cols), y = perspective ? i * 45 / n : h * Math.floor(i / cols);
        return <polyline key={first + i} points={samples.map((v, j) =>
          (x + 1 + j * (w - 2) / Math.max(1, samples.length - 1)) + "," + (y + h * (0.5 - 0.44 * v / extent))).join(" ")}
          stroke={frames.selected === first + i ? "#ffcf72" : "hsl(" + (168 + 115 * i / n) + ", 82%, 73%)"}
          onClick={() => seek(first + i)} fill="none" />;
      })}
    </svg>
    <small>CH{channel + 1} · segments {first + 1}–{first + n}</small>
  </>;
}
