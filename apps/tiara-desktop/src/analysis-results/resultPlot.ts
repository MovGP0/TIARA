import {
  result_alignment, result_append, result_arrange, result_bounds, result_navigate,
  result_scroll, result_shift, result_table_plot, result_validate, result_zoom_out,
} from "../wasm.ts";
import type { AnalysisPlot, AnalysisRun, DiagramView } from "../analysis";
import type { CurveStyle } from "./presentation";
import { curveStyle } from "./presentation";
import { defaultAxes, digitalDomain, inverse } from "./axes";
import { axisPoints, curveAxes } from "./amplitude";
import type { AxisKey, AxisPair, AxisPresentation } from "./axes";
import { independentSamples, reconcileLiveStates, reconcileLiveText } from "./livePresentation";
import { archiveDrawing } from "./curveDrawing";
import type { LocalDrawing, DrawingDraft } from "./curveDrawing";
import { initialPhasor } from "./phasorGeometry";
import type { PhasorPresentation } from "./phasorGeometry";
import type { ArchiveLabel, ResultTextAnnotation, ResultTextContent, ResultTextPoint } from "./resultText";

export type Range = [number, number, number, number];
export interface Cursor { curve: number; sample: number }
export type ResultTool = "select" | "pointer" | "zoom" | "a" | "b";
export type CurveLayout = "curves" | "outputs" | "collect";
export interface PlotState extends DiagramView
{
  visible: Set<number>; selected: Set<number>; range: Range | null;
  a: Cursor | null; b: Cursor | null;
  nyquistPolar?: boolean;
  smithPolar?: boolean;
  allCursorCurves?: boolean;
  shiftLimits?: Record<number, [number, number]>;
  // Logic waveforms hold their last value between transitions. A time can
  // therefore be meaningful even when no sample exists at that instant.
  digitalCursors?: { active: "a" | "b"; a?: number; b?: number };
  drawings?: LocalDrawing[];
  birthWidth: number; styles: Record<number, CurveStyle>;
  axes: AxisPair;
  laneAxes?: Record<number, AxisPresentation>;
  /** An explicit page layout overrides automatic separation, even when collected. */
  groups?: number[][];
  originalRows?: number[][];
  rows?: Record<number, Pick<PlotState, "axes" | "range">>;
  savedViews?: Record<string, Pick<PlotState, "axes" | "range">>;
}

interface ArchiveAxes
{
  x: AxisPresentation; y: AxisPresentation;
  unzoomedX: [number, number]; unzoomedY: [number, number];
}
export interface ArchiveLayout
{
  plot: number;
  rows: (ArchiveAxes & { indexes: number[] })[];
}
export interface ComputedArchivePlot extends ArchiveAxes
{
  drawings?: DrawingDraft[];
  view: DiagramView;
  text?: ArchiveLabel[];
  rows?: (ArchiveAxes & { indexes: number[] })[];
  curves: (CurveStyle & { visible: boolean })[];
}

function archiveAxes(plot: AnalysisPlot, source: PlotState, indexes?: number[]): ArchiveAxes
{
  // A hidden row still needs meaningful limits when it is shown after reopening.
  const state = source.visible.size ? source : { ...source, visible: new Set(indexes ?? plot.curves.keys()) };
  const unzoomed = { ...state, range: null };
  const x = stagedAxis(plot, unzoomed, "x");
  const y = stagedAxis(plot, unzoomed, "y");
  return {
    x: stagedAxis(plot, state, "x"),
    y: stagedAxis(plot, state, "y"),
    unzoomedX: [x.lower, x.upper],
    unzoomedY: [y.lower, y.upper],
  };
}

