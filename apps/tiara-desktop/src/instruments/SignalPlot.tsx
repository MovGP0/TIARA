import type { SignalCapture } from "./signalTypes";
import { readingText } from "./controls/units";

const volts = (value: number) => readingText(value, "V");
const time = (ps: number) => readingText(ps * 1e-12, "s");

function Spectrogram({ capture, firstHz }: { capture: SignalCapture; firstHz: number })
{
  const rows = capture.spectrogram;
  const count = rows[0].rmsVolts.length;
  const peak = Math.max(...rows.flatMap(row => row.rmsVolts));
  const top = firstHz + capture.binHz * (count - 1);
  function paint(value: number)
  {
    if (!value || !peak) { return "#102330"; }
    const intensity = Math.max(0, 1 + Math.log10(value / peak) / 4);
    return "hsl(" + (205 - intensity * 160) + " 85% " + (12 + 48 * intensity) + "%)";
  }
  return <>
    <div className="receiver-row"><b>Spectrogram</b><span>{readingText(firstHz, "Hz")} to {readingText(top, "Hz")}</span>
      <span>{readingText(capture.binHz, "Hz")}/bin</span></div>
    <svg role="img" aria-label="RMS voltage by frequency, earliest time at top"
      width="100%" height="124" viewBox={"0 0 " + count + " " + rows.length} preserveAspectRatio="none" shapeRendering="crispEdges">
      {rows.map(({ atPs, rmsVolts }, i) => <g key={i}>
        {rmsVolts.map((value, j) => <rect key={j} x={j} y={i} width={1} height={1} fill={paint(value)}>
          <title>{time(atPs)} · {readingText(firstHz + capture.binHz * j, "Hz")} · {volts(value)} RMS</title>
        </rect>)}
      </g>)}
    </svg>
    <div className="receiver-row">
      <span>↓ {time(rows[0].atPs)} to {time(rows.at(-1)!.atPs)}</span>
      <span>Peak {volts(peak)} RMS · 80 dB scale</span>
    </div>
  </>;
}

export function TimeRecord({ capture }: { capture: SignalCapture })
{
  const { startPs, stepPs, volts: samples, minVolts, maxVolts, triggerPs } = capture;
  const span = (samples.length - 1) * stepPs;
  const scale = Math.max(Math.abs(minVolts), Math.abs(maxVolts)) || 1;
  const points = samples.map((v, i) => i * 1000 / (samples.length - 1) + "," + (200 - 180 * (v / scale))).join(" ");
  const triggerX = triggerPs === null ? null : 1000 * (triggerPs - startPs) / span;
  return <>
    <div className="receiver-row">
      <b>Time trace</b><span>Min {volts(minVolts)}</span><span>Max {volts(maxVolts)}</span>
      <span>Mean {volts(capture.meanVolts)}</span>
    </div>
    <div className="receiver-grid" data-dual="true">
      <svg viewBox="0 0 1000 400" preserveAspectRatio="none" role="img" aria-label="Input voltage over time">
        <polyline points={points} />
        {triggerX !== null && <line x1={triggerX} y1={0} x2={triggerX} y2={400} />}
      </svg>
    </div>
    <div className="receiver-row"><span>{time(startPs)}</span>
      <b>{triggerPs === null ? "Auto" : "Trigger " + time(triggerPs)}</b>
      <span>{time(startPs + span)}</span></div>
  </>;
}

export function SignalPlot({ capture, firstHz = 0 }: { capture?: SignalCapture | null; firstHz?: number })
{
  if (!capture) { return <div className="receiver-screen"><div className="receiver-grid" />Awaiting capture</div>; }
  return <div className="receiver-screen sa-time">
    <TimeRecord capture={capture} />
    <Spectrogram capture={capture} firstHz={firstHz} />
  </div>;
}
