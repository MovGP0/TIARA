import type { CSSProperties } from "react";
import type { AnalysisPlot, PlotAxesData } from "../analysis";

export type AxisKey = "x" | "y";
export interface AxisFont
{
  family: string; sizePoints: number; bold: boolean; italic: boolean;
  underline: boolean; strikeout: boolean; color: string | null;
}
export type AxisNumberFormat = "general" | "fixed" | "scientific" | "decimal" | "engineering" | "archiveScientific";
export interface AxisFormatting
{
  divisions: number; precision: number; numberFormat: AxisNumberFormat;
  divideByFactor: number; axisFont: AxisFont; numberFont: AxisFont;
}
export interface AxisPresentation extends AxisFormatting
{
  lower: number; upper: number; scale: "linear" | "logarithmic" | "decibels";
  title: string; manualScale: boolean;
}
export type AxisPair = Record<AxisKey, AxisPresentation>;
export function defaultAxes(plot: PlotAxesData): AxisPair
{
  const font = (): AxisFont => ({ family: "Arial", sizePoints: 10, bold: false, italic: false, underline: false, strikeout: false, color: null });
  const axis = (title: string, logarithmic: boolean, range?: [number, number] | null, formatting?: AxisFormatting): AxisPresentation => ({ title, lower: range?.[0] ?? (logarithmic ? 1 : 0), upper: range?.[1] ?? (logarithmic ? 10 : 1),
    scale: logarithmic ? "logarithmic" : "linear", divisions: 5, precision: 5, numberFormat: "general", divideByFactor: 1,
    axisFont: font(), numberFont: font(), manualScale: !!range, ...formatting });
  const y = axis(plot.yLabel, plot.logarithmicY ?? false, plot.yRange, plot.yFormatting);
  if (plot.decibelsY) { y.scale = "decibels"; }
  return { x: axis(plot.xLabel, plot.logarithmic, plot.xRange, plot.xFormatting), y };
}
// Decibel samples and saved limits are already in dB. Only an ordinary log
// axis needs a coordinate transform here.
export function forward(value: number, axis: AxisPresentation) { return axis.scale === "logarithmic" ? Math.log10(value) : value; }
export function inverse(value: number, axis: AxisPresentation) { return axis.scale === "logarithmic" ? 10 ** value : value; }
export function validPoint(point: [number, number] | null, axes: AxisPair): point is [number, number]
{
  return !!point && Number.isFinite(forward(point[0], axes.x)) && Number.isFinite(forward(point[1], axes.y));
}
/** Round automatic limits outwards in plot coordinates. Log axes use decades. */
export function roundLimits(low: number, high: number, axis: AxisPresentation): [number, number]
{
  const step = (high - low) / axis.divisions;
  const unit = 10 ** Math.floor(Math.log10(step));
  const interval = axis.scale === "logarithmic" ? 1 : unit * ([1, 2, 5, 10].find(value => value * unit >= step) ?? 10);
  const min = Math.floor(low / interval) * interval;
  const max = Math.ceil(high / interval) * interval;
  const lower = inverse(min, axis);
  const upper = inverse(max, axis);
  if (!Number.isFinite(max - min) || !Number.isFinite(upper - lower) || min > low || max < high
    || lower >= upper || (axis.scale === "logarithmic" && lower <= 0)) { return [low, high]; }
  return [min, max];
}

export function digitalDomain(plot: AnalysisPlot, axis: AxisPresentation, adjust = false): [number, number]
{
  const limits = digitalLimits(plot, axis);
  if (!adjust || axis.manualScale) { return limits; }
  const [low, high] = roundLimits(forward(limits[0], axis), forward(limits[1], axis), axis);
  return [inverse(low, axis), inverse(high, axis)];
}

