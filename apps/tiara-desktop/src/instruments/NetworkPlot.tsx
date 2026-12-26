import { bounds, type Network, type NetworkPoint, type NetworkSettings, type NetworkTrace } from "./networkTypes";
import { NetworkLimitOverlay, NetworkLimitStatus, limitRange } from "./NetworkLimits";
import type { MemoryView } from "./NetworkControls";
import { readingText } from "./controls/units";

const fixed = (value?: number | null) => value == null ? "—" : String(Number(value.toFixed(3)));
const hz = (value: number) => readingText(value, "Hz");
const seconds = (value?: number | null) => value == null ? "—" : readingText(value, "s");

interface Layers {
  trace: NetworkTrace;
  memory?: NetworkPoint[];
  data: boolean;
  limits: Network["limits"];
}

function Plane({ trace, polar, data, memory }: Layers & { polar: boolean })
{
  const scale = 106 * Math.max(1, ...trace.points.map(point => point.magnitude), ...(memory ?? []).map(point => point.magnitude));
  const grid = [0.2, 0.5, 1, 2, 5];
  const path = (points: NetworkPoint[]) => points.map((p, i) => (i === 0 || p.band !== points[i - 1].band ? "M" : "L")
    + p.real * 100 + " " + -p.imaginary * 100).join(" ");
  return <svg className="network-smith" viewBox={[-scale, -scale, 2 * scale, 2 * scale].join(" ")}
    role="img" aria-label={polar ? "Polar plot" : "Smith chart"}>
    <circle r={100} />
    <path d="M-100 0H100" />
    {polar ? <>
      {[25, 50, 75].map(r => <circle key={r} r={r} />)}
      {[30, 60, 90, 120, 150].map(angle => <path key={angle} d="M-100 0H100" transform={"rotate(" + angle + ")"} />)}
    </> : <>
      {grid.map(r => <circle key={r} cx={100 * r / (r + 1)} r={100 / (r + 1)} />)}
      {grid.flatMap(x => [x, -x]).map(x =>
      {
        const re = 100 * (x * x - 1) / (x * x + 1);
        const im = -200 * x / (x * x + 1);
        const radius = 100 / Math.abs(x);
        return <path key={x} d={["M", re, im, "A", radius, radius, 0, 0, x < 0 ? 1 : 0, 100, 0].join(" ")} />;
      })}
    </>}
    {memory && <path d={path(memory)} stroke="#96f2cc" strokeWidth={2} strokeDasharray="5 3" vectorEffect="non-scaling-stroke" />}
    {data && <path d={path(trace.points)} stroke="#ffda64" strokeWidth={2} vectorEffect="non-scaling-stroke" />}
    {data && trace.markers.map((p, i) => p && <circle key={i} cx={100 * p.real} cy={-100 * p.imaginary}
      r={scale / 40} fill={i ? "#ebbaff" : "#72ddff"} />)}
  </svg>;
}

const axes = {
  magnitude: ["Magnitude", "dB", (p: NetworkPoint) => p.db],
  phase: ["Phase", "°", (p: NetworkPoint) => p.phaseDegrees],
  delay: ["Group delay", "s", (p: NetworkPoint) => p.delaySeconds],
  unwrapped: ["Unwrapped phase", "°", (p: NetworkPoint) => p.unwrappedDegrees],
  swr: ["SWR", "", (p: NetworkPoint) => p.matching?.swr],
} as const;

function Response({ settings, trace, mode, limits, data, memory }: Layers & { settings: NetworkSettings; mode: keyof typeof axes })
{
  const { startHz, stopHz } = bounds(settings);
  const x = (p: NetworkPoint) => 1000 * (settings.logarithmic ?
    (Math.log(p.frequencyHz) - Math.log(startHz)) / (Math.log(stopHz) - Math.log(startHz)) : (p.frequencyHz - startHz) / (stopHz - startHz));
  const [title, unit, value] = axes[mode];
  const values = [...(data ? trace.points : []), ...(memory ?? [])].map(value);
  const finite = [...values.filter(v => v != null), ...limitRange(limits, mode)];
  const low = Math.min(...finite);
  const high = Math.max(...finite);
  let min = mode === "swr" ? 1 : Math.min(0, low);
  let max = Math.max(0, high);
  if (mode === "phase") { min = -180; max = 180; }
  else if (mode === "magnitude") { max = Math.ceil(max / 10) * 10; min = Math.min(max - 10, Math.floor(min / 10) * 10); }
  else if (max <= min) { max = min + 1; }
  function path(points: NetworkPoint[])
  {
    let move = true;
    let d = "";
    points.forEach((p, i) =>
    {
      const v = value(p);
      if (v == null) { move = true; return; }
      move ||= p.band !== points[i - 1]?.band;
      d += (move ? "M" : "L") + x(p) + " " + 400 * ((max - v) / (max - min));
      move = false;
    });
    return d;
  }
  const label = (n: number) => unit === "s" ? seconds(n) : fixed(n) + unit;
  return <>
    <div className="receiver-row"><b>{title}</b><span>{finite.length ? label(min) + " to " + label(max) : "No finite values"}</span></div>
    <div className="receiver-grid" data-dual={settings.format === "bode"}>
      <svg viewBox="0 0 1000 400" preserveAspectRatio="none" role="img" aria-label={title}>
        {memory && <path d={path(memory)} style={{ stroke: "#96f2cc", strokeDasharray: "5 3" }} />}
        {data && <path d={path(trace.points)} />}
        {data && <NetworkLimitOverlay limits={limits} settings={settings} mode={mode} trace={trace} min={min} max={max} />}
        {data && trace.markers.map((p, i) => p && <line key={i} x1={x(p)} x2={x(p)} y1={0} y2={400} style={{ stroke: i ? "#ebbaff" : "#72ddff" }} />)}
      </svg>
    </div>
  </>;
}

