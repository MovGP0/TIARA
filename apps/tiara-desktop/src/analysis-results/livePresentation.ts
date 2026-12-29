import type { AnalysisPlot, AnalysisRun } from "../analysis";
import type { ResultTextAnnotation } from "./resultText";
import type { Cursor, PlotState } from "./resultPlot";

interface SampleKeys
{
  previous: number[] | null;
  next: number[] | null;
}

function frequencySamples(run: AnalysisRun): number[] | null
{
  if (run.domain !== "frequency" || run.table.columns[0]?.toLowerCase() !== "frequency")
  {
    return null;
  }
  return run.table.rows.map((row) => row[0]);
}

export function independentSamples(previous: AnalysisRun, next: AnalysisRun): SampleKeys | undefined
{
  if (previous.domain !== "frequency" && next.domain !== "frequency")
  {
    return undefined;
  }
  return { previous: frequencySamples(previous), next: frequencySamples(next) };
}

function samePlot(first: AnalysisPlot, second: AnalysisPlot): boolean
{
  return first.title === second.title && first.xLabel === second.xLabel && first.yLabel === second.yLabel && first.logarithmic === second.logarithmic;
}

function valid(point: [number, number] | null | undefined, state: PlotState | undefined): point is [number, number]
{
  return !!point && point.every(Number.isFinite) && (state?.axes.x.scale !== "logarithmic" || point[0] > 0) && (state?.axes.y.scale !== "logarithmic" || point[1] > 0);
}

function cursor(previous: AnalysisPlot, next: AnalysisPlot, state: PlotState | undefined, value: Cursor | null, mapping: Map<number, number>, samples: SampleKeys | undefined): Cursor | null
{
  if (!value)
  {
    return null;
  }
  const index = mapping.get(value.curve);
  const point = previous.curves[value.curve]?.points[value.sample];
  if (index === undefined || !valid(point, state))
  {
    return null;
  }
  const oldCurve = previous.curves[value.curve];
  const nextCurve = next.curves[index];
  const before = samples ? samples.previous : oldCurve.points.map((sample) => sample?.[0] ?? NaN);
  const after = samples ? samples.next : nextCurve.points.map((sample) => sample?.[0] ?? NaN);
  if (!before || !after || before.length !== oldCurve.points.length || after.length !== nextCurve.points.length)
  {
    return null;
  }
  const key = before[value.sample];
  if (!Number.isFinite(key) || (samples && key <= 0) || before.filter((candidate) => candidate === key).length !== 1)
  {
    return null;
  }
  const candidates = after.map((candidate, at) => candidate === key ? at : -1).filter((at) => at >= 0);
  if (candidates.length !== 1 || !valid(nextCurve.points[candidates[0]], state))
  {
    return null;
  }
  return index === value.curve && candidates[0] === value.sample ? value : { curve: index, sample: candidates[0] };
}

function curveMapping(previous: AnalysisPlot, next: AnalysisPlot)
{
  const mapping = new Map<number, number>();
  previous.curves.forEach((curve, index) =>
  {
    const candidates = next.curves.map((candidate, at) => candidate.name === curve.name ? at : -1).filter((at) => at >= 0);
    if (candidates.length === 1 && previous.curves.filter((candidate) => candidate.name === curve.name).length === 1)
    {
      mapping.set(index, candidates[0]);
    }
  });
  return mapping;
}

