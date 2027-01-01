import { Rsx } from "../instruments/Rsx";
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

export function stemSnapshot({ points, axes, x, y, baseline, style, selected }: Props)
{
  return {
    baseline, selected, width: style.lineWidth, ratio: window.devicePixelRatio, dash: dashes[style.lineStyle],
    points: style.lineStyle === "clear" ? [] : points.filter(point => validPoint(point, axes))
      .map(([px, py]) => [x(px), y(py)]).filter(([px, py]) => Number.isFinite(px) && Number.isFinite(py)),
  };
}

export function HarmonicStems(props: Props)
{
  if (props.style.lineStyle === "clear") { return null; }
  return <Rsx svg view="HarmonicStems" snapshot={stemSnapshot(props)} />;
}
