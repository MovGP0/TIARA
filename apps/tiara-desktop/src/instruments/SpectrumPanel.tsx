import { useState } from "react";
import { Dial } from "./controls/Dial";
import { Indicator, PanelKey } from "./controls/PanelControls";
import { readingText } from "./controls/units";
import { benchPanel, useVoltagePorts, type PanelProps } from "./BenchPanel";
import { useBench } from "./useBench";
import type { Bin, SpectrumSettings, SpectrumTrace } from "./spectrumTypes";
import "./receiver.css";

const hz = (frequency: number) => readingText(frequency, "Hz");
const db = (value: number | null) => value === null ? "—" : String(Number(value.toFixed(3)));
const describe = (bin: Bin) => hz(bin.frequencyHz) + " · " + db(bin.dbm) + " dBm";

function SpectrumPlot({ trace, settings }: { trace?: SpectrumTrace | null; settings: SpectrumSettings })
{
  const { referenceDbm, markersHz } = settings;
  const bins = trace?.bins ?? [];
  const start = bins[0]?.frequencyHz ?? settings.startHz;
  const stop = bins.at(-1)?.frequencyHz ?? settings.stopHz;
  const x = (bin: Bin) => (bin.frequencyHz - start) * 1000 / (stop - start || 1);
  const y = (bin: Bin) => bin.dbm === null ? 400 : Math.min(400, Math.max(0, 4 * (referenceDbm - bin.dbm)));
  const points = bins.map(bin => x(bin) + "," + y(bin)).join(" ");
  // Moving the markers on a frozen trace must not advance the clock.
  const markers = bins.length ? markersHz.map(target => bins.reduce((a, b) =>
    Math.abs(b.frequencyHz - target) < Math.abs(a.frequencyHz - target) ? b : a)) : [];
  const [a, b] = markers;
  return <div className="receiver-screen">
    <div className="receiver-row"><b>Ref {referenceDbm} dBm</b><span>10 dB/div</span>
      <span>{trace ? "Resolution " + hz(trace.resolutionHz) : "Awaiting sweep"}</span></div>
    <div className="receiver-grid" role="img" aria-label={trace ? "Peak " + describe(trace.peak) : "No spectrum"}>
      <svg viewBox="0 0 1000 400" preserveAspectRatio="none" aria-hidden="true">
        <polyline points={points} />
        {markers.map((point, i) => <line key={i} x1={x(point)} x2={x(point)} y1={0} y2={400} />)}
      </svg>
      {markers.map((point, i) => <i key={i} style={{ left: x(point) / 10 + "%", top: y(point) / 4 + "%" }}>{i + 1}</i>)}
    </div>
    <div className="receiver-row"><span>{hz(start)}</span><b>Span {hz(stop - start)}</b><span>{hz(stop)}</span></div>
    {trace && <div>Peak · {describe(trace.peak)}</div>}
    {a && b && <>
      <div className="receiver-row"><strong>1 · {describe(a)}</strong><em>2 · {describe(b)}</em></div>
      <div>Δ {hz(b.frequencyHz - a.frequencyHz)} · {db(b.dbm === null || a.dbm === null ? null : b.dbm - a.dbm)} dB</div>
    </>}
  </div>;
}

