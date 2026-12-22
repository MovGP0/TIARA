import { validPoint } from "./axes";
import type { AxisPair, AxisPresentation } from "./axes";
import { dashes } from "./presentation";
import type { CurveStyle } from "./presentation";
import type { Range } from "./resultPlot";

export function stemBaseline(range: Range, axis: AxisPresentation, bottom: number, height: number)
{
  const [, , low, high] = range;
  // Clip the zero baseline to the view. A logarithmic axis starts at its lower bound.
  if (axis.scale === "logarithmic") { return bottom; }
  const zero = Math.max(low, Math.min(high, 0));
  return bottom - (zero - low) / (high - low) * height;
}

interface Props
{
  points: ([number, number] | null)[]; axes: AxisPair;
  x: (sample: number) => number; y: (sample: number) => number; baseline: number;
  style: CurveStyle; selected?: boolean;
}

export function HarmonicStems({ points, axes, x, y, baseline, style, selected }: Props)
{
  if (style.lineStyle === "clear") { return null; }
  const path = points.flatMap((point) =>
  {
    if (!validPoint(point, axes)) { return []; }
    const px = x(point[0]); const py = y(point[1]);
    return Number.isFinite(px) && Number.isFinite(py) ? [`M${px},${baseline}V${py}`] : [];
  }).join(" ");
  if (!path) { return null; }
  const width = style.lineWidth || 1 / window.devicePixelRatio;
  return <>
    {selected && <path className="result-selection" style={{ strokeWidth: width + 2 }} d={path} />}
    <path data-result-stems className="curve-line" style={{ strokeWidth: width }} strokeDasharray={dashes[style.lineStyle]}
      vectorEffect={style.lineWidth === 0 ? "non-scaling-stroke" : undefined} d={path} />
  </>;
}
