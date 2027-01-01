import { Rsx } from "../instruments/Rsx";
import type { AxisPair } from "./axes";
import { validPoint } from "./axes";
import { markerSnapshot } from "./CurveMarkers";
import type { CurveStyle } from "./presentation";
import { dashes } from "./presentation";

type Point = [number, number];

/** Bound drawing work while preserving extrema and every break between samples. */
export function segments(points: (Point | null)[]): Point[][]
{
  const indices = new Set<number>();
  const size = points.length > 2000 ? Math.ceil(points.length / 499) : 1;
  for (let start = 0; start < points.length; start += size)
  {
    const valid: number[] = [];
    for (let index = start; index < Math.min(start + size, points.length); index++) { if (points[index]) { valid.push(index); } }
    for (const axis of [0, 1])
    {
      let low = valid[0]; let high = valid[0];
      for (const index of valid)
      {
        if (points[index]![axis] < points[low]![axis]) { low = index; }
        if (points[index]![axis] > points[high]![axis]) { high = index; }
      }
      if (low !== undefined) { indices.add(low); indices.add(high); }
    }
  }
  const first = points.findIndex(Boolean); let last = points.length - 1;
  while (last >= 0 && !points[last]) { last--; }
  if (first >= 0) { indices.add(first); indices.add(last); }
  const result: Point[][] = [];
  let current: Point[] = []; let previous = -1;
  for (const index of [...indices].sort((left, right) => left - right))
  {
    let gap = false;
    for (let between = previous + 1; between < index; between++) { if (!points[between]) { gap = true; break; } }
    if (gap && current.length) { result.push(current); current = []; }
    current.push(points[index]!); previous = index;
  }
  if (current.length) { result.push(current); }
  return result;
}

interface Props
{
  points: (Point | null)[];
  axes: AxisPair;
  style: CurveStyle;
  x: (value: number) => number;
  y: (value: number) => number;
  box: [number, number, number, number];
  selected?: boolean;
  activate?: boolean;
  compact?: boolean;
}

// Project once. Markers must follow the actual displayed line, including
// the breaks at missing samples and the extrema retained by decimation.
export function curveSnapshot({ points, axes, style, x, y, box, selected, activate, compact }: Props)
{
  const lines = segments(points.map(point => validPoint(point, axes) ? point : null))
    .map(line => line.map(([px, py]): Point => [x(px), y(py)]));
  return {
    lines: style.lineStyle === "clear" ? [] : lines,
    width: style.lineWidth, ratio: window.devicePixelRatio, dash: dashes[style.lineStyle],
    markers: markerSnapshot({ segments: lines, style, box }), selected, activate, compact,
  };
}

export function CurvePath(props: Props)
{
  if (props.style.lineStyle === "clear" && !props.style.markers?.marker) { return null; }
  return <Rsx svg view="CurvePath" snapshot={curveSnapshot(props)} />;
}
