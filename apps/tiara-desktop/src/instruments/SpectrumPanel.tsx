import { useState } from "react";
import { Dial } from "./controls/Dial";
import { Indicator, PanelKey } from "./controls/PanelControls";
import { readingText } from "./controls/units";
import { benchPanel, useVoltagePorts, type PanelProps } from "./BenchPanel";
import { useBench } from "./useBench";
import type { Bin, Spectrum, SpectrumSettings } from "./spectrumTypes";
import { SpectrumLimits } from "./SpectrumLimits";
import { MeasurementBands, MeasurementControls, MeasurementReading } from "./SpectrumMeasurements";
import { TraceControls, TraceLegend, traceLayers } from "./SpectrumTraces";
import { EnvelopePanel, zeroSpanDefaults } from "./SpectrumEnvelope";
import "./receiver.css";

const hz = (frequency: number) => readingText(frequency, "Hz");
const db = (value: number | null) => value === null ? "—" : String(Number(value.toFixed(3)));
const describe = (bin: Bin, unit: string) => hz(bin.frequencyHz) + " · " + db(bin.dbm) + " " + unit;

function SpectrumPlot({ panel, settings, unit }: { panel?: Spectrum; settings: SpectrumSettings; unit: string })
{
  const trace = panel?.trace;
  const bandwidth = panel?.bandwidth;
  const stats = panel?.statistics;
  const testing = panel?.mask?.upper.enabled || panel?.mask?.lower.enabled;
  const { referenceDbm, markersHz } = settings;
  const bins = trace?.bins ?? [];
  const layers = traceLayers(panel);
  const grid = layers.find(layer => layer.trace)?.trace;
  const start = grid?.bins[0]?.frequencyHz ?? settings.startHz;
  const stop = grid?.bins.at(-1)?.frequencyHz ?? settings.stopHz;
  const x = (bin: Bin) => (bin.frequencyHz - start) * 1000 / (stop - start || 1);
  const y = (bin: Bin) => bin.dbm === null ? 400 : Math.min(400, Math.max(0, 4 * (referenceDbm - bin.dbm)));
  // Moving the markers on a frozen trace must not advance the clock.
  const markers = bins.length ? markersHz.map(target => bins.reduce((a, b) =>
    Math.abs(b.frequencyHz - target) < Math.abs(a.frequencyHz - target) ? b : a)) : [];
  const [a, b] = markers;
  return <div className="receiver-screen">
    <div className="receiver-row"><b>Ref {referenceDbm} {unit}</b><span>10 dB/div</span>
      <span>{grid ? "Resolution " + hz(grid.resolutionHz) : "Awaiting sweep"}</span></div>
    <div className="receiver-grid" role="img" aria-label={grid ? "Peak " + describe(grid.peak, unit) : "No spectrum"}>
      <svg viewBox="0 0 1000 400" preserveAspectRatio="none" aria-hidden="true">
        {panel && grid && <MeasurementBands panel={panel} start={start} stop={stop} />}
        {layers.map(({ trace: layer, name, color }) => layer && <polyline key={name} data-trace={name}
          points={layer.bins.map(bin => x(bin) + "," + y(bin)).join(" ")} style={{ stroke: color }} />)}
        {markers.map((point, i) => <line key={i} x1={x(point)} x2={x(point)} y1={0} y2={400} />)}
      </svg>
      {markers.map((point, i) => <i key={i} style={{ left: x(point) / 10 + "%", top: y(point) / 4 + "%" }}>{i + 1}</i>)}
    </div>
    <div className="receiver-row"><span>{hz(start)}</span><b>Span {hz(stop - start)}</b><span>{hz(stop)}</span></div>
    {testing && <output aria-label="Limit result">{stats?.sweeps
      ? (stats.failure ? "Fail · " + stats.failure : "Pass") + " · " + stats.passed + "/" + stats.sweeps + " passed (" + (100 * stats.passed / stats.sweeps).toFixed(1) + "%)"
      : "Limits active · awaiting sweep"}</output>}
    {trace && <div>Peak · {describe(trace.peak, unit)}</div>}
    {a && b && <>
      <div className="receiver-row"><strong>1 · {describe(a, unit)}</strong><em>2 · {describe(b, unit)}</em></div>
      <div>Δ {hz(b.frequencyHz - a.frequencyHz)} · {db(b.dbm === null || a.dbm === null ? null : b.dbm - a.dbm)} dB</div>
      <div>Pair {panel?.pair ?? 1} · {panel?.limits?.nDb ?? -3} dB BW {bandwidth
        ? hz(bandwidth.widthHz) + " (" + hz(bandwidth.leftHz) + " – " + hz(bandwidth.rightHz) + ")" : "—"}</div>
    </>}
    {panel && <TraceLegend panel={panel} unit={unit} />}
    {panel && <MeasurementReading panel={panel} />}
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
  const envelope = panel?.envelope;
  const enable = !!panel && ready;
  const level = settings.trackingDbm + (settings.trackingOffsetDb ?? 0);
  const range = settings.powerRangeDb ?? 0;
  const unit = panel?.normalized ? "dB" : "dBm";
  const limits = panel?.limits ?? { excursionDb: 10, threshold: -90, nDb: -3 };
  return <>
    <div className="bench-keys vi-summary">
      <Indicator state={!ready ? "disconnected" : running ? "live" : "stopped"}
        detail={envelope ? "Zero span · " + hz(envelope.settings.centerHz) : trace ? describe(trace.peak, unit) : hz(stopHz - startHz)} />
      <PanelKey disabled={!enable && !running} onPress={() => send(running ? "stop" : "run")}>{running ? "Stop" : "Run"}</PanelKey>
      <PanelKey disabled={!enable} onPress={() => send("single")}>Single</PanelKey>
      <PanelKey disabled={!panel} onPress={() => send("reset")}>Clear</PanelKey>
      <PanelKey disabled={!panel || tracking} pressed={!!envelope} onPress={() =>
        send({ zeroSpan: envelope ? null : zeroSpanDefaults(settings) })}>Zero span</PanelKey>
      {!envelope && <PanelKey disabled={!trace || trace.peak.dbm === null} onPress={() =>
      {
        if (trace) { void marker(0, trace.peak.frequencyHz); select("Markers"); }
      }}>Peak → 1</PanelKey>}
    </div>
    {error && <span role="alert">{error}</span>}
    {view.state === "error" && <PanelKey onPress={retry}>Retry</PanelKey>}
    {envelope ? <EnvelopePanel envelope={envelope} settings={settings} running={running}
      apply={zeroSpan => send({ zeroSpan })} change={change} /> : <div className="receiver">
      <SpectrumPlot settings={settings} panel={panel} unit={unit} />
      <fieldset className="receiver-bank" disabled={!panel}>
        <div className="bench-pair">
          {["Frequency", "Amplitude", "Trace", "Markers", "Limits", "Measure"].map(item =>
            <PanelKey key={item} pressed={tab === item} onPress={() => select(item)}>{item}</PanelKey>)}
        </div>
        {tab === "Measure" && panel && <MeasurementControls key={JSON.stringify(panel.measure)}
          panel={panel} apply={measure => send({ measure })} />}
        {tab === "Limits" && panel?.mask && <SpectrumLimits key={JSON.stringify(panel.mask)} mask={panel.mask} unit={unit}
          apply={mask => send({ mask })} clear={() => send("clearStatistics")} />}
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
          <Dial label={`Reference (${unit})`} unit="" min={-200} max={100} coarse={10} fine={0.1}
            value={settings.referenceDbm} onChange={referenceDbm => change({ referenceDbm })} />
          <Dial label="Attenuation (dB)" unit="" min={0} max={60} coarse={5} fine={1}
            value={settings.attenuationDb} onChange={attenuationDb => change({ attenuationDb })} />
          <Dial label="Input impedance" unit="Ω" min={1} max={1e6} coarse={5} fine={1}
            value={settings.impedanceOhms} onChange={impedanceOhms => change({ impedanceOhms })} />
        </>}
        {tab === "Trace" && <>
          <TraceControls settings={settings} change={change} />
          <label>Detector<select value={settings.detector}
            onChange={event => change({ detector: event.target.value as SpectrumSettings["detector"] })}>
            <option value="sample">Sample</option><option value="peak">Peak</option>
            <option value="negativePeak">Negative peak</option><option value="normal">Normal</option>
            <option value="voltageAverage">Voltage average</option><option value="rms">RMS</option>
          </select></label>
          <Dial label="RBW" unit="Hz" min={1} max={1e8} logarithmic coarse={2} fine={1.01}
            value={rbwHz} onChange={rbwHz => change({ rbwHz })} />
          <Dial label="VBW" unit="Hz" min={1} max={1e8} logarithmic coarse={2} fine={1.01}
            value={vbwHz} onChange={vbwHz => change({ vbwHz })} />
        </>}
        {tab === "Markers" && <>
          <label>Marker pair<select value={panel?.pair ?? 1} onChange={event => send({ selectPair: Number(event.target.value) })}>
            {[1, 2, 3, 4].map(n => <option key={n}>{n}</option>)}
          </select></label>
          {markersHz.map((value, i) =>
          <Dial label={"Marker " + (i + 1)} key={i} unit="Hz" min={0} max={1.5e9}
            coarse={rbwHz * 10} fine={rbwHz} value={value} onChange={frequency => marker(i, frequency)} />)}
          <div className="bench-pair">
            <PanelKey disabled={!trace} onPress={() => send({ search: "left" })}>Peak left</PanelKey>
            <PanelKey disabled={!trace} onPress={() => send({ search: "right" })}>Peak right</PanelKey>
            <PanelKey disabled={!trace} onPress={() => send({ search: "next" })}>Next peak</PanelKey>
          </div>
          <Dial label="N dB BW" unit="" min={-100} max={100} coarse={1} fine={0.1}
            value={limits.nDb} onChange={nDb => send({ limits: { ...limits, nDb } })} />
          <Dial label="Peak excursion (dB)" unit="" min={0} max={200} coarse={5} fine={1}
            value={limits.excursionDb} onChange={excursionDb => send({ limits: { ...limits, excursionDb } })} />
          <Dial label={`Peak threshold (${unit})`} unit="" min={-200} max={0} coarse={5} fine={1}
            value={limits.threshold} onChange={threshold => send({ limits: { ...limits, threshold } })} />
        </>}
      </fieldset>
    </div>}
    <div className="bench-fields">
      {port(0, "RF input")}
      {!envelope && <PanelKey disabled={!panel} pressed={tracking} onPress={() => change({ tracking: !tracking })}>Tracking generator</PanelKey>}
    </div>
    {tracking && <div className="bench-fields">
      {port(1, "Tracking output")}
      <PanelKey disabled={!trace && !panel?.referenceError} onPress={() => send("storeReference")}>Store Reference</PanelKey>
      <PanelKey disabled={!panel?.normalized && (!trace || !panel?.hasReference)} pressed={!!panel?.normalized}
        onPress={() => send({ normalize: !panel?.normalized })}>Normalize</PanelKey>
      <small>{panel?.hasReference ? "Through reference stored" : "Store a through sweep to normalize."}</small>
      {panel?.referenceError && <span role="alert">{panel.referenceError}</span>}
      <Dial label="Tracking (dBm)" unit="" min={-20} max={0} coarse={1} fine={0.1}
        value={settings.trackingDbm} onChange={trackingDbm => change({ trackingDbm })} />
      <PanelKey pressed={!!settings.powerSweep} disabled={!panel} onPress={() => change({ powerSweep: !settings.powerSweep })}>Power sweep</PanelKey>
      <Dial label="Power range (dB)" unit="" min={0} max={20} coarse={1} fine={0.1}
        value={range} onChange={powerRangeDb => change({ powerRangeDb })} />
      <Dial label="TG level offset (dB)" unit="" min={-200} max={200} coarse={10} fine={1}
        value={settings.trackingOffsetDb ?? 0} onChange={trackingOffsetDb => change({ trackingOffsetDb })} />
      <output>TG readout {db(level)}{settings.powerSweep && " → " + db(level + range)} dBm</output>
      <small>Offset changes the readout only. Applied power must stay between −20 and 0 dBm.</small>
    </div>}
    {!envelope && <small>Tracking requires a positive start frequency and all other outputs off.</small>}
  </>;
}

export const SpectrumPanel = benchPanel("spectrum", "Spectrum analyzer", "1.5 GHz", Receiver);
