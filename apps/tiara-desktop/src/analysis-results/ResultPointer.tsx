import { useState } from "react";
import type { PointerEvent } from "react";
import type { AnalysisPlot } from "../analysis";
import { validPoint } from "./axes";
import type { PlotState } from "./resultPlot";
import type { PointerBinding, ResultTextAnnotation, ResultTextPoint } from "./resultText";

type Pixel = [number, number];
interface Props
{
  plot: AnalysisPlot;
  state: PlotState;
  label: ResultTextAnnotation;
  x: (sample: number) => number;
  y: (sample: number) => number;
  baseline?: number;
  dataAt: (x: number, y: number) => ResultTextPoint;
  attach: (binding: PointerBinding) => void;
}

// Measure distance in rendered space. In particular a straight segment on
// logarithmic axes need not be straight in the underlying sample coordinates.
function hit(props: Props, [px, py]: Pixel, tolerance: number)
{
  const { plot, state, baseline, x, y, dataAt } = props;
  let best: { anchor: number; pointTo: ResultTextPoint; sample?: number } | undefined;
  let distance = tolerance * tolerance;
  if (px < 78 || px > 818 || py < 30 || py > 340) { return undefined; }
  for (const anchor of state.visible)
  {
    if (state.styles[anchor]?.lineStyle === "clear") { continue; }
    const points = plot.curves[anchor].points;
    let last: Pixel | undefined;
    for (let i = 0; i < points.length; i++)
    {
      const point = points[i];
      if (!validPoint(point, state.axes)) { last = undefined; continue; }
      const bx = x(point[0]); const by = y(point[1]);
      const [ax, ay] = baseline !== undefined ? [bx, baseline] : last ?? [bx, by];
      last = [bx, by];
      const dx = bx - ax; const dy = by - ay;
      const length = dx * dx + dy * dy;
      const fraction = length ? Math.max(0, Math.min(1, ((px - ax) * dx + (py - ay) * dy) / length)) : 1;
      const tx = ax + fraction * dx; const ty = ay + fraction * dy;
      if (tx < 78 || tx > 818 || ty < 30 || ty > 340) { continue; }
      const delta = (px - tx) ** 2 + (py - ty) ** 2;
      if (!(delta < distance)) { continue; }
      const sample = Math.hypot(tx - bx, ty - by) < 1 ? i
        : baseline === undefined && Math.hypot(tx - ax, ty - ay) < 1 ? i - 1 : undefined;
      const pointTo = sample === undefined ? dataAt(tx, ty) : points[sample];
      if (!pointTo?.every(Number.isFinite)) { continue; }
      best = { anchor, pointTo, sample };
      distance = delta;
    }
  }
  return best;
}

export function ResultPointer(props: Props)
{
  const { label, x, y, dataAt, attach } = props;
  const [preview, setPreview] = useState<{ point: Pixel; valid: boolean }>();
  const px = label.curvePosition ? x(label.position[0]) : label.position[0] * 880;
  const py = label.curvePosition ? y(label.position[1]) : label.position[1] * 400;
  const position = label.curvePosition ? label.position : dataAt(px, py);
  if (![px, py, ...position].every(Number.isFinite)) { return null; }
  function track(event: PointerEvent<SVGRectElement>, commit: boolean)
  {
    event.stopPropagation();
    const transform = event.currentTarget.ownerSVGElement?.getScreenCTM();
    if (!transform || (commit && event.button !== 0)) { return; }
    const point = new DOMPoint(event.clientX, event.clientY).matrixTransform(transform.inverse());
    const target = hit(props, [point.x, point.y], 6 / Math.hypot(transform.a, transform.b));
    if (commit && target) { attach({ ...target, position, row: label.row ?? 0 }); return; }
    setPreview({ point: target ? [x(target.pointTo[0]), y(target.pointTo[1])] : [point.x, point.y], valid: !!target });
  }
  return <g data-result-text-preview>
    {preview && <line data-pointer-preview x1={px} y1={py} x2={preview.point[0]} y2={preview.point[1]}
      stroke="var(--accent-bright)" strokeDasharray={preview.valid ? undefined : "4 3"} />}
    <rect data-pointer-target width="880" height="400" fill="transparent" pointerEvents="all"
      style={{ cursor: preview?.valid ? "crosshair" : "default" }} onPointerMove={event => track(event, false)}
      onPointerDown={event => track(event, true)} onPointerLeave={() => setPreview(undefined)} />
  </g>;
}