function digitalLimits(plot: AnalysisPlot, axis: AxisPresentation): [number, number]
{
  if (axis.manualScale) { return [axis.lower, axis.upper]; }
  let low = Infinity;
  let high = -Infinity;
  for (const { events } of plot.digital ?? [])
  {
    const first = axis.scale === "logarithmic" ? events.find(({ time }) => time > 0) : events[0];
    if (!first) { continue; }
    low = Math.min(low, first.time);
    high = Math.max(high, events[events.length - 1].time);
  }
  if (low < high && Number.isFinite(high - low) && forward(low, axis) < forward(high, axis)) { return [low, high]; }
  if (low === high)
  {
    const pad = axis.scale === "logarithmic" ? 0.5 : Math.max(Math.abs(low) / 10, 0.5);
    const middle = forward(low, axis);
    const limits = [inverse(middle - pad, axis), inverse(middle + pad, axis)] as const;
    if (limits.every(Number.isFinite) && limits[0] < limits[1] && (axis.scale !== "logarithmic" || limits[0] > 0)) { return [...limits]; }
  }
  return axis.scale === "logarithmic" ? [1, 10] : [0, 1];
}

const engineeringPrefixes = new Map([[-12, "p"], [-9, "n"], [-6, "µ"], [-3, "m"], [0, ""], [3, "k"], [6, "M"], [9, "G"], [12, "T"]]);

function engineeringExponent(value: number)
{
  return value === 0 ? 0 : Math.floor(Math.log10(Math.abs(value)) / 3) * 3;
}

/** Round a reading before choosing its prefix so 999.99999 mV becomes 1 V. */
export function engineeringReading(value: number, unit: string): string
{
  if (!Number.isFinite(value)) { return "—"; }
  if (value === 0) { return "0 " + unit; }
  const [mantissa, power] = value.toExponential(5).split("e").map(Number);
  const exponent = Math.floor(power / 3) * 3;
  const prefix = engineeringPrefixes.get(exponent);
  if (prefix === undefined) { return String(mantissa) + "e" + power + " " + unit; }
  const displayed = Number((mantissa * 10 ** (power - exponent)).toPrecision(6));
  return displayed + " " + prefix + unit;
}

/** Scale generated transient labels only. The stored axes, cursor values, and samples stay in base units. */
export function transientAxis(axis: AxisPresentation, bounds: [number, number], quantity: string, unit: string)
{
  if (axis.scale !== "linear" || axis.numberFormat !== "general" || axis.divideByFactor !== 1 || axis.manualScale) { return axis; }
  const extent = Math.max(Math.abs(bounds[0]), Math.abs(bounds[1]));
  const exponent = engineeringExponent(extent);
  const prefix = engineeringPrefixes.get(exponent);
  if (prefix === undefined) { return axis; }
  return { ...axis, title: quantity + " [" + prefix + unit + "]", divideByFactor: 10 ** exponent };
}

function archiveTick(number: number, step: number, format: AxisNumberFormat, precision: number): string
{
  // FUN_00F05E70 dispatches the legacy notation after division. The display
  // formatters suppress values below one hundredth of the tick-step decade.
  const decade = 10 ** Math.floor(Math.log10(Math.abs(step)));
  const value = Math.abs(number) < decade / 100 ? 0 : number;
  if (value === 0) { return value.toFixed(precision); }
  const exponent = Math.floor(Math.log10(Math.abs(value)));
  if (format === "decimal" && Math.abs(value) <= 1e6) { return value.toFixed(precision); }
  const mantissaExponent = format === "engineering" ? engineeringExponent(value) : exponent;
  const suffix = format === "engineering" ? engineeringPrefixes.get(mantissaExponent) : undefined;
  const [mantissa, scientificExponent] = value.toExponential().split("e").map(Number);
  const scaled = (mantissa * 10 ** (scientificExponent - mantissaExponent)).toFixed(precision);
  return scaled + (suffix ?? (mantissaExponent === 0 ? "" : `E${mantissaExponent}`));
}

// The saved caption and suffix straddle the multiplier. Keep the title in
// base units while editing and saving, even when automatic scaling changes.
function displayFactor(axis: AxisPresentation, low: number, high: number)
{
  const automatic = 10 ** engineeringExponent(low || high);
  return axis.divideByFactor || (Number.isFinite(automatic) && automatic > 0 ? automatic : 1);
}

