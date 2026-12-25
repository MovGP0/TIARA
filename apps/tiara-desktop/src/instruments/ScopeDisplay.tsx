import { readingText } from "./controls/units";
import type { Scope, ScopeSettings } from "./scopeTypes";

import { ScopeDecodeOverlay } from "./ScopeTrigger.tsx";
import { AnalysisOverlay } from "./analysis/ScopeAnalysis";
import { analysisInputs, sampleX, origin, palette, path, xyPath, type Result, type ScopeView } from "./scopeView";

import { colors, row, Traces } from "./ScopeTraces";
export { colors } from "./ScopeTraces";
const x = (div: number) => 500 + div * 100;
const y = (div: number) => 400 - div * 100;
const grid = Array.from({ length: 11 }, (_, i) => "M" + i * 100 + " 0v800" +
  (i <= 8 ? "M0 " + i * 100 + "h1000" : "")).join("");
const ticks = Array.from({ length: 51 }, (_, i) => "M" + i * 20 + " 393v14" +
  (i <= 40 ? "M493 " + i * 20 + "h14" : "")).join("");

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
  return <div className="scope-display">
    <div className="scope-info">
      {screen.scales && (xy.enabled ? <strong>X CH{xy.x + 1} {readingText(xChannel.voltsPerDiv, unit(xy.x))}/div · Y CH{xy.y + 1} {readingText(yChannel.voltsPerDiv, unit(xy.y))}/div</strong>
        : <strong>{readingText(secondsPerDiv, "s")}/div</strong>)}
      <span>{capture ? readingText(1 / capture.stepSeconds, "Sa/s") : "— Sa/s"}</span>
      {settings.acquisition?.mode !== "roll" && <span className="vi-trace" data-channel={colors[trigger.source]}>
        CH{trigger.source + 1} {trigger.slope === "rising" ? "↗" : trigger.slope === "falling" ? "↘" : "↕"} {readingText(trigger.levelVolts, unit(trigger.source))}
      </span>}
      {scope?.stored && <span>┄ Stored</span>}
    </div>
    <svg viewBox="0 0 1000 800" preserveAspectRatio="none" role="img" aria-label={xy.enabled ? "X/Y voltage plot" : "Voltage versus time, ten by eight divisions"}>
      {screen.grid === "Full" && <path d={grid} stroke="#344754" />}
      {screen.grid !== "None" && <path d={"M500 0v800M0 400h1000" + ticks} stroke="#637b87" />}
      {xy.enabled ? <path className="scope-xy" d={plot ?? ""} stroke="#8ef2bb" fill="none" /> : <>
      {zoom && xData && <rect x={xData(zoom[0])} y={0} width={xData(zoom[1]) - xData(zoom[0])} height={800}
        fill="#47c8fa" fillOpacity={0.12} stroke="#47c8fa" />}
      {settings.acquisition?.mode !== "roll" && <g className="scope-trigger">
        <path d={"M" + x(positionDiv) + " 0v800 M0 " + level + "h1000"} strokeDasharray="4 6" />
        <path d={"M" + x(positionDiv) + " 30l-16 -30h32Z M970 " + level + "l30 -16v32Z"} />
      </g>}
      {view.references.map((r,i) => r?.enabled && <path key={i} className="scope-reference" stroke={palette[i % 4]}
        fill="none" strokeDasharray="5 3" d={path(r.values.length,
          j => x(positionDiv + (j * r.step - r.zero + r.shift) / secondsPerDiv),
          j => y((r.values[j] + r.offset) / r.scale))} />)}
      {scope?.stored && <Traces capture={scope.stored} settings={settings} screen={screen} stored />}
      {capture && <Traces capture={capture} settings={settings} screen={screen} live={scope?.frames?.selected == null} />}
      {capture && scope && <ScopeDecodeOverlay scope={scope} x={sampleX(capture, settings)} />}
      {capture && <AnalysisOverlay scope={scope} settings={settings} x={sampleX(capture, settings)} row={row} zoom={zoom}
        {...analysisInputs(view, results)} />}
      {capture && !screen.mathPane && results.map(({ values }, i) => {
        if (!values) { return null; }
        const curve = view.math[i];
        const start = origin(capture, values.length);
        return <path className="scope-math" key={i} stroke={palette[i]} fill="none"
          d={path(values.length, j => x(positionDiv + (j * capture.stepSeconds - start) / secondsPerDiv),
            j => y((values[j] + curve.offset) / curve.scale))} />;
      })}
      </>}
      {cursors.enabled && [0, 1].map(i => <g className="scope-cursor" key={i}>
        <path d={"M" + x(cursors.timeDiv[i]) + " 0v800M0 " + y(cursors.voltageDiv[i]) + "h1000"}
          strokeDasharray={i ? "3 3" : "8 4"} />
        <text x={Math.min(968, x(cursors.timeDiv[i]) + 6)} y={42}>{i ? "B" : "A"}</text>
        <text x={8} y={Math.max(32, y(cursors.voltageDiv[i]) - 8)}>{i ? "B" : "A"}</text>
      </g>)}
    </svg>
    {xy.enabled && !plot && <small>{plot === null ? "Connect and enable the X, Y and selected Z sources." : "All samples blanked"}</small>}
    {!xy.enabled && view.references.some(r => r?.enabled) && <div className="scope-info">
      {view.references.map((r,i) => r?.enabled && <span key={i} style={{ color: palette[i % 4] }}>
        Ref{i + 1} {r.label} · {readingText(r.scale, r.unit)}/div
      </span>)}
    </div>}
    {!xy.enabled && view.math.some(c => c.enabled) && <div className="scope-info">
      {view.math.map((curve, i) => curve.enabled && <span key={i} style={{ color: palette[i] }}>
        {curve.label || "Math" + (i + 1)} · {results[i].error || readingText(curve.scale, results[i].unit) + "/div"}
      </span>)}
    </div>}
    <div className="scope-measurements" role="group" aria-label={"CH" + (selected + 1) + " measurements"}>
      {measurements.map(([label, value]) => <div key={label}>
        <small>{label}</small>
        <b className="vi-trace" data-channel={colors[selected]}>
          {value == null ? "—" : readingText(value, label === "Freq" ? "Hz" : unit(selected))}
        </b>
      </div>)}
    </div>
    {cursors.enabled && xy.enabled && <div className="scope-info">
      {[0, 1].map(i => <span key={i}>{i ? "B" : "A"} ({readingText(cursors.timeDiv[i] * xChannel.voltsPerDiv - xChannel.offsetVolts, unit(xy.x))}, {readingText(cursors.voltageDiv[i] * yChannel.voltsPerDiv - yChannel.offsetVolts, unit(xy.y))})</span>)}
      <span>ΔX {readingText((cursors.timeDiv[1] - cursors.timeDiv[0]) * xChannel.voltsPerDiv, unit(xy.x))}</span>
      <span>ΔY {readingText((cursors.voltageDiv[1] - cursors.voltageDiv[0]) * yChannel.voltsPerDiv, unit(xy.y))}</span>
    </div>}
    {cursors.enabled && !xy.enabled && <div className="scope-info">
      <span>Δt {readingText(delta, "s")}</span>
      <span>1/Δt {delta ? readingText(1 / Math.abs(delta), "Hz") : "—"}</span>
      <span>ΔV {readingText((cursors.voltageDiv[1] - cursors.voltageDiv[0]) * channels[cursors.source].voltsPerDiv, unit(cursors.source))}</span>
    </div>}
  </div>;
}