export function archivePlot(plot: AnalysisPlot, state: PlotState, automatic?: number[][]): ComputedArchivePlot
{
  const groups = state.groups ?? automatic;
  return {
    ...archiveAxes(plot, state),
    drawings: state.drawings?.map(archiveDrawing),
    view: { showAxes: state.showAxes, showGrid: state.showGrid, adjust: state.adjust },
    rows: groups && groups.length > 1 ? groups.map((indexes, row) => ({
      indexes, ...archiveAxes(plot, curveRow(state, indexes, row), indexes),
    })) : undefined,
    curves: plot.curves.map((curve, index) => ({
      ...(state.styles[index] ?? curveStyle(curve.name, state.birthWidth, curve.pen)),
      visible: state.visible.has(index),
    })),
  };
}
interface Comparison
{
  curves: AnalysisPlot["curves"];
  state: PlotState;
}

export class ResultSession
{
  private _source: AnalysisRun | null;
  private _comparisons: Partial<Record<number, Comparison>> = {};
  private _states: Record<number, PlotState> = {};
  private _presentation: Record<number, PlotState> = {};
  private _listeners = new Set<() => void>();
  private _phasor = initialPhasor;
  private _text: Partial<Record<number, readonly ResultTextAnnotation[]>> = {};
  private _nextText = 1;
  constructor(source: AnalysisRun | null = null)
  {
    this._source = source;
    source?.archive?.plots.forEach((plot, index) =>
    {
      if (!plot.savedText?.length) { return; }
      this._text[index] = plot.savedText;
      for (const item of plot.savedText)
      {
        this._nextText = Math.max(this._nextText, item.id + 1);
      }
    });
  }
  reconcileRun(next: AnalysisRun)
  {
    const previous = this._source;
    this._source = next;
    if (previous?.sampleRevision !== next.sampleRevision && Object.keys(this._comparisons).length)
    {
      this._comparisons = {};
      for (const listener of this._listeners) { listener(); }
    }
    if (previous && previous !== next && !next.archive)
    {
      this.reconcile(previous, next);
    }
  }
  getSnapshot = () => this._states;
  // The native Post-processor has verified that only new columns were
  // appended. Existing samples, cursor positions and row anchors stay valid.
  acceptCurves(next: AnalysisRun, index: number, state: PlotState, selected: number[], previousCount: number)
  {
    const appended = this._source && this._source.id === next.id && this._source.sampleRevision !== next.sampleRevision;
    const { visible, groups } = appendTraces(state.visible, state.groups, previousCount,
      appended ? next.table.columns.length - 1 : previousCount, selected);
    if (appended) { this._source = next; }
    this.update(index, { ...state, visible, groups });
  }
  getComparisons = () => this._comparisons;
  compare(index: number, row: number, plot: AnalysisPlot, run: AnalysisRun,
    additions: { points: AnalysisPlot["curves"][number]["points"]; style: CurveStyle }[])
  {
    const previous = this._comparisons[index];
    const current = previous?.state ?? this._states[index] ?? initialPlot(plot, run.curveWidth);
    const curves = [...(previous?.curves ?? [])];
    const { visible, groups } = appendTraces(current.visible, current.groups ?? run.curveGroups,
      plot.curves.length, plot.curves.length + additions.length, [], row);
    const selected = new Set<number>();
    const styles = { ...current.styles };
    for (const { points, style } of additions)
    {
      const at = plot.curves.length + selected.size;
      curves.push({ name: style.title, points });
      styles[at] = style;
      selected.add(at);
    }
    const state = { ...current, visible, selected, groups, styles };
    this._comparisons = { ...this._comparisons, [index]: { curves, state } };
    for (const listener of this._listeners) { listener(); }
  }
  removeComparison(index: number)
  {
    const next = { ...this._comparisons };
    delete next[index];
    this._comparisons = next;
    for (const listener of this._listeners) { listener(); }
  }
  prepareArrangement(run: AnalysisRun, plots: AnalysisPlot[], layout: CurveLayout)
  {
    const layouts: ArchiveLayout[] = [];
    const states = { ...this._states };
    const text = { ...this._text };
    plots.forEach((plot, index) =>
    {
      if (plot.digital || plot.curves.length < 2) { return; }
      const state = states[index] ?? initialPlot(plot, run.curveWidth);
      const previous = state.groups ?? run.curveGroups;
      const response = result_arrange(JSON.stringify({
        count: plot.curves.length, layout, previous, archive: !!run.archive,
        outputs: run.outputGroups ?? run.curveGroups ?? state.originalRows,
        annotations: text[index]?.map(({ anchor, row, curvePosition }) => ({ anchor, row, curvePosition })),
      }));
      if (!response) { return; }
      const { groups, oldKeys, keys, annotations }: ArrangementResponse = JSON.parse(response);
      const savedViews = { ...state.savedViews };
      oldKeys.forEach((key, row) => {
        const view = state.rows?.[row];
        if (view) { savedViews[key] = view; }
      });
      const rows: NonNullable<PlotState["rows"]> = {};
      keys.forEach((key, row) => {
        if (savedViews[key]) { rows[row] = savedViews[key]; }
      });
      if (text[index]) {
        text[index] = text[index].map((item, i) => annotations[i] ? { ...item, ...annotations[i] } : item);
      }
      const next = { ...state, groups, rows, savedViews };
      states[index] = next;
      if (run.archive)
      {
        const bindings = groups.length ? groups : [plot.curves.map((_, i) => i)];
        layouts.push({ plot: index, rows: bindings.map((indexes, i) => ({
          indexes, ...archiveAxes(plot, curveRow(next, indexes, i), indexes),
        })) });
      }
    });
    return { layouts, apply: () =>
    {
      this._states = states;
      this._presentation = states;
      this._text = text;
      for (const listener of this._listeners) { listener(); }
    } };
  }
  getPhasor = () => this._phasor;
  getText = () => this._text;
  addText(index: number, draft: ResultTextContent, position: ResultTextPoint, row = 0, id = this._nextText++, anchor?: number,
    target?: { sample: number; pointTo: ResultTextPoint })
  {
    this.setText(index, [...(this._text[index] ?? []), { ...draft, id, position, row, anchor, ...target, curvePosition: anchor !== undefined }]);
  }
  changeText(index: number, id: number, update: Partial<Omit<ResultTextAnnotation, "id">>)
  {
    if (this._text[index]?.some((item) => item.id === id))
    {
      this.setText(index, this._text[index].map((item) => item.id === id ? { ...item, ...update } : item));
    }
  }
  removeText(index: number, id: number)
  {
    if (this._text[index]) { this.setText(index, this._text[index].filter((item) => item.id !== id)); }
  }
  private setText(index: number, items: readonly ResultTextAnnotation[])
  {
    this._text = { ...this._text, [index]: items };
    for (const listener of this._listeners) { listener(); }
  }
  updatePhasor(presentation: PhasorPresentation)
  {
    this._phasor = presentation;
    for (const listener of this._listeners) { listener(); }
  }
  getPresentationSnapshot = () => this._presentation;
  reconcile(previous: AnalysisRun, next: AnalysisRun)
  {
    const before = resultPlots(previous); const after = resultPlots(next);
    const samples = independentSamples(previous, next);
    const states = reconcileLiveStates(before, after, this._states, samples);
    const refresh = previous.sampleRevision !== next.sampleRevision && Object.keys(this._text).length > 0;
    if (refresh)
    {
      this._text = reconcileLiveText(before, after, this._text, states, samples, next.curveGroups);
    }
    if (!refresh && states === this._states)
    {
      return;
    }
    this._states = states;
    this._presentation = states;
    for (const listener of this._listeners)
    {
      listener();
    }
  }
  subscribe = (listener: () => void) =>
  {
    this._listeners.add(listener);
    return () => { this._listeners.delete(listener); };
  };
  update(index: number, state: PlotState)
  {
    const comparison = this._comparisons[index];
    if (comparison)
    {
      this._comparisons = { ...this._comparisons, [index]: { ...comparison, state } };
      for (const listener of this._listeners) { listener(); }
      return;
    }
    const previous = this._states[index];
    this._states = { ...this._states, [index]: state };
    if (!previous || previous.drawings !== state.drawings || previous.styles !== state.styles || previous.visible !== state.visible || previous.range !== state.range || previous.birthWidth !== state.birthWidth || previous.axes !== state.axes || previous.rows !== state.rows || previous.laneAxes !== state.laneAxes || previous.showAxes !== state.showAxes || previous.showGrid !== state.showGrid || previous.adjust !== state.adjust)
    {
      this._presentation = { ...this._presentation, [index]: state };
    }
    for (const listener of this._listeners) { listener(); }
  }
  setPageView(plots: AnalysisPlot[], width: number, view: DiagramView)
  {
    const states = { ...this._states };
    const comparisons = { ...this._comparisons };
    plots.forEach((plot, index) =>
    {
      states[index] = { ...(states[index] ?? initialPlot(plot, width)), ...view };
      const comparison = comparisons[index];
      if (comparison) { comparisons[index] = { ...comparison, state: { ...comparison.state, ...view } }; }
    });
    this._states = states;
    this._presentation = { ...states };
    this._comparisons = comparisons;
    for (const listener of this._listeners) { listener(); }
  }
  setVisible(index: number, initial: PlotState, curve: number, shown: boolean)
  {
    const state = this._comparisons[index]?.state ?? this._states[index] ?? initial;
    const visible = new Set(state.visible); if (shown) { visible.add(curve); } else { visible.delete(curve); }
    this.update(index, { ...state, visible, a: state.a?.curve === curve && !shown ? null : state.a, b: state.b?.curve === curve && !shown ? null : state.b });
  }
}

