import { readingText } from "../controls/units";
import type { Scope, ScopeSettings } from "../scopeTypes";

import { decodedWords } from "./ScopeBus";
import { Rsx } from "../Rsx";
import { useAnalysisOverlay } from "../analysis/ScopeAnalysis";
import { analysisInputs, sampleX, origin, palette, path, xyPath, type Result, type ScopeView } from "../scopeView";

import { row, useTraces } from "./ScopeTraces";
export { colors } from "./ScopeTraces";
const x = (div: number) => 500 + div * 100;
const y = (div: number) => 400 - div * 100;
export function ScopeDisplay({ settings, scope, selected, view, results, zoom }: {
  zoom?: [number, number];
  view: ScopeView; results: Result[];
  settings: ScopeSettings; scope?: Scope; selected: number;
})
{
  const { trigger, cursors, positionDiv, secondsPerDiv, channels } = settings;
  const capture = scope?.capture;
  const { xy, screen } = view;
  const xData = capture && sampleX(capture, settings);
  const unit = (i: number) => channels[i].unit ?? "V";
  const plot = xy.enabled ? xyPath(capture, xy, channels) : null;
  const xChannel = channels[xy.x], yChannel = channels[xy.y];
  const level = row(trigger.levelVolts, channels[trigger.source]);
  const m = capture?.channels[selected]?.measurements;
  const measurements = [
    ["Vpp", m?.peakToPeakVolts], ["RMS", m?.rmsVolts], ["Mean", m?.meanVolts],
    ["Min", m?.minVolts], ["Max", m?.maxVolts], ["Freq", m?.frequencyHz],
  ] as const;
  const delta = (cursors.timeDiv[1] - cursors.timeDiv[0]) * secondsPerDiv;
  const overlay = useAnalysisOverlay({ scope, settings, x: xData ?? x, row, zoom, ...analysisInputs(view, results) });
  const stored = useTraces({ capture: scope?.stored, settings, screen, stored: true });
  const samples = useTraces({ capture, settings, screen, live: !xy.enabled && scope?.frames?.selected == null });
  const refs = xy.enabled ? [] : view.references.flatMap((r, i) => r?.enabled ? [{
    color: palette[i % 4], label: "Ref" + (i + 1) + " " + r.label + " · " + readingText(r.scale, r.unit) + "/div",
    d: path(r.values.length, j => x(positionDiv + (j * r.step - r.zero + r.shift) / secondsPerDiv),
      j => y((r.values[j] + r.offset) / r.scale)),
  }] : []);
  const math = xy.enabled ? [] : view.math.flatMap((curve, i) => {
    if (!curve.enabled) { return []; }
    const { values, error, unit } = results[i];
    const label = (curve.label || "Math" + (i + 1)) + " · " + (error || readingText(curve.scale, unit) + "/div");
    const start = capture && values ? origin(capture, values.length) : 0;
    return [{ color: palette[i], label, d: values && capture && !screen.mathPane
      ? path(values.length, j => x(positionDiv + (j * capture.stepSeconds - start) / secondsPerDiv),
        j => y((values[j] + curve.offset) / curve.scale)) : undefined }];
  });
  const cursorInfo = !cursors.enabled ? [] : xy.enabled ? [
    ...["A", "B"].map((letter, i) => letter + " (" + readingText(cursors.timeDiv[i] * xChannel.voltsPerDiv - xChannel.offsetVolts, unit(xy.x))
      + ", " + readingText(cursors.voltageDiv[i] * yChannel.voltsPerDiv - yChannel.offsetVolts, unit(xy.y)) + ")"),
    "ΔX " + readingText((cursors.timeDiv[1] - cursors.timeDiv[0]) * xChannel.voltsPerDiv, unit(xy.x)),
    "ΔY " + readingText((cursors.voltageDiv[1] - cursors.voltageDiv[0]) * yChannel.voltsPerDiv, unit(xy.y)),
  ] : [
    "Δt " + readingText(delta, "s"), "1/Δt " + (delta ? readingText(1 / Math.abs(delta), "Hz") : "—"),
    "ΔV " + readingText((cursors.voltageDiv[1] - cursors.voltageDiv[0]) * channels[cursors.source].voltsPerDiv, unit(cursors.source)),
  ];
  return <Rsx view="ScopeDisplay" snapshot={{
    scale: !screen.scales ? undefined : xy.enabled
      ? "X CH" + (xy.x + 1) + " " + readingText(xChannel.voltsPerDiv, unit(xy.x)) + "/div · Y CH" + (xy.y + 1) + " " + readingText(yChannel.voltsPerDiv, unit(xy.y)) + "/div"
      : readingText(secondsPerDiv, "s") + "/div",
    rate: capture ? readingText(1 / capture.stepSeconds, "Sa/s") : "— Sa/s",
    trigger: settings.acquisition?.mode === "roll" ? undefined : {
      channel: trigger.source + 1, slope: trigger.slope, value: readingText(trigger.levelVolts, unit(trigger.source)),
      position: x(positionDiv), level,
    },
    grid: screen.grid, xy: xy.enabled, plot, zoom: zoom && xData ? zoom.map(xData) : undefined,
    stored, samples, refs, math, overlay, words: capture && scope && xData ? decodedWords({ scope, x: xData }) : [],
    cursors: cursors.enabled ? [0, 1].map(i => [x(cursors.timeDiv[i]), y(cursors.voltageDiv[i])]) : [],
    cursorInfo, channel: selected + 1,
    measurements: measurements.map(([label, value]) => [label, value == null ? "—" : readingText(value, label === "Freq" ? "Hz" : unit(selected))]),
  }} />;
}
