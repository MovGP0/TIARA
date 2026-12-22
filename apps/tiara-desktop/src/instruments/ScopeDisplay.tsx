import { readingText } from "./controls/units";
import type { Capture, Scope, ScopeSettings, Vertical } from "./scopeTypes";

export const colors = ["ch1", "ch2", "ch3", "ch4"] as const;
const x = (div: number) => 500 + div * 100;
const y = (div: number) => 400 - div * 100;
const row = (volts: number, channel: Vertical) => y((volts + channel.offsetVolts) / channel.voltsPerDiv);
const grid = Array.from({ length: 11 }, (_, i) => "M" + i * 100 + " 0v800" +
  (i <= 8 ? "M0 " + i * 100 + "h1000" : "")).join("");
const ticks = Array.from({ length: 51 }, (_, i) => "M" + i * 20 + " 393v14" +
  (i <= 40 ? "M493 " + i * 20 + "h14" : "")).join("");

function Traces({ capture, settings, stored }: { capture: Capture; settings: ScopeSettings; stored: boolean })
{
  return <g className={stored ? "scope-reference" : "scope-samples"}>
    {capture.channels.map((trace, index) =>
    {
      const channel = settings.channels[index];
      if (!trace || !channel.enabled) { return null; }
      // Reference and frozen traces retain their own sample spacing. Align
      // captures by trigger instant, or by midpoint for a free-running sweep.
      const origin = capture.triggerSeconds === null ? (trace.volts.length - 1) * capture.stepSeconds / 2
        : capture.triggerSeconds - capture.startSeconds;
      const points = trace.volts.map((value, i) =>
      {
        const col = x(settings.positionDiv + (i * capture.stepSeconds - origin) / settings.secondsPerDiv);
        return col.toFixed(2) + "," + row(value, channel).toFixed(2);
      });
      return <polyline key={index} className="vi-trace" data-channel={colors[index]} points={points.join(" ")} />;
    })}
  </g>;
}

export function ScopeDisplay({ settings, scope, selected }: {
  settings: ScopeSettings; scope?: Scope; selected: number;
})
{
  const { trigger, cursors, positionDiv, secondsPerDiv, channels } = settings;
  const capture = scope?.capture;
  const level = row(trigger.levelVolts, channels[trigger.source]);
  const m = capture?.channels[selected]?.measurements;
  const measurements = [
    ["Vpp", m?.peakToPeakVolts], ["RMS", m?.rmsVolts], ["Mean", m?.meanVolts],
    ["Min", m?.minVolts], ["Max", m?.maxVolts], ["Freq", m?.frequencyHz],
  ] as const;
  const delta = (cursors.timeDiv[1] - cursors.timeDiv[0]) * secondsPerDiv;
  return <div className="scope-display">
    <div className="scope-info">
      <strong>{readingText(secondsPerDiv, "s")}/div</strong>
      <span>{capture ? readingText(1 / capture.stepSeconds, "Sa/s") : "— Sa/s"}</span>
      <span className="vi-trace" data-channel={colors[trigger.source]}>
        CH{trigger.source + 1} {trigger.slope === "rising" ? "↗" : "↘"} {readingText(trigger.levelVolts, "V")}
      </span>
      {scope?.stored && <span>┄ Stored</span>}
    </div>
    <svg viewBox="0 0 1000 800" preserveAspectRatio="none" role="img" aria-label="Voltage versus time, ten by eight divisions">
      <path d={grid} stroke="#344754" />
      <path d={"M500 0v800M0 400h1000" + ticks} stroke="#637b87" />
      <g className="scope-trigger">
        <path d={"M" + x(positionDiv) + " 0v800 M0 " + level + "h1000"} strokeDasharray="4 6" />
        <path d={"M" + x(positionDiv) + " 30l-16 -30h32Z M970 " + level + "l30 -16v32Z"} />
      </g>
      {scope?.stored && <Traces capture={scope.stored} settings={settings} stored />}
      {capture && <Traces capture={capture} settings={settings} stored={false} />}
      {cursors.enabled && [0, 1].map(i => <g className="scope-cursor" key={i}>
        <path d={"M" + x(cursors.timeDiv[i]) + " 0v800M0 " + y(cursors.voltageDiv[i]) + "h1000"}
          strokeDasharray={i ? "3 3" : "8 4"} />
        <text x={Math.min(968, x(cursors.timeDiv[i]) + 6)} y={42}>{i ? "B" : "A"}</text>
        <text x={8} y={Math.max(32, y(cursors.voltageDiv[i]) - 8)}>{i ? "B" : "A"}</text>
      </g>)}
    </svg>
    <div className="scope-measurements" role="group" aria-label={"CH" + (selected + 1) + " measurements"}>
      {measurements.map(([label, value]) => <div key={label}>
        <small>{label}</small>
        <b className="vi-trace" data-channel={colors[selected]}>
          {value == null ? "—" : readingText(value, label === "Freq" ? "Hz" : "V")}
        </b>
      </div>)}
    </div>
    {cursors.enabled && <div className="scope-info">
      <span>Δt {readingText(delta, "s")}</span>
      <span>1/Δt {delta ? readingText(1 / Math.abs(delta), "Hz") : "—"}</span>
      <span>ΔV {readingText((cursors.voltageDiv[1] - cursors.voltageDiv[0]) * channels[cursors.source].voltsPerDiv, "V")}</span>
    </div>}
  </div>;
}
