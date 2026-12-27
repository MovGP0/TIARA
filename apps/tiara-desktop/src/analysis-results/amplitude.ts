import type { AnalysisPlot } from "../analysis";
import type { AxisPresentation } from "./axes";
import type { PlotState } from "./resultPlot";

type Scale = AxisPresentation["scale"];
type Curve = AnalysisPlot["curves"][number];
const decibels = new WeakMap<Curve["points"], Curve["points"]>();

/** One immutable projection per raw series. Keep the sample indexes, including
 * gaps, so a cursor always refers to the same measurement after a scale edit. */
export function axisPoints(curve: Curve, scale: Scale)
{
  const raw = curve.amplitudePoints;
  if (!raw) { return curve.points; }
  if (scale !== "decibels") { return raw; }
  let points = decibels.get(raw);
  if (!points)
  {
    points = raw.map(p => p && p[1] > 0 ? [p[0], 20 * Math.log10(p[1])] : null);
    decibels.set(raw, points);
  }
  return points;
}

export function curveAxes(state: PlotState, index: number)
{
  const row = state.groups?.findIndex(ids => ids.includes(index));
  return row == null || row < 0 ? state.axes : state.rows?.[row]?.axes ?? state.axes;
}

export function amplitudePlot(plot: AnalysisPlot, state?: PlotState): AnalysisPlot
{
  if (!plot.curves.some(c => c.amplitudePoints)) { return plot; }
  // Reuse the native projection when the archive already stores this view.
  plot.curves.forEach((curve, index) =>
  {
    if (!curve.amplitudePoints || decibels.has(curve.amplitudePoints)) { return; }
    const saved = plot.savedRows?.find(row => row.indexes.includes(index)) ?? plot;
    if (saved.decibelsY) { decibels.set(curve.amplitudePoints, curve.points); }
  });
  if (!state) { return plot; }
  const scales = new Map<number, Scale>();
  state.groups?.forEach((group, row) => {
    const axis = state.rows?.[row]?.axes.y;
    if (axis) { for (const index of group) { scales.set(index, axis.scale); } }
  });
  return { ...plot, curves: plot.curves.map((curve, index) => {
    if (!curve.amplitudePoints) { return curve; }
    return { ...curve, points: axisPoints(curve, scales.get(index) ?? state.axes.y.scale) };
  }) };
}

export function amplitudeCaption(plot: AnalysisPlot, state: PlotState | undefined, index: number)
{
  if (!plot.curves[index]?.amplitudePoints) { return plot.yLabel; }
  if (state) { return curveAxes(state, index).y.title; }
  return plot.savedRows?.find(row => row.indexes.includes(index))?.yLabel ?? plot.yLabel;
}

export function canChangeAmplitude(plots: AnalysisPlot[], index: number, row?: number[])
{
  const plot = plots[index];
  if (plot.digital || !plot.curves.length) { return false; }
  const eligible = (c: Curve) => c?.amplitudePoints && c.amplitudePoints.length === c.points.length;
  if (row) { return !!row.length && row.every(i => eligible(plot.curves[i])); }
  if (!plot.curves.every(eligible)) { return false; }
  // An archive may share this axis across diagrams, including hidden traces.
  const id = plot.yAxis;
  return id === undefined || plots.every(p => p.xAxis !== id && !p.digital?.some(lane => lane.yAxis === id)
    && (p.yAxis !== id || (!p.digital && p.curves.every(eligible))));
}

export function amplitudeTitle(title: string, scale: Scale)
{
  const suffix = /(?:\s*\[\s*dB\s*\]|\s*\(\s*dB\s*\)|(?:^|\s+)dB)\s*$/i;
  if (scale !== "decibels") { return title.replace(suffix, "") || "Amplitude"; }
  return suffix.test(title) ? title : (title.trimEnd() || "Amplitude") + " [dB]";
}
