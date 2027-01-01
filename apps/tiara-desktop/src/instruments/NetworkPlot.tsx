import { Rsx } from "./Rsx";
import { bounds, type Network, type NetworkPoint, type NetworkSettings, type NetworkTrace } from "./networkTypes";
import { limitOverlay, limitRange } from "./NetworkLimits";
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

function plane({ trace, polar, data, memory }: Layers & { polar: boolean })
{
  const scale = 106 * Math.max(1, ...trace.points.map(point => point.magnitude), ...(memory ?? []).map(point => point.magnitude));
  const path = (points: NetworkPoint[]) => points.map((p, i) => (i === 0 || p.band !== points[i - 1].band ? "M" : "L")
    + p.real * 100 + " " + -p.imaginary * 100).join(" ");
  return {
    scale, polar, memory: memory && path(memory), data: data ? path(trace.points) : null,
    markers: data ? trace.markers.map(p => p && [100 * p.real, -100 * p.imaginary]) : [],
  };
}

const axes = {
  magnitude: ["Magnitude", "dB", (p: NetworkPoint) => p.db],
  phase: ["Phase", "°", (p: NetworkPoint) => p.phaseDegrees],
  delay: ["Group delay", "s", (p: NetworkPoint) => p.delaySeconds],
  unwrapped: ["Unwrapped phase", "°", (p: NetworkPoint) => p.unwrappedDegrees],
  swr: ["SWR", "", (p: NetworkPoint) => p.matching?.swr],
} as const;

function response({ settings, trace, mode, limits, data, memory }: Layers & { settings: NetworkSettings; mode: keyof typeof axes })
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
  return {
    title, range: finite.length ? label(min) + " to " + label(max) : "No finite values",
    memory: memory && path(memory), data: data ? path(trace.points) : null,
    limits: data ? limitOverlay({ limits, settings, mode, trace, min, max }) : null,
    markers: data ? trace.markers.map(p => p && x(p)) : [],
  };
}

function complex([r, x]: [number, number], unit: string)
{
  return readingText(r, unit) + (x < 0 ? " − j" : " + j") + readingText(Math.abs(x), unit);
}

function marker(point: NetworkPoint, format: NetworkSettings["format"])
{
  const match = point.matching;
  const swr = match?.swr == null ? (Math.abs(point.magnitude - 1) < 1e-12 ? "∞" : "—") : fixed(match.swr);
  let reading = hz(point.frequencyHz) + " · " + fixed(point.db) + " dB · " + fixed(point.phaseDegrees) + "°";
  switch (format) {
    case "smith": reading += " · " + fixed(point.real) + (point.imaginary < 0 ? " − j" : " + j") + fixed(Math.abs(point.imaginary)); break;
    case "polar": reading += " · |S| " + readingText(point.magnitude, ""); break;
    case "unwrapped": reading += " · φ " + fixed(point.unwrappedDegrees) + "°"; break;
    case "delay":
      reading += " · τ " + seconds(point.delaySeconds);
      if (point.apertureHz != null) { reading += " at Δf " + hz(point.apertureHz); }
      break;
  }
  const matching = match && "SWR " + swr + " · Z " + (match.impedance ? complex(match.impedance, "Ω") : "∞ (open)") +
    " · Y " + (match.admittance ? complex(match.admittance, "S") : "∞ (short)");
  return { reading, matching };
}

function delta(points: NetworkTrace["markers"], { referenceMarker, format }: NetworkSettings)
{
  if (referenceMarker == null) { return null; }
  const a = points[referenceMarker];
  const b = points[1 - referenceMarker];
  if (!a || !b) { return {reference: referenceMarker}; }
  const difference = (x?: number | null, y?: number | null) => x == null || y == null ? null : y - x;
  let text = hz(b.frequencyHz - a.frequencyHz) + " · " + fixed(difference(a.db, b.db)) + " dB · " +
    fixed(difference(a.phaseDegrees, b.phaseDegrees)) + "°";
  switch (format) {
    case "delay": text += " · " + seconds(difference(a.delaySeconds, b.delaySeconds)); break;
    case "unwrapped": text += " · φ " + fixed(difference(a.unwrappedDegrees, b.unwrappedDegrees)) + "°"; break;
    case "swr": text += " · SWR " + fixed(difference(a.matching?.swr, b.matching?.swr)); break;
  }
  return { reference: referenceMarker, text };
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
  const limits = panel?.limits;
  const modes: (keyof typeof axes)[] = !trace || format === "smith" || format === "polar" ? [] :
    format === "bode" ? ["magnitude", "phase"] : [format];
  return <Rsx view="NetworkPlot" snapshot={{
    parameter: parameter.toUpperCase(), reference: readingText(referenceOhms, "Ω"),
    calibration: active?.toUpperCase() ?? (settings.fixture ? "Raw fixture" : "Direct"), normalized: !!trace?.calibrated,
    processing: data && (memory || extended || math !== "off")
      ? (math !== "off" ? " · " + math : "") + (extended ? " · Port extension" : "") : null,
    memory: !!memory, status: limits && { status: limits.status, failed: limits.violations.length, checked: limits.checked },
    plane: trace && (format === "smith" || format === "polar") ? plane({...layers, trace, polar: format === "polar"}) : null,
    responses: trace ? modes.map(mode => response({...layers, trace, settings, mode})) : [],
    start: hz(startHz), stop: hz(stopHz),
    axis: (settings.segments?.length ? "Segment · " : "") + (settings.logarithmic ? "Log" : "Linear"),
    markers: data && trace ? trace.markers.map((point, i) => {
      const mode = panel?.markers?.[i];
      const tracking = typeof mode === "object" && "tracking" in mode;
      return {
        mode: tracking ? " Track" : typeof mode === "object" ? " Fixed" : "",
        ...(point ? marker(point, format) : {reading: tracking ? "No match" : "Sweep gap"}),
      };
    }) : [],
    delta: data && trace ? delta(trace.markers, settings) : null,
  }} />;
}
