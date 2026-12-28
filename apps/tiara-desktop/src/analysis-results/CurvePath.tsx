import type { AxisPair } from "./axes";
import { validPoint } from "./axes";
import { CurveMarkers } from "./CurveMarkers";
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
export function CurvePath({ points, axes, style, x, y, box, selected, activate, compact }: Props)
{
  if (style.lineStyle === "clear" && !style.markers?.marker) { return null; }
  const lines = segments(points.map(point => validPoint(point, axes) ? point : null))
    .map(line => line.map(([px, py]): Point => [x(px), y(py)]));
  const width = style.lineWidth || 1 / window.devicePixelRatio;
  return <>
    {style.lineStyle !== "clear" && lines.map((line, part) =>
    {
      if (line.length === 1) { return <circle key={part} cx={line[0][0]} cy={line[0][1]} r={compact ? 2 : selected ? 5 : 3} fill="currentColor" />; }
      const path = line.join(" ");
      const stroke = <polyline key={part} className="curve-line" style={{ strokeWidth: width }} strokeDasharray={dashes[style.lineStyle]}
        vectorEffect={style.lineWidth === 0 ? "non-scaling-stroke" : undefined} points={path} />;
      return compact ? stroke : <g key={part}>
        {selected && <polyline className="result-selection" style={{ strokeWidth: width + 2 }} points={path} />}
        {activate && <path className="curve-drawing-interactions" d={`M${path}`} fill="none" stroke="transparent" strokeWidth={Math.max(8, width)} />}
        {stroke}
      </g>;
    })}
    {style.markers?.marker ? <CurveMarkers segments={lines} style={style} box={box} /> : null}
  </>;
}
