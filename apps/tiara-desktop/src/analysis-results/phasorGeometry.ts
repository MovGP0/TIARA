import {
  phasor_arc, phasor_difference, phasor_direction, phasor_label_style, phasor_labels,
  phasor_snap, phasor_style, phasor_sum, phasor_translate,
} from "../wasm.ts";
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
const point = ([x, y]: Float64Array): VectorPoint => [x, y];
export const add = (a: VectorPoint, b: VectorPoint) => point(phasor_sum(...a, ...b));
export const subtract = (a: VectorPoint, b: VectorPoint) => point(phasor_difference(...a, ...b));

export function moveDrawing(drawing: PhasorDrawing, delta: VectorPoint): PhasorDrawing
{
  return { ...drawing, ...JSON.parse(phasor_translate(JSON.stringify(drawing), ...delta)) };
}

export function vectorStyle(vector: PhasorVector, lineWidth: number): VectorStyle
{
  return JSON.parse(phasor_style(vector.name, vector.unit, lineWidth));
}

export function labelStyle(value?: number): VectorLabelStyle
{
  return phasor_label_style(value) as VectorLabelStyle;
}

export function vectorLabels(
  presentation: PhasorPresentation,
  vectors: readonly PhasorVector[],
  indices: readonly number[],
  format: VectorLabelStyle,
): PhasorPresentation
{
  const { labels, styles } = presentation;
  return { ...presentation, labels: JSON.parse(phasor_labels(JSON.stringify({ labels, styles, vectors, indices, format }))) };
}

export function vectorDirection(vector: PhasorVector, normalization: number): VectorPoint
{
  return point(phasor_direction(vector.real, vector.imaginary, normalization));
}

export function snapVector(offset: VectorPoint, direction: VectorPoint, targets: readonly VectorPoint[], distance: number): VectorPoint
{
  return point(phasor_snap(JSON.stringify([offset, direction, targets]), distance));
}

export function angleArc(
  a: readonly [VectorPoint, VectorPoint],
  b: readonly [VectorPoint, VectorPoint],
  pixelsPerUnit: number,
  arc: Pick<VectorArc, "radius" | "sweep">,
): { path: string; degrees: number; label: VectorPoint } | null
{
  return JSON.parse(phasor_arc(JSON.stringify([a, b]), pixelsPerUnit, JSON.stringify(arc)));
}
