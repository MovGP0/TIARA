import type { PhasorVector } from "../analysis";
import type { PlotPen } from "./presentation";

export type VectorPoint = readonly [number, number];
export type PhasorHead = "voltage" | "current" | "impedance" | "power" | "none";
export type VectorLabelStyle = 1 | 2 | 3;
export interface VectorArc
{
  target: number | null;
  sweep: "smaller" | "bigger";
  radius: number;
}
export interface VectorStyle extends PlotPen
{
  name: string;
  head: PhasorHead;
  arc: VectorArc;
}
export type PhasorDrawing =
  | { kind: "line"; pen: PlotPen; points: readonly VectorPoint[] }
  | { kind: "circle"; pen: PlotPen; first: VectorPoint; second: VectorPoint };

export interface PhasorPresentation
{
  offsets: Readonly<Record<number, VectorPoint>>;
  styles: Readonly<Record<number, VectorStyle>>;
  labels: Readonly<Partial<Record<number, string>>>;
  drawings: Readonly<Partial<Record<number, PhasorDrawing>>>;
  showAxes: boolean;
}

export const origin: VectorPoint = [0, 0];
export const initialPhasor: PhasorPresentation = { offsets: {}, styles: {}, labels: {}, drawings: {}, showAxes: true };
export const add = ([x, y]: VectorPoint, [a, b]: VectorPoint): VectorPoint => [x + a, y + b];
export const subtract = ([x, y]: VectorPoint, [a, b]: VectorPoint): VectorPoint => [x - a, y - b];

export function moveDrawing(drawing: PhasorDrawing, delta: VectorPoint): PhasorDrawing
{
  return drawing.kind === "line"
    ? { ...drawing, points: drawing.points.map((point) => add(point, delta)) }
    : { ...drawing, first: add(drawing.first, delta), second: add(drawing.second, delta) };
}

const heads: Readonly<Partial<Record<string, PhasorHead>>> = { V: "voltage", A: "current", "Ω": "impedance", VA: "power" };
const headUnits: Readonly<Record<PhasorHead, string>> = { voltage: "V", current: "A", impedance: "Ω", power: "W", none: "" };

export function vectorStyle(vector: PhasorVector, lineWidth: number): VectorStyle
{
  return { name: vector.name, head: heads[vector.unit] ?? "voltage", color: null, lineStyle: "solid", lineWidth,
    arc: { target: null, sweep: "smaller", radius: 30 } };
}

export function labelStyle(value?: number): VectorLabelStyle
{
  return value === 2 || value === 3 ? value : 1;
}

const prefixes: Readonly<Partial<Record<number, string>>> = {
  [-30]: "q", [-27]: "r", [-24]: "y", [-21]: "z", [-18]: "a", [-15]: "f", [-12]: "p", [-9]: "n", [-6]: "µ", [-3]: "m",
  0: "", 3: "k", 6: "M", 9: "G", 12: "T", 15: "P", 18: "E", 21: "Z", 24: "Y", 27: "R", 30: "Q",
};
const labelNumber = new Intl.NumberFormat(undefined, { maximumSignificantDigits: 6, useGrouping: false });

function engineering(value: number, unit: string)
{
  const exponent = value === 0 ? 0 : 3 * Math.floor(Math.log10(Math.abs(value)) / 3);
  const prefix = prefixes[exponent];
  if (prefix === undefined) { return `${value.toExponential(5)}${unit}`; }
  return `${labelNumber.format(value / (10 ** exponent))}${prefix}${unit}`;
}

export function vectorLabels(
  presentation: PhasorPresentation,
  vectors: readonly PhasorVector[],
  indices: readonly number[],
  format: VectorLabelStyle,
): PhasorPresentation
{
  const labels = { ...presentation.labels };
  for (const index of indices)
  {
    if (labels[index] !== undefined) { continue; }
    const vector = vectors[index];
    const style = presentation.styles[index];
    const name = style?.name ?? vector.name;
    const unit = style ? headUnits[style.head] : headUnits[heads[vector.unit] ?? "none"];
    if (format === 2)
    {
      const sign = vector.imaginary < 0 ? "−" : "+";
      labels[index] = `${name} = (${engineering(vector.real, "")} ${sign} j·${engineering(Math.abs(vector.imaginary), "")})${unit}`;
    }
    else
    {
      const angle = format === 3 ? ` ∠ ${vector.phase === null ? "—" : `${labelNumber.format(vector.phase)}°`}` : "";
      labels[index] = `${name} = ${engineering(vector.amplitude, unit)}${angle}`;
    }
  }
  return { ...presentation, labels };
}

export function vectorDirection(vector: PhasorVector, normalization: number): VectorPoint
{
  return [vector.real / normalization, vector.imaginary / normalization];
}

export function snapVector(
  offset: VectorPoint,
  direction: VectorPoint,
  targets: readonly VectorPoint[],
  distance: number,
): VectorPoint
{
  let nearest = offset;
  for (const target of targets)
  {
    for (const start of [target, subtract(target, direction)])
    {
      const [x, y] = subtract(start, offset);
      const gap = Math.hypot(x, y);
      if (gap < distance) { nearest = start; distance = gap; }
    }
  }
  return nearest;
}

export function angleArc(
  [start, end]: readonly [VectorPoint, VectorPoint],
  [otherStart, otherEnd]: readonly [VectorPoint, VectorPoint],
  pixelsPerUnit: number,
  { radius, sweep }: Pick<VectorArc, "radius" | "sweep">,
)
{
  const candidates = [
    [start, end, otherStart, otherEnd], [end, start, otherStart, otherEnd],
    [end, start, otherEnd, otherStart], [start, end, otherEnd, otherStart],
  ];
  // The reference draws an arc only where the two vectors meet in screen space.
  const pair = candidates.find(([a, , b]) => subtract(a, b).every((gap) => Math.abs(gap * pixelsPerUnit) < 4));
  if (!pair) { return null; }
  const [center, tip, otherCenter, otherTip] = pair;
  const [dx, dy] = subtract(tip, center);
  const [ex, ey] = subtract(otherTip, otherCenter);
  if ((dx === 0 && dy === 0) || (ex === 0 && ey === 0)) { return null; }
  const first = Math.atan2(dy, dx);
  const turn = Math.atan2(ey, ex) - first;
  const shortest = Math.atan2(Math.sin(turn), Math.cos(turn));
  const angle = sweep === "bigger" ? shortest + (shortest > 0 ? -2 : 2) * Math.PI : shortest;
  const r = radius / pixelsPerUnit;
  const point = (radians: number, distance: number) => add(center, [Math.cos(radians) * distance, Math.sin(radians) * distance]);
  // Splitting the path also represents the full circle for a 360° sweep.
  const middle = point(first + angle / 2, r);
  const tipLabel = point(first + angle / 2, r + 12 / pixelsPerUnit);
  const flag = angle > 0 ? 1 : 0;
  const path = `M${point(first, r)} A${r},${r} 0 0 ${flag} ${middle} A${r},${r} 0 0 ${flag} ${point(first + angle, r)}`;
  return { path, degrees: Math.abs(angle) * 180 / Math.PI, label: tipLabel };
}
