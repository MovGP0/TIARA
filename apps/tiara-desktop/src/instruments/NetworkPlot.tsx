import type { NetworkPoint, NetworkSettings, NetworkTrace } from "./networkTypes";
import { readingText } from "./controls/units";

const fixed = (value: number | null) => value === null ? "—" : String(Number(value.toFixed(3)));
const hz = (value: number) => readingText(value, "Hz");

function Smith({ trace }: { trace: NetworkTrace })
{
  const coordinates = (point: NetworkPoint) => point.real * 100 + "," + -point.imaginary * 100;
  const scale = 106 * Math.max(1, ...trace.points.map(point => point.magnitude));
  const grid = [0.2, 0.5, 1, 2, 5];
  return <svg className="network-smith" viewBox={[-scale, -scale, 2 * scale, 2 * scale].join(" ")}
    role="img" aria-label="Smith chart">
    <circle r={100} />
    <path d="M-100 0H100" />
    {/* Constant normalized resistance circles and reactance arcs in the reflection plane. */}
    {grid.map(r => <circle key={r} cx={100 * r / (r + 1)} r={100 / (r + 1)} />)}
    {grid.flatMap(x => [x, -x]).map(x =>
    {
      const re = 100 * (x * x - 1) / (x * x + 1);
      const im = -200 * x / (x * x + 1);
      const radius = 100 / Math.abs(x);
      return <path key={x} d={["M", re, im, "A", radius, radius, 0, 0, x < 0 ? 1 : 0, 100, 0].join(" ")} />;
    })}
    <polyline points={trace.points.map(coordinates).join(" ")} />
    {trace.markers.map((p, i) => <circle key={i} cx={100 * p.real} cy={-100 * p.imaginary}
      r={scale / 40} fill={i ? "#ebbaff" : "#72ddff"} />)}
  </svg>;
}

function Response({ settings, trace, phase }: { settings: NetworkSettings; trace: NetworkTrace; phase: boolean })
{
  const { startHz, stopHz, logarithmic } = settings;
  const x = (p: NetworkPoint) => 1000 * (logarithmic ?
    Math.log(p.frequencyHz / startHz) / Math.log(stopHz / startHz) : (p.frequencyHz - startHz) / (stopHz - startHz));
  const values = trace.points.map(point => phase ? point.phaseDegrees : point.db);
  const finite = values.filter(v => v !== null);
  const max = phase ? 180 : Math.ceil(Math.max(0, ...finite) / 10) * 10;
  const min = phase ? -180 : Math.min(max - 10, Math.floor(Math.min(0, ...finite) / 10) * 10);
  let move = true;
  let d = "";
  values.forEach((v, i) =>
  {
    if (v === null) { move = true; return; }
    d += (move ? "M" : "L") + x(trace.points[i]) + " " + 400 * (max - v) / (max - min);
    move = false;
  });
  const title = phase ? "Phase" : "Magnitude";
  return <>
    <div className="receiver-row"><b>{title}</b><span>{min} to {max} {phase ? "°" : "dB"}</span></div>
    <div className="receiver-grid" data-dual={settings.format === "bode"}>
      <svg viewBox="0 0 1000 400" preserveAspectRatio="none" role="img" aria-label={title}>
        <path d={d} />
        {trace.markers.map((p, i) => <line key={i} x1={x(p)} x2={x(p)} y1={0} y2={400} />)}
      </svg>
    </div>
  </>;
}

export function NetworkPlot({ trace, settings }: { trace?: NetworkTrace | null; settings: NetworkSettings })
{
  const { parameter, format, referenceOhms, startHz, stopHz } = settings;
  return <div className="receiver-screen">
    <div className="receiver-row"><b>{parameter.toUpperCase()} · {readingText(referenceOhms, "Ω")}</b>
      <span>{trace?.calibrated ? "Normalized" : "Uncalibrated"}</span></div>
    {!trace ? <div className="receiver-grid" /> :
      format === "smith" ? <Smith trace={trace} /> : <>
        {format !== "phase" && <Response trace={trace} settings={settings} phase={false} />}
        {format !== "magnitude" && <Response trace={trace} settings={settings} phase />}
      </>}
    <div className="receiver-row"><span>{hz(startHz)}</span><b>{settings.logarithmic ? "Log" : "Linear"}</b><span>{hz(stopHz)}</span></div>
    {trace?.markers.map((point, i) => <div key={i} className="network-marker">
      {i + 1} · {hz(point.frequencyHz)} · {fixed(point.db)} dB · {fixed(point.phaseDegrees)}°
      {format === "smith" && <> · {fixed(point.real)} {point.imaginary < 0 ? "−" : "+"} j{fixed(Math.abs(point.imaginary))}</>}
    </div>)}
  </div>;
}
