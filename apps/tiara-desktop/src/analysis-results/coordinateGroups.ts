import type { AnalysisPlot } from "../analysis";
import type { PlotBinding } from "./plotBindings";
import { assertPlotCoordinates, extent, plotRange, zoomOut } from "./resultPlot";
import type { PlotState, Range } from "./resultPlot";

// The archive owns a coordinate system per diagram. Keep the original plot
// indexes for all edits, because a single diagram may bind several axis pairs.
export function coordinateGroups(plots: readonly AnalysisPlot[])
{
  const groups: number[][] = [];
  const byId = new Map<number, number[]>();
  plots.forEach((plot, index) =>
  {
    const id = plot.nativeGroup;
    if (id === undefined || plot.digital || plot.savedRows?.length)
    {
      groups.push([index]);
      return;
    }
    const group = byId.get(id);
    if (group) { group.push(index); }
    else { const first = [index]; groups.push(first); byId.set(id, first); }
  });
  return groups;
}

const dimensions = [["xAxis", "x", 0], ["yAxis", "y", 2]] as const;

function sharedLimits(bindings: PlotBinding[], ranges: (Range | null)[])
{
  const limits = new Map<number, [number, number]>();
  bindings.forEach(({ plot }, index) =>
  {
    const range = ranges[index];
    if (!range) { return; }
    for (const [field, , i] of dimensions)
    {
      const id = plot[field];
      if (id === undefined) { continue; }
      const previous = limits.get(id);
      const low = range[i], high = range[i + 1];
      limits.set(id, previous ? [Math.min(previous[0], low), Math.max(previous[1], high)] : [low, high]);
    }
  });
  return (plot: AnalysisPlot, source: Range) =>
  {
    const range: Range = [...source];
    for (const [field, , i] of dimensions)
    {
      const id = plot[field];
      const bounds = id === undefined ? undefined : limits.get(id);
      if (bounds) { [range[i], range[i + 1]] = bounds; }
    }
    return range;
  };
}

/** A shared automatic axis spans all its visible series. Manual/zoom bounds
 * remain authoritative. Never write these derived extents into the session. */
export function sharedRanges(bindings: PlotBinding[]): PlotBinding[]
{
  if (bindings.length < 2) { return bindings; }
  const ranges = bindings.map(({ plot, state }) => plotRange(plot, state));
  const combine = sharedLimits(bindings, ranges);
  return bindings.map((binding, index) =>
  {
    const { state, plot } = binding;
    const source = ranges[index] ?? plotRange(plot, { ...state, visible: new Set(plot.curves.keys()) });
    return source ? { ...binding, state: { ...state, range: combine(plot, source) } } : binding;
  });
}

/** FUN_01ce1ae0 visits each axis. A shared axis uses all its visible samples,
 * while independent axes can reach their limits at different times. */
export function zoomOutBindings(display: PlotBinding[])
{
  const data = display.map(({ plot, state }) => extent(plot, state.visible, state.axes));
  const combine = sharedLimits(display, data);
  return display.flatMap(({ plot, state, index }, i) =>
  {
    if (!state.range) { return []; }
    const range = zoomOut(state.range, combine(plot, data[i] ?? state.range), state);
    if (range === state.range) { return []; }
    const next = { ...state, range };
    assertPlotCoordinates(plot, next);
    return [{ index, next }];
  });
}

/** Transfer the zoom rectangle in screen fractions, so different units and
 * log scales keep their positions relative to one another. */
export function linkedViews(bindings: PlotBinding[], active: number, view: Pick<PlotState, "axes" | "range">)
{
  const before = bindings.find(b => b.index === active)!;
  const display = sharedRanges(bindings);
  const old = display.find(b => b.index === active)!.state.range;
  return bindings.map(({ plot, state, index }, at) =>
  {
    const next = { ...state, axes: { ...state.axes }, range: null as Range | null };
    if (index === active) { Object.assign(next, view); }
    else
    {
      const original = display[at].state.range;
      if (view.range && old && original) { next.range = [...original]; }
      for (const [field, key, i] of dimensions)
      {
        const shared = plot[field] !== undefined && plot[field] === before.plot[field];
        if (shared) { next.axes[key] = view.axes[key]; }
        if (!view.range || !old || !original || !next.range) { continue; }
        for (const bound of [i, i + 1])
        {
          const fraction = (view.range[bound] - old[i]) / (old[i + 1] - old[i]);
          next.range[bound] = shared ? view.range[bound] : original[i] + fraction * (original[i + 1] - original[i]);
          if (!Number.isFinite(next.range[bound])) { throw new Error("The shared zoom exceeds the diagram range."); }
        }
      }
    }
    assertPlotCoordinates(plot, next);
    return { index, next };
  });
}