interface ArrangementResponse {
  groups: number[][];
  oldKeys: string[];
  keys: string[];
  annotations: ({ anchor: number; row: number } | null)[];
}

function appendTraces(visible: Set<number>, groups: number[][] | undefined, first: number,
  end: number, selected: number[], row?: number)
{
  const result: { visible: number[]; groups?: number[][] } = JSON.parse(result_append(JSON.stringify({
    visible: [...visible], groups, first, end, selected, row,
  })));
  return { visible: new Set(result.visible), groups: result.groups };
}

export function resultPlots(run: AnalysisRun): AnalysisPlot[]
{
  if (run.domain === "smith") { return (run.plots ?? []).map(plot => ({ ...plot, smith: true })); }
  if (run.phasorDiagram) { return []; }
  if (run.archive) { return run.archive.plots; }
  if (run.fourierSeries && run.plots)
  {
    const { xLabel } = run.fourierSeries;
    return run.plots.map((plot) => ({ ...plot, xLabel, harmonicStems: true }));
  }
  if (run.noiseAnalysis?.diagram === "signalToNoise" && run.plots && run.table.rows.length > 1)
  {
    // The first sample has zero integration bandwidth. Keep that frequency
    // in the axis range even when the entire S/N curve consists of gaps.
    const rows = run.table.rows;
    return run.plots.map(plot => ({ ...plot, xRange: [rows[0][0], rows[rows.length - 1][0]] }));
  }
  if (run.plots) { return run.plots; }
  return [JSON.parse(result_table_plot(JSON.stringify({ title: run.title, domain: run.domain, ...run.table })))];
}