function reconcilePlot(previous: AnalysisPlot, next: AnalysisPlot, state: PlotState, samples: SampleKeys | undefined): PlotState
{
  const mapping = curveMapping(previous, next);
  const a = cursor(previous, next, state, state.a, mapping, samples);
  const b = cursor(previous, next, state, state.b, mapping, samples);
  const unchanged = previous.curves.length === next.curves.length && mapping.size === previous.curves.length && [...mapping].every(([from, to]) => from === to);
  if (unchanged)
  {
    return a === state.a && b === state.b ? state : { ...state, a, b };
  }
  const inverse = new Map([...mapping].map(([from, to]) => [to, from]));
  return {
    ...state, a, b, groups: undefined, rows: undefined,
    shiftLimits: undefined,
    drawings: state.drawings?.map(drawing =>
    {
      if (drawing.anchor === undefined) { return drawing; }
      const anchor = mapping.get(drawing.anchor);
      if (anchor !== undefined) { return { ...drawing, anchor }; }
      // A disappearing trace must never transfer its drawing to a neighbour.
      // Keep the last screen geometry as a free drawing.
      const points = drawing.pixels.map(([x, y]) => [x / 880, y / 400] as const);
      return drawing.kind === "line" ? { ...drawing, anchor, points }
        : { ...drawing, anchor, first: points[0], second: points[1] };
    }),
    selected: new Set([...state.selected].flatMap((index) => mapping.has(index) ? [mapping.get(index)!] : [])),
    visible: new Set(next.curves.flatMap((_, index) => !inverse.has(index) || state.visible.has(inverse.get(index)!) ? [index] : [])),
    styles: Object.fromEntries([...mapping].filter(([from]) => state.styles[from]).map(([from, to]) => [to, state.styles[from]])),
  };
}

export function reconcileLiveStates(previous: AnalysisPlot[], next: AnalysisPlot[], states: Record<number, PlotState>, samples?: SampleKeys): Record<number, PlotState>
{
  const reconciled: Record<number, PlotState> = {};
  for (const [key, state] of Object.entries(states))
  {
    const old = previous[Number(key)];
    if (!old)
    {
      continue;
    }
    const candidates = next.map((plot, index) => samePlot(old, plot) ? index : -1).filter((index) => index >= 0);
    if (candidates.length === 1 && previous.filter((plot) => samePlot(old, plot)).length === 1)
    {
      reconciled[candidates[0]] = reconcilePlot(old, next[candidates[0]], state, samples);
    }
  }
  return Object.keys(reconciled).length === Object.keys(states).length && Object.entries(reconciled).every(([key, value]) => states[Number(key)] === value) ? states : reconciled;
}

type TextPages = Partial<Record<number, readonly ResultTextAnnotation[]>>;

// Follow a live sample by its independent coordinate, including frequency
// for Nyquist plots. Never substitute the next channel at a removed index.
export function reconcileLiveText(previous: AnalysisPlot[], next: AnalysisPlot[], pages: TextPages,
  states: Record<number, PlotState>, samples?: SampleKeys, groups?: number[][]): TextPages
{
  if (!next.length) { return pages; }
  const result: TextPages = {};
  for (const [key, labels] of Object.entries(pages))
  {
    if (!labels?.length) { continue; }
    const before = previous[Number(key)];
    const matches = before ? next.flatMap((plot, i) => samePlot(before, plot) ? [i] : []) : [];
    const unique = matches.length === 1 && previous.filter(plot => samePlot(before, plot)).length === 1;
    const index = unique ? matches[0] : next[Number(key)] ? Number(key) : 0;
    const after = next[index];
    const state = states[index];
    const mapping = unique ? curveMapping(before, after) : new Map<number, number>();
    const updated = labels.map((label): ResultTextAnnotation =>
    {
      if (!label.curvePosition || label.anchor === undefined) { return label; }
      const anchor = mapping.get(label.anchor);
      const row = (state?.groups ?? groups)?.findIndex(ids => anchor !== undefined && ids.includes(anchor)) ?? 0;
      if (anchor === undefined || row < 0)
      {
        // Keep a displaced note reachable for reattachment even if the
        // replacement plot uses a different domain or logarithmic axes.
        return { ...label, anchor: undefined, pointTo: undefined, sample: undefined, row: 0,
          position: [0.1, 0.1], curvePosition: false, needsAnchor: true };
      }
      if (label.sample === undefined) { return { ...label, anchor, row }; }
      const match = cursor(before, after, state, { curve: label.anchor, sample: label.sample }, mapping, samples);
      return { ...label, anchor, row, sample: match?.sample,
        pointTo: match ? after.curves[anchor].points[match.sample] ?? undefined : undefined };
    });
    result[index] = [...(result[index] ?? []), ...updated];
  }
  return result;
}