export function nativeAxisTitle(axis: AxisPresentation, suffix: string | undefined, min: number, max: number)
{
  if (suffix === undefined) { return axis.title; }
  const factor = displayFactor(axis, inverse(min, axis), inverse(max, axis));
  if (factor === 1) { return axis.title; }
  if (!suffix || !axis.title.endsWith(suffix)) { return `${axis.title} × ${factor}`; }
  const caption = axis.title.slice(0, -suffix.length);
  const exponent = Math.round(Math.log10(factor));
  const prefix = Math.abs(factor / 10 ** exponent - 1) < 1e-12 ? engineeringPrefixes.get(exponent) : undefined;
  return caption + (prefix ?? `${factor} `) + suffix;
}

export function axisTicks(minimum: number, maximum: number, axis: AxisPresentation, wholeNumbers = false)
{
  const integers = wholeNumbers && axis.scale === "linear";
  const span = maximum - minimum;
  const interval = span / axis.divisions;
  const step = integers ? Math.max(1, Math.ceil(interval)) : interval;
  const first = integers ? Math.ceil(minimum / step) * step : minimum;
  const count = integers ? Math.floor((maximum - first) / step) + 1 : axis.divisions + 1;
  const low = inverse(minimum, axis);
  const high = inverse(maximum, axis);
  const archiveStep = inverse(step, axis);
  // FUN_01CD66B0 raises display precision when the stored precision would
  // collapse adjacent ticks in the current range.
  const precision = high - low >= 1e-14 && Number.isFinite(archiveStep) && archiveStep > 0
    ? Math.min(100, Math.max(axis.precision, engineeringExponent(high) - Math.floor(Math.log10((high - low) / axis.divisions))))
    : axis.precision;
  // An archived divisor of zero requests the engineering scale of the first
  // nonzero bound (FUN_00F06430).
  const factor = displayFactor(axis, low, high);
  return Array.from({ length: count }, (_, index) =>
  {
    const coordinate = !integers && index === axis.divisions ? maximum : first + step * index;
    const fraction = integers ? (coordinate - minimum) / span : index / axis.divisions;
    const value = inverse(coordinate, axis) / factor;
    const label = integers && axis.numberFormat === "general" ? String(value) : formatTick(value, axis, archiveStep, precision);
    return { fraction, label };
  });
}

function formatTick(number: number, axis: AxisPresentation, step: number, archivePrecision: number)
{
  if (!Number.isFinite(number)) { return "Out of range"; }
  if (axis.numberFormat === "fixed") { return number.toFixed(axis.precision); }
  if (axis.numberFormat === "scientific") { return number.toExponential(axis.precision); }
  if (axis.numberFormat === "general") { return number.toPrecision(axis.precision); }
  return archiveTick(number, step, axis.numberFormat, archivePrecision);
}
export function fontStyle(font: AxisFont): CSSProperties
{
  return { fontFamily: font.family, fontSize: `${font.sizePoints}pt`, fontWeight: font.bold ? "bold" : "normal", fontStyle: font.italic ? "italic" : "normal",
    textDecoration: [font.underline ? "underline" : "", font.strikeout ? "line-through" : ""].join(" ").trim() || "none", fill: font.color ?? undefined };
}

export function fontColorChannels(color: string | null): { rgb: string; alpha: number }
{
  if (color === null) { return { rgb: "#ffffff", alpha: 255 }; }
  if (!/^#[0-9a-f]{6}([0-9a-f]{2})?$/i.test(color)) { throw new Error("Axis font color must be #RRGGBB or #RRGGBBAA."); }
  return { rgb: color.slice(0, 7), alpha: color.length === 9 ? Number.parseInt(color.slice(7), 16) : 255 };
}

export function fontColor(rgb: string, alpha: number): string
{
  if (!/^#[0-9a-f]{6}$/i.test(rgb)) { throw new Error("Axis font RGB must be #RRGGBB."); }
  if (!Number.isInteger(alpha) || alpha < 0 || alpha > 255) { throw new Error("Axis font alpha must be an integer between 0 and 255."); }
  return alpha === 255 ? rgb : `${rgb}${alpha.toString(16).padStart(2, "0")}`;
}