function complex([r, x]: [number, number], unit: string)
{
  return readingText(r, unit) + (x < 0 ? " − j" : " + j") + readingText(Math.abs(x), unit);
}

function marker(point: NetworkPoint, format: NetworkSettings["format"])
{
  const match = point.matching;
  const swr = match?.swr == null ? (Math.abs(point.magnitude - 1) < 1e-12 ? "∞" : "—") : fixed(match.swr);
  return <>
    {hz(point.frequencyHz)} · {fixed(point.db)} dB · {fixed(point.phaseDegrees)}°
    {format === "smith" && <> · {fixed(point.real)} {point.imaginary < 0 ? "−" : "+"} j{fixed(Math.abs(point.imaginary))}</>}
    {format === "polar" && <> · |S| {readingText(point.magnitude, "")}</>}
    {format === "unwrapped" && <> · φ {fixed(point.unwrappedDegrees)}°</>}
    {format === "delay" && <> · τ {seconds(point.delaySeconds)}{point.apertureHz != null && <> at Δf {hz(point.apertureHz)}</>}</>}
    {match && <div>SWR {swr} · Z {match.impedance ? complex(match.impedance, "Ω") : "∞ (open)"} · Y {match.admittance ? complex(match.admittance, "S") : "∞ (short)"}</div>}
  </>;
}

function delta(points: NetworkTrace["markers"], { referenceMarker, format }: NetworkSettings)
{
  if (referenceMarker == null) { return null; }
  const a = points[referenceMarker];
  const b = points[1 - referenceMarker];
  if (!a || !b) { return <div>Δ unavailable</div>; }
  const difference = (x?: number | null, y?: number | null) => x == null || y == null ? null : y - x;
  return <div className="receiver-row"><b>Δ M{2 - referenceMarker} − M{referenceMarker + 1}</b>
    <span>{hz(b.frequencyHz - a.frequencyHz)} · {fixed(difference(a.db, b.db))} dB · {fixed(difference(a.phaseDegrees, b.phaseDegrees))}°
      {format === "delay" && <> · {seconds(difference(a.delaySeconds, b.delaySeconds))}</>}
      {format === "unwrapped" && <> · φ {fixed(difference(a.unwrappedDegrees, b.unwrappedDegrees))}°</>}
      {format === "swr" && <> · SWR {fixed(difference(a.matching?.swr, b.matching?.swr))}</>}
    </span></div>;
}

export function NetworkPlot({ panel, settings, memoryView }: { panel?: Network; settings: NetworkSettings; memoryView: MemoryView })
{
  const { parameter, format, referenceOhms } = settings;
  const { startHz, stopHz } = bounds(settings);
  const trace = panel?.trace;
  const active = panel?.calibration?.active;
  const memory = memoryView !== "data" ? panel?.processing?.memory ?? undefined : undefined;
  const data = !memory || memoryView !== "memory";
  const math = panel?.processing?.math ?? "off";
  const extended = panel?.processing?.extensions.some(port => port.enabled);
  const layers = { data, memory, limits: panel?.limits };
  return <div className="receiver-screen">
    <div className="receiver-row"><b>{parameter.toUpperCase()} · {readingText(referenceOhms, "Ω")}</b>
      <span>{active?.toUpperCase() ?? (settings.fixture ? "Raw fixture" : "Direct")}{trace?.calibrated && " · Normalized"}</span></div>
    {(memory || extended || math !== "off") && <div className="receiver-row">
      {data && <b>Data{math !== "off" && ` · ${math}`}{extended && " · Port extension"}</b>}
      {memory && <span style={{ color: "#96f2cc" }}>Memory</span>}
    </div>}
    <NetworkLimitStatus limits={panel?.limits} />
    {!trace ? <div className="receiver-grid" /> :
      format === "smith" || format === "polar" ? <Plane {...layers} trace={trace} polar={format === "polar"} /> :
        format === "bode" ? <><Response {...layers} trace={trace} settings={settings} mode="magnitude" />
          <Response {...layers} trace={trace} settings={settings} mode="phase" /></> :
          <Response {...layers} trace={trace} settings={settings} mode={format} />}
    <div className="receiver-row"><span>{hz(startHz)}</span><b>{!!settings.segments?.length && "Segment · "}{settings.logarithmic ? "Log" : "Linear"}</b><span>{hz(stopHz)}</span></div>
    {data && trace?.markers.map((point, i) =>
    {
      const mode = panel?.markers?.[i];
      const tracking = typeof mode === "object" && "tracking" in mode;
      return <div key={i} className="network-marker">
        M{i + 1}{settings.referenceMarker === i && " Ref"}{tracking ? " Track" : typeof mode === "object" && " Fixed"} · {point ? marker(point, format) : tracking ? "No match" : "Sweep gap"}
      </div>;
    })}
    {data && trace && delta(trace.markers, settings)}
  </div>;
}