function Receiver({ sheet, prefs }: PanelProps<"spectrum">)
{
  const { port, channels } = useVoltagePorts(sheet, 2);
  const { panel, settings, change, send, error, retry, view } = useBench("spectrum", sheet, prefs, { type: "waveform" }, channels);
  const [tab, select] = useState("Frequency");
  const { startHz, stopHz, rbwHz, vbwHz, tracking, markersHz } = settings;
  const running = !!panel && panel.mode !== "stop";
  const ready = channels.some(c => c.number === 1) && (!tracking || channels.length === 2);
  const trace = panel?.trace;
  const marker = (i: number, value: number) => change({ markersHz: i === 0 ? [value, markersHz[1]] : [markersHz[0], value] });
  const enable = !!panel && ready;
  return <>
    <div className="bench-keys vi-summary">
      <Indicator state={!ready ? "disconnected" : running ? "live" : "stopped"}
        detail={trace ? describe(trace.peak) : hz(stopHz - startHz)} />
      <PanelKey disabled={!enable && !running} onPress={() => send(running ? "stop" : "run")}>{running ? "Stop" : "Run"}</PanelKey>
      <PanelKey disabled={!enable} onPress={() => send("single")}>Single</PanelKey>
      <PanelKey disabled={!panel} onPress={() => send("reset")}>Clear</PanelKey>
      <PanelKey disabled={!trace || trace.peak.dbm === null} onPress={() =>
      {
        if (trace) { void marker(0, trace.peak.frequencyHz); select("Markers"); }
      }}>Peak → 1</PanelKey>
    </div>
    {error && <span role="alert">{error}</span>}
    {view.state === "error" && <PanelKey onPress={retry}>Retry</PanelKey>}
    <div className="receiver">
      <SpectrumPlot settings={settings} trace={trace} />
      <fieldset className="receiver-bank" disabled={!panel}>
        <div className="bench-pair">
          {["Frequency", "Amplitude", "Trace", "Markers"].map(item =>
            <PanelKey key={item} pressed={tab === item} onPress={() => select(item)}>{item}</PanelKey>)}
        </div>
        {tab === "Frequency" && <>
          <Dial label="Start" unit="Hz" min={tracking ? 1 : 0} max={1.5e9} coarse={1e5} fine={1e3}
            value={startHz} onChange={startHz => change({ startHz })} />
          <Dial label="Stop frequency" unit="Hz" min={1} max={1.5e9} logarithmic coarse={2} fine={1.01}
            value={stopHz} onChange={stopHz => change({ stopHz })} />
          <Dial label="Span" unit="Hz" min={1} max={1.5e9 - startHz} logarithmic coarse={2} fine={1.01}
            value={stopHz - startHz} onChange={span => change({ stopHz: startHz + span })} />
          <small>Minimum RBW for this stop frequency is {hz(stopHz / 512)}.</small>
        </>}
        {tab === "Amplitude" && <>
          <Dial label="Reference (dBm)" unit="" min={-200} max={100} coarse={10} fine={0.1}
            value={settings.referenceDbm} onChange={referenceDbm => change({ referenceDbm })} />
          <Dial label="Attenuation (dB)" unit="" min={0} max={60} coarse={5} fine={1}
            value={settings.attenuationDb} onChange={attenuationDb => change({ attenuationDb })} />
          <Dial label="Input impedance" unit="Ω" min={1} max={1e6} coarse={5} fine={1}
            value={settings.impedanceOhms} onChange={impedanceOhms => change({ impedanceOhms })} />
        </>}
        {tab === "Trace" && <>
          <label>Detector<select value={settings.detector}
            onChange={event => change({ detector: event.target.value as SpectrumSettings["detector"] })}>
            <option value="sample">Sample</option><option value="peak">Peak</option><option value="rms">RMS</option>
          </select></label>
          <PanelKey pressed={settings.trace === "maxHold"}
            onPress={() => change({ trace: settings.trace === "maxHold" ? "live" : "maxHold" })}>Max hold</PanelKey>
          <Dial label="RBW" unit="Hz" min={1} max={1e8} logarithmic coarse={2} fine={1.01}
            value={rbwHz} onChange={rbwHz => change({ rbwHz })} />
          <Dial label="VBW" unit="Hz" min={1} max={1e8} logarithmic coarse={2} fine={1.01}
            value={vbwHz} onChange={vbwHz => change({ vbwHz })} />
        </>}
        {tab === "Markers" && markersHz.map((value, i) =>
          <Dial label={"Marker " + (i + 1)} key={i} unit="Hz" min={0} max={1.5e9}
            coarse={rbwHz * 10} fine={rbwHz} value={value} onChange={frequency => marker(i, frequency)} />)}
      </fieldset>
    </div>
    <div className="bench-fields">
      {port(0, "RF input")}
      <PanelKey disabled={!panel} pressed={tracking} onPress={() => change({ tracking: !tracking })}>Tracking generator</PanelKey>
    </div>
    {tracking && <div className="bench-fields">
      {port(1, "Tracking output")}
      <Dial label="Tracking (dBm)" unit="" min={-20} max={0} coarse={1} fine={0.1}
        value={settings.trackingDbm} onChange={trackingDbm => change({ trackingDbm })} />
    </div>}
    <small>Tracking requires a positive start frequency and all other outputs off.</small>
  </>;
}

export const SpectrumPanel = benchPanel("spectrum", "Spectrum analyzer", "1.5 GHz", Receiver);
