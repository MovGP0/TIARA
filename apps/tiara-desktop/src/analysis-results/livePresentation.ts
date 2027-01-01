import type { AnalysisPlot, AnalysisRun } from "../analysis";
import type { ResultTextAnnotation, ResultTextPoint } from "./resultText";
import type { Cursor, PlotState } from "./resultPlot";
import { liveFrequencySamples, liveStates, liveText } from "../wasm.ts";

type SampleKeys = { previous: number[] | null; next: number[] | null };
type States = Record<number, PlotState>;
type TextPages = Partial<Record<number, readonly ResultTextAnnotation[]>>;

export function independentSamples(previous: AnalysisRun, next: AnalysisRun): SampleKeys | undefined
{
  const keys = (run: AnalysisRun) => liveFrequencySamples(run.domain ?? "", run.table?.columns[0] ?? "",
    () => run.table.rows.map(row => row[0]));
  const before = keys(previous), after = keys(next);
  return before === undefined && after === undefined ? undefined : { previous: before ?? null, next: after ?? null };
}

// Send only metadata. Rust requests coordinates for linked traces on demand,
// keeping the original JS numbers and point identities across the boundary.
function liveQuery(previous: AnalysisPlot[], next: AnalysisPlot[], states: States, samples?: SampleKeys,
  pages?: TextPages, groups?: number[][]): [string, Function]
{
  const plots = (items: AnalysisPlot[]) => items.map(({ title, xLabel, yLabel, logarithmic, curves }) =>
    ({ title, xLabel, yLabel, logarithmic, curves: curves.map(c => c.name) }));
  const read = (after: boolean, plot: number, curve: number) => {
    const { points } = (after ? next : previous)[plot].curves[curve];
    return [points, samples ? (after ? samples.next : samples.previous) : points.map(point => point?.[0])];
  };
  return [JSON.stringify({
    previous: plots(previous), next: plots(next), frequency: !!samples, pages, groups,
    states: Object.fromEntries(Object.entries(states).map(([id, state]) => [id, {
      axes: state.axes, groups: state.groups, a: state.a, b: state.b,
      selected: [...state.selected], visible: [...state.visible], drawings: state.drawings,
    }])),
  }), read];
}

type DrawingPatch = { anchor: number } | { points: ResultTextPoint[] } | { first: ResultTextPoint; second: ResultTextPoint };
interface StateResponse {
  from: number; to: number; a?: Cursor | null; b?: Cursor | null;
  layout: null | {
    selected: number[]; visible: number[]; styles: [number, number][]; drawings: (DrawingPatch | null)[];
  };
}

export function reconcileLiveStates(previous: AnalysisPlot[], next: AnalysisPlot[], states: States, samples?: SampleKeys): States
{
  const count = Object.keys(states).length;
  if (!count) { return states; }
  const changes: StateResponse[] = JSON.parse(liveStates(...liveQuery(previous, next, states, samples)));
  const result: States = {};
  for (const { from, to, layout, ...cursors } of changes)
  {
    const state = states[from];
    if (!layout)
    {
      result[to] = Object.keys(cursors).length ? { ...state, ...cursors } : state;
      continue;
    }
    result[to] = {
      ...state, ...cursors, groups: undefined, rows: undefined, shiftLimits: undefined,
      selected: new Set(layout.selected), visible: new Set(layout.visible),
      styles: Object.fromEntries(layout.styles.filter(([i]) => state.styles[i]).map(([i, j]) => [j, state.styles[i]])),
      drawings: state.drawings?.map((drawing, i) => {
        const patch = layout.drawings[i];
        return patch ? { ...drawing, anchor: undefined, ...patch } : drawing;
      }),
    };
  }
  return count === changes.length && changes.every(({ to }) => states[to] === result[to]) ? states : result;
}

type LabelPatch = { type: "detached"; row: number; position: ResultTextPoint; curvePosition: false; needsAnchor: true }
  | { type: "attached"; anchor: number; row: number; sample: number | null };
type TextResponse = { from: number; to: number; labels: (LabelPatch | null)[] };

export function reconcileLiveText(previous: AnalysisPlot[], next: AnalysisPlot[], pages: TextPages,
  states: States, samples?: SampleKeys, groups?: number[][]): TextPages
{
  if (!next.length) { return pages; }
  const changes: TextResponse[] = JSON.parse(liveText(...liveQuery(previous, next, states, samples, pages, groups)));
  const result: TextPages = {};
  for (const { from, to, labels } of changes)
  {
    const updated = labels.map((patch, i): ResultTextAnnotation => {
      const label = pages[from]![i];
      if (!patch) { return label; }
      if (patch.type === "detached")
      {
        const { type, ...placement } = patch;
        return { ...label, ...placement, anchor: undefined, pointTo: undefined, sample: undefined };
      }
      const { anchor, row, sample } = patch;
      if (label.sample === undefined) { return { ...label, anchor, row }; }
      return { ...label, anchor, row, sample: sample ?? undefined,
        pointTo: sample === null ? undefined : next[to].curves[anchor].points[sample] ?? undefined };
    });
    result[to] = [...(result[to] ?? []), ...updated];
  }
  return result;
}