/** Restrict drawing and hit testing to one row without renumbering curves. */
export function curveRow(state: PlotState, indexes: number[], row: number): PlotState
{
  const visible = new Set(indexes.filter(index => state.visible.has(index)));
  return { ...state, ...state.rows?.[row], visible,
    a: state.a && visible.has(state.a.curve) ? state.a : null,
    b: state.b && visible.has(state.b.curve) ? state.b : null };
}

export function initialPlot(plot: AnalysisPlot, width = 0): PlotState
{
  const traces = plot.digital ?? plot.curves;
  const styles: Record<number, CurveStyle> = {};
  traces.forEach((trace, index) =>
  {
    const bus = plot.digital?.[index]?.bus;
    const markers = plot.curves[index]?.markers;
    if (trace.pen || markers || bus)
    {
      styles[index] = { ...curveStyle(trace.name, width, trace.pen), ...(bus && { bus }), ...(markers && { markers }) };
    }
  });
  const axes = defaultAxes(plot);
  const saved = plot.savedRows;
  if (saved) { axes.x.manualScale = false; axes.y.manualScale = false; }
  const visible = new Set(traces.map((_, index) => index));
  for (const index of plot.savedHidden ?? []) { visible.delete(index); }
  return { visible, selected: new Set(), range: null, a: null, b: null, birthWidth: width, styles, axes, showAxes: true, showGrid: true, adjust: [false, false], ...plot.savedView,
    groups: saved?.map(row => row.indexes),
    originalRows: saved?.map(row => row.indexes),
    rows: saved && Object.fromEntries(saved.map((row, i) => [i, { axes: defaultAxes(row), range: null }])),
  };
}

