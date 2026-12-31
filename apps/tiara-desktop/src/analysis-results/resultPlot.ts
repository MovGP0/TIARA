import type { AnalysisPlot, AnalysisRun, DiagramView } from "../analysis";
import type { CurveStyle } from "./presentation";
import { curveStyle } from "./presentation";
import { defaultAxes, digitalDomain, forward, inverse, roundLimits, validPoint } from "./axes";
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
    const visible = new Set([...state.visible, ...selected]);
    let groups = state.groups;
    if (this._source && this._source.id === next.id && this._source.sampleRevision !== next.sampleRevision)
    {
      const additions = next.table.columns.slice(previousCount + 1).map((_, i) => previousCount + i);
      for (const curve of additions) { visible.add(curve); }
      if (groups?.length)
      {
        groups = groups.length === 1 ? [[...groups[0], ...additions]] : [...groups, ...additions.map(curve => [curve])];
      }
      this._source = next;
    }
    this.update(index, { ...state, visible, groups });
  }
  getComparisons = () => this._comparisons;
  compare(index: number, row: number, plot: AnalysisPlot, run: AnalysisRun,
    additions: { points: AnalysisPlot["curves"][number]["points"]; style: CurveStyle }[])
  {
    const previous = this._comparisons[index];
    const current = previous?.state ?? this._states[index] ?? initialPlot(plot, run.curveWidth);
    const curves = [...(previous?.curves ?? [])];
    const visible = new Set(current.visible);
    const selected = new Set<number>();
    const styles = { ...current.styles };
    const groups = (current.groups ?? run.curveGroups)?.map(group => [...group]);
    for (const { points, style } of additions)
    {
      const at = plot.curves.length + selected.size;
      curves.push({ name: style.title, points });
      styles[at] = style;
      visible.add(at); selected.add(at);
      if (groups?.length) { (groups[row] ?? groups[0]).push(at); }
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
      const groups = diagramRows(plot, run, layout, state.originalRows);
      if (JSON.stringify(previous ?? []) === JSON.stringify(groups)) { return; }
      // Row numbers can change. Keep an edited axis pair only with the same traces.
      const oldRows = new Map(previous?.map((ids, row) => [ids.join(","), state.rows?.[row]]));
      const savedViews = { ...state.savedViews };
      for (const [key, view] of oldRows)
      {
        if (view) { savedViews[key] = view; }
      }
      const rows: NonNullable<PlotState["rows"]> = {};
      const destinations = new Map<number, number>();
      groups.forEach((ids, row) =>
      {
        const view = oldRows.get(ids.join(",")) ?? savedViews[ids.join(",")];
        if (view) { rows[row] = view; }
        for (const id of ids) { destinations.set(id, row); }
      });
      if (text[index])
      {
        text[index] = text[index].map(item =>
        {
          if (run.archive && !item.curvePosition) { return item; }
          const anchor = item.anchor ?? previous?.[item.row ?? 0]?.[0] ?? 0;
          return { ...item, anchor, row: destinations.get(anchor) ?? 0 };
        });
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

function diagramRows(plot: AnalysisPlot, run: AnalysisRun, layout: CurveLayout, originalRows?: number[][]): number[][]
{
  // FUN_01A78FF0 / FUN_01AE6350 collect the page back onto shared axes.
  if (layout === "collect") { return []; }
  // FUN_01A78E30 and FUN_01A78F10 send modes 0 and 1 to FUN_01AE6250.
  // A result without provider identities gets one row per curve in both modes.
  const outputs = run.outputGroups ?? run.curveGroups ?? originalRows;
  if (!outputs) { return plot.curves.map((_, index) => [index]); }
  return layout === "outputs" ? outputs : outputs.flatMap(group => group.map(index => [index]));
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
  const point = run.domain === "point" || (!run.domain && run.table.rows.length === 1);
  return [{ title: run.title, transientTime: run.domain === "time" && /^time$/i.test(run.table.columns[0]), xLabel: point ? "Point result" : run.table.columns[0], yLabel: "Value", logarithmic: false,
    curves: run.table.columns.slice(point ? 0 : 1).map((name, offset) => ({ name,
      points: run.table.rows.map((row) => {
        const value = row[offset + (point ? 0 : 1)];
        return typeof value === "number" ? [point ? 0 : row[0], value] : null;
      }) })) }];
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

// Project only the plotted series. Tables, TDR providers and copied data keep
// the measured coordinates, including coincident transitions and gaps.
export function shiftedPlot(plot: AnalysisPlot, state?: PlotState): AnalysisPlot
{
  if (!state || (!state.shiftLimits && !plot.curves.some((_, index) => state.styles[index]?.shift))) { return plot; }
  return { ...plot, shiftLimits: state.shiftLimits, curves: plot.curves.map((curve, index) =>
  {
    const shift = state.styles[index]?.shift;
    if (!shift) { return curve; }
    const translate = (points: typeof curve.points) => points.map((point): [number, number] | null =>
      point && Number.isFinite(point[0] + shift) ? [point[0] + shift, point[1]] : null);
    return { ...curve, points: translate(curve.points), amplitudePoints: curve.amplitudePoints && translate(curve.amplitudePoints),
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
  const before = prior.shift ?? 0;
  const shift = before + (target[0] - start[0]);
  if (shift === before) { return null; }
  const axis = curveAxes(state, b.curve).x;
  let [low, high] = state.shiftLimits?.[b.curve] ?? [Infinity, -Infinity];
  for (const point of curve.points)
  {
    if (!point) { continue; }
    const x = point[0] + shift;
    if (!Number.isFinite(forward(x, axis)))
    { throw new Error("Cannot align this curve outside its X axis range."); }
    low = Math.min(low, point[0] + before, x);
    high = Math.max(high, point[0] + before, x);
  }
  if (!Number.isFinite(high - low)) { throw new Error("The shifted curve exceeds the supported range."); }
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

export function extent(plot: AnalysisPlot, visible: Set<number>, axes = defaultAxes(plot)): Range | null
{
  if (plot.digital) { return null; }
  let minX = Infinity; let maxX = -Infinity; let minY = Infinity; let maxY = -Infinity;
  for (const index of visible)
  {
    for (const limit of plot.shiftLimits?.[index] ?? [])
    {
      const x = forward(limit, axes.x);
      if (Number.isFinite(x)) { minX = Math.min(minX, x); maxX = Math.max(maxX, x); }
    }
    for (const point of axisPoints(plot.curves[index], axes.y.scale))
    {
      if (!validPoint(point, axes)) { continue; }
      const x = forward(point[0], axes.x); const y = forward(point[1], axes.y);
      // Preserve the original span and expand it to include displaced data.
      const shift = plot.curves[index].displayShift;
      const source = shift ? forward(point[0] - shift, axes.x) : x;
      if (Number.isFinite(source)) { minX = Math.min(minX, source); maxX = Math.max(maxX, source); }
      minX = Math.min(minX, x); maxX = Math.max(maxX, x); minY = Math.min(minY, y); maxY = Math.max(maxY, y);
    }
  }
  if (!Number.isFinite(maxX - minX) || !Number.isFinite(maxY - minY)) { return null; }
  if (plot.harmonicStems && axes.y.scale === "linear")
  {
    minY = Math.min(minY, 0);
    maxY = Math.max(maxY, 0);
  }
  if (minX === maxX) { const pad = axes.x.scale === "logarithmic" ? 0.5 : Math.max(Math.abs(minX) * 0.05, 0.5); minX -= pad; maxX += pad; }
  if (minY === maxY) { const pad = axes.y.scale === "logarithmic" ? 0.5 : Math.max(Math.abs(minY) * 0.05, 1e-9); minY -= pad; maxY += pad; }
  if (![minX, maxX, minY, maxY, maxX - minX, maxY - minY].every(Number.isFinite)) { return null; }
  if (plot.smith)
  {
    const radius = 1.12 * Math.max(1, Math.abs(minX), Math.abs(maxX), Math.abs(minY), Math.abs(maxY));
    const halfWidth = radius * 740 / 310;
    return [-halfWidth, halfWidth, -radius, radius];
  }
  return [minX, maxX, minY, maxY];
}

export function plotRange(plot: AnalysisPlot, state: PlotState): Range | null
{
  if (state.range) { return state.range; }
  const range = extent(plot, state.visible, state.axes);
  if (!range) { return null; }
  for (const key of ["x", "y"] as const)
  {
    const axis = state.axes[key]; const offset = key === "x" ? 0 : 2;
    if (axis.manualScale)
    {
      const expand = key === "x" && plot.curves.some((c, i) => c.displayShift && state.visible.has(i));
      const lower = forward(axis.lower, axis); const upper = forward(axis.upper, axis);
      range[offset] = expand ? Math.min(lower, range[offset]) : lower;
      range[offset + 1] = expand ? Math.max(upper, range[offset + 1]) : upper;
    }
    else if (state.adjust[key === "x" ? 0 : 1])
    {
      [range[offset], range[offset + 1]] = roundLimits(range[offset], range[offset + 1], axis);
    }
  }
  return range;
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
  for (const curve of plot.curves)
  {
    for (const point of axisPoints(curve, state.axes.y.scale))
    {
      if (!validPoint(point, state.axes)) { continue; }
      const x = (forward(point[0], state.axes.x) - range[0]) / (range[1] - range[0]) * 880;
      const y = (forward(point[1], state.axes.y) - range[2]) / (range[3] - range[2]) * 400;
      if (!Number.isFinite(x) || !Number.isFinite(y)) { throw new Error("The axis range exceeds supported plot coordinates. Use wider limits."); }
    }
  }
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

/** FUN_01cd3740 expands by a quarter of the displayed span on each side.
 * Logarithmic limits are already in decades. Round only axes that changed. */
export function zoomOut(range: Range, data: Range, state: Pick<PlotState, "axes" | "adjust">): Range
{
  const result: Range = [...range];
  for (const [offset, key, adjust] of [[0, "x", state.adjust[0]], [2, "y", state.adjust[1]]] as const)
  {
    const low = range[offset], high = range[offset + 1];
    const min = data[offset], max = data[offset + 1];
    if (low <= min && high >= max) { continue; }
    const step = (high - low) / 4;
    let lower = Math.max(min, low - step), upper = Math.min(max, high + step);
    // A manual window can be entirely outside the samples. In that case
    // restore the visible data instead of installing an inverted transform.
    if (lower >= upper) { lower = min; upper = max; }
    if (adjust) { [lower, upper] = roundLimits(lower, upper, state.axes[key]); }
    result[offset] = lower;
    result[offset + 1] = upper;
  }
  return result.every((value, i) => value === range[i]) ? range : result;
}

export function scrollX(range: Range, data: Range, direction: number): Range
{
  const width = range[1] - range[0];
  if (width >= data[1] - data[0]) { return range; }
  const low = Math.max(data[0], Math.min(data[1] - width, range[0] + direction * width / 10));
  return [low, low + width, range[2], range[3]];
}

export function navigate(plot: AnalysisPlot, visible: Set<number>, cursor: Cursor | null, key: string, axes = defaultAxes(plot)): Cursor | null
{
  if (!cursor) { return null; }
  const step = ["ArrowLeft", "ArrowUp"].includes(key) ? -1 : 1;
  if (["ArrowLeft", "ArrowRight"].includes(key))
  {
    const points = plot.curves[cursor.curve].points;
    for (let sample = cursor.sample + step; sample >= 0 && sample < points.length; sample += step)
    {
      if (validPoint(points[sample], axes)) { return { ...cursor, sample }; }
    }
  }
  else
  {
    for (let curve = cursor.curve + step; curve >= 0 && curve < plot.curves.length; curve += step)
    {
      if (!visible.has(curve)) { continue; }
      const points = plot.curves[curve].points;
      if (validPoint(points[cursor.sample], axes)) { return { curve, sample: cursor.sample }; }
      const sample = points.findIndex((point) => validPoint(point, axes)); if (sample >= 0) { return { curve, sample }; }
    }
  }
  return cursor;
}
