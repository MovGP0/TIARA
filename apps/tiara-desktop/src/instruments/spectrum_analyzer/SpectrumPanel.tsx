import { useState } from "react";
import { Dial } from "../controls/Dial";
import { Rsx } from "../Rsx";
import { readingText } from "../controls/units";
import { benchPanel, useVoltagePorts, type PanelProps } from "../BenchPanel";
import { useBench } from "../useBench";
import type { Bin, Spectrum, SpectrumSettings } from "../spectrumTypes";
import { SpectrumLimits } from "./SpectrumLimits";
import { measurementBands, MeasurementControls, measurementReading } from "./SpectrumMeasurements";
import { TraceControls, traceLegend, traceLayers } from "./SpectrumTraces";
import { EnvelopePanel, zeroSpanDefaults } from "./SpectrumEnvelope";
import "../receiver.css";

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
  return <Rsx view="SpectrumDisplay" snapshot={{
    reference: "Ref " + referenceDbm + " " + unit, resolution: grid ? "Resolution " + hz(grid.resolutionHz) : "Awaiting sweep",
    label: grid ? "Peak " + describe(grid.peak, unit) : "No spectrum",
    bands: panel && grid ? measurementBands({panel, start, stop}) : [],
    traces: layers.flatMap(({trace: layer, name, color}) =>
      layer ? [{name, color, points: layer.bins.map(bin => x(bin) + "," + y(bin)).join(" ")}] : []),
    markers: markers.map(bin => ({x: x(bin), y: y(bin), label: describe(bin, unit)})),
    axis: [hz(start), "Span " + hz(stop-start), hz(stop)],
    limits: !testing ? null : stats?.sweeps
      ? (stats.failure ? "Fail · " + stats.failure : "Pass") + " · " + stats.passed + "/" + stats.sweeps + " passed (" + (100 * stats.passed / stats.sweeps).toFixed(1) + "%)"
      : "Limits active · awaiting sweep",
    peak: trace && describe(trace.peak, unit),
    delta: a && b && "Δ " + hz(b.frequencyHz - a.frequencyHz) + " · " + db(b.dbm === null || a.dbm === null ? null : b.dbm - a.dbm) + " dB",
    details: "Pair " + (panel?.pair ?? 1) + " · " + (panel?.limits?.nDb ?? -3) + " dB BW " + (bandwidth
      ? hz(bandwidth.widthHz) + " (" + hz(bandwidth.leftHz) + " – " + hz(bandwidth.rightHz) + ")" : "—"),
    legend: panel && traceLegend({panel, unit}),
    reading: panel && measurementReading(panel),
  }} />;
}

type SpectrumCommand =
  | {type:"stop" | "run" | "single" | "reset" | "storeReference" | "retry" | "zeroSpan" | "peak" | "normalize" | "tracking" | "powerSweep"}
  | {type:"tab"; value:string}
  | {type:"detector"; value:SpectrumSettings["detector"]}
  | {type:"pair"; value:number}
  | {type:"search"; value:"left" | "right" | "next"};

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
  const level = settings.trackingDbm + (settings.trackingOffsetDb ?? 0);
  const range = settings.powerRangeDb ?? 0;
  const unit = panel?.normalized ? "dB" : "dBm";
  const limits = panel?.limits ?? { excursionDb: 10, threshold: -90, nDb: -3 };
  function dispatch(command: SpectrumCommand)
  {
    switch (command.type) {
      case "retry": return retry();
      case "tab": return select(command.value);
      case "zeroSpan": return send({ zeroSpan: envelope ? null : zeroSpanDefaults(settings) });
      case "peak":
        if (trace) { void marker(0, trace.peak.frequencyHz); select("Markers"); }
        return;
      case "pair": return send({ selectPair: command.value });
      case "search": return send({ search: command.value });
      case "normalize": return send({ normalize: !panel?.normalized });
      case "detector": return change({ detector: command.value });
      case "tracking": return change({ tracking: !tracking });
      case "powerSweep": return change({ powerSweep: !settings.powerSweep });
      default: return send(command.type);
    }
  }
  return <Rsx view="SpectrumAnalyzer" snapshot={{
    connected: !!panel, ready, running, envelope: !!envelope, tracking, trace: !!trace, peak: trace?.peak.dbm != null,
    detail: envelope ? "Zero span · " + hz(envelope.settings.centerHz) : trace ? describe(trace.peak, unit) : hz(stopHz - startHz),
    error, retry: view.state === "error", tab, pair: panel?.pair ?? 1, detector: settings.detector,
    referenceError: panel?.referenceError || null, normalized: !!panel?.normalized, stored: !!panel?.hasReference,
    powerSweep: !!settings.powerSweep, level: db(level) + (settings.powerSweep ? " → " + db(level + range) : ""),
  }} send={dispatch} slots={{
    envelope: envelope && <EnvelopePanel envelope={envelope} settings={settings} running={running}
      apply={zeroSpan => send({ zeroSpan })} change={change} />,
    plot: <SpectrumPlot settings={settings} panel={panel} unit={unit} />,
    traces: <TraceControls settings={settings} change={change} />,
    markers: markersHz.map((value, i) =>
          <Dial label={"Marker " + (i + 1)} key={i} unit="Hz" min={0} max={1.5e9}
            coarse={rbwHz * 10} fine={rbwHz} value={value} onChange={frequency => marker(i, frequency)} />),
    fields: <>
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
          <Dial label="RBW" unit="Hz" min={1} max={1e8} logarithmic coarse={2} fine={1.01}
            value={rbwHz} onChange={rbwHz => change({ rbwHz })} />
          <Dial label="VBW" unit="Hz" min={1} max={1e8} logarithmic coarse={2} fine={1.01}
            value={vbwHz} onChange={vbwHz => change({ vbwHz })} />
        </>}
        {tab === "Markers" && <>
          <Dial label="N dB BW" unit="" min={-100} max={100} coarse={1} fine={0.1}
            value={limits.nDb} onChange={nDb => send({ limits: { ...limits, nDb } })} />
          <Dial label="Peak excursion (dB)" unit="" min={0} max={200} coarse={5} fine={1}
            value={limits.excursionDb} onChange={excursionDb => send({ limits: { ...limits, excursionDb } })} />
          <Dial label={`Peak threshold (${unit})`} unit="" min={-200} max={0} coarse={5} fine={1}
            value={limits.threshold} onChange={threshold => send({ limits: { ...limits, threshold } })} />
        </>}
    </>,
    input: port(0, "RF input"), output: port(1, "Tracking output"),
    tracking: <Dial label="Tracking (dBm)" unit="" min={-20} max={0} coarse={1} fine={0.1}
        value={settings.trackingDbm} onChange={trackingDbm => change({ trackingDbm })} />,
    power: <>
      <Dial label="Power range (dB)" unit="" min={0} max={20} coarse={1} fine={0.1}
        value={range} onChange={powerRangeDb => change({ powerRangeDb })} />
      <Dial label="TG level offset (dB)" unit="" min={-200} max={200} coarse={10} fine={1}
        value={settings.trackingOffsetDb ?? 0} onChange={trackingOffsetDb => change({ trackingOffsetDb })} />
    </>,
  }} />;
}

export const SpectrumPanel = benchPanel("spectrum", "Spectrum analyzer", "1.5 GHz", Receiver);