type Points = AnalysisPlot["curves"][number]["points"];
// Result samples are immutable. Reuse packed coordinates for redraws, plot
// range queries and cursor steps without turning gaps into numeric zero.
const packed = new WeakMap<Points, Float64Array>();
function coordinates(points: Points): Float64Array {
  const prior = packed.get(points);
  if (prior) { return prior; }
  const pairs = new Float64Array(points.length * 2);
  points.forEach((point, index) => {
    pairs[index * 2] = point?.[0] ?? NaN;
    pairs[index * 2 + 1] = point?.[1] ?? NaN;
  });
  packed.set(points, pairs);
  return pairs;
}

function translate(points: Points, shift: number): Points {
  const pairs = coordinates(points).slice();
  result_shift(pairs, shift);
  const next = points.map((_, i): [number, number] | null =>
    Number.isNaN(pairs[i * 2]) ? null : [pairs[i * 2], pairs[i * 2 + 1]]);
  packed.set(next, pairs);
  return next;
}

// Project only the plotted series. Tables, TDR providers and copied data keep
// the measured coordinates, including coincident transitions and gaps.
export function shiftedPlot(plot: AnalysisPlot, state?: PlotState): AnalysisPlot
{
  if (!state || (!state.shiftLimits && !plot.curves.some((_, index) => state.styles[index]?.shift))) { return plot; }
  return { ...plot, shiftLimits: state.shiftLimits, curves: plot.curves.map((curve, index) =>
  {
    const shift = state.styles[index]?.shift;
    if (!shift) { return curve; }
    return { ...curve, points: translate(curve.points, shift), amplitudePoints: curve.amplitudePoints && translate(curve.amplitudePoints, shift),
      displayShift: shift };
  }) };
}

/** Shift B's whole trace using the displayed coordinates at the instant of the click.
 * Both cursors keep their sample indices, even when they share the same trace. */
export function alignCursor(source: AnalysisPlot, displayed: AnalysisPlot, state: PlotState)
{
  const { a, b } = state;
  if (!a || !b || !state.visible.has(a.curve) || !state.visible.has(b.curve)) { return null; }
  const target = displayed.curves[a.curve]?.points[a.sample];
  const start = displayed.curves[b.curve]?.points[b.sample];
  const curve = source.curves[b.curve];
  if (!target || !start || !curve || curve.shiftEnabled === false || curve.amplitudePoints) { return null; }
  const prior = state.styles[b.curve] ?? curveStyle(curve.name, state.birthWidth, curve.pen);
  const result = result_alignment(coordinates(curve.points), prior.shift ?? 0, target[0], start[0],
    curveAxes(state, b.curve).x.scale === "logarithmic", new Float64Array(state.shiftLimits?.[b.curve] ?? []));
  if (!result.length) { return null; }
  const [shift, low, high] = result;
  const next: PlotState = {
    ...state, styles: { ...state.styles, [b.curve]: { ...prior, shift } },
    shiftLimits: { ...state.shiftLimits, [b.curve]: [low, high] },
  };
  const projected = shiftedPlot(source, next);
  if (!extent(projected, state.visible, curveAxes(state, b.curve)))
  { throw new Error("The shifted curve exceeds the supported range."); }
  assertPlotCoordinates(projected, next);
  return next;
}

function bounds(plot: AnalysisPlot, visible: Set<number>, axes: AxisPair, adjust?: DiagramView["adjust"]): Range | null {
  if (plot.digital) { return null; }
  const traces: Float64Array[] = [];
  const shifts = new Float64Array(visible.size * 3);
  for (const index of visible) {
    const curve = plot.curves[index];
    const limits = plot.shiftLimits?.[index];
    shifts.set([curve.displayShift ?? 0, limits?.[0] ?? NaN, limits?.[1] ?? NaN], traces.length * 3);
    traces.push(coordinates(axisPoints(curve, axes.y.scale)));
  }
  const values = result_bounds(JSON.stringify({ axes, adjust, harmonicStems: plot.harmonicStems, smith: plot.smith }),
    traces, shifts, new Float64Array([axes.x.lower, axes.x.upper, axes.y.lower, axes.y.upper]));
  return values.length ? Array.from(values) as Range : null;
}

export function extent(plot: AnalysisPlot, visible: Set<number>, axes = defaultAxes(plot)): Range | null {
  return bounds(plot, visible, axes);
}

export function plotRange(plot: AnalysisPlot, state: PlotState): Range | null {
  return state.range ?? bounds(plot, state.visible, state.axes, state.adjust);
}

export function stagedAxis(plot: AnalysisPlot, state: PlotState, key: AxisKey): AxisPresentation
{
  const axis = state.axes[key];
  if (axis.manualScale && !state.range) { return { ...axis }; }
  if (plot.digital && key === "x")
  {
    const [lower, upper] = digitalDomain(plot, axis, state.adjust[0]);
    return { ...axis, lower, upper };
  }
  const range = plotRange(plot, state); const offset = key === "x" ? 0 : 2;
  return { ...axis, lower: range ? inverse(range[offset], axis) : axis.lower, upper: range ? inverse(range[offset + 1], axis) : axis.upper };
}
export function assertPlotCoordinates(plot: AnalysisPlot, state: PlotState)
{
  const range = plotRange(plot, state);
  if (!range) { return; }
  result_validate(JSON.stringify(state.axes),
    plot.curves.map(curve => coordinates(axisPoints(curve, state.axes.y.scale))), new Float64Array(range));
}

export function resetRanges(state: PlotState): PlotState
{
  return { ...state, range: null, axes: { x: { ...state.axes.x, manualScale: false }, y: { ...state.axes.y, manualScale: false } } };
}
export function resetAxis(plot: AnalysisPlot, state: PlotState, key: AxisKey): PlotState
{
  const next = { ...state, axes: { ...state.axes, [key]: { ...state.axes[key], manualScale: false } } };
  if (next.range)
  {
    const automatic = plotRange(plot, { ...next, range: null }); const offset = key === "x" ? 0 : 2;
    if (automatic) { next.range = [...next.range]; next.range[offset] = automatic[offset]; next.range[offset + 1] = automatic[offset + 1]; }
  }
  return next;
}

export function zoomOut(range: Range, data: Range, state: Pick<PlotState, "axes" | "adjust">): Range {
  const values = result_zoom_out(JSON.stringify({ axes: state.axes, adjust: state.adjust }),
    new Float64Array(range), new Float64Array(data));
  return values.length ? Array.from(values) as Range : range;
}

export function scrollX(range: Range, data: Range, direction: number): Range {
  const values = result_scroll(new Float64Array(range), new Float64Array(data), direction);
  return values.length ? Array.from(values) as Range : range;
}

export function navigate(plot: AnalysisPlot, visible: Set<number>, cursor: Cursor | null, key: string, axes = defaultAxes(plot)): Cursor | null {
  if (!cursor) { return null; }
  const result = result_navigate(JSON.stringify({ ...cursor, key, axes }),
    plot.curves.map((curve, i) => i === cursor.curve || visible.has(i) ? coordinates(curve.points) : null));
  return result.length ? { curve: result[0], sample: result[1] } : cursor;
}
