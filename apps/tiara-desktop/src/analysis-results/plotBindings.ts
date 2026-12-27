import type { AnalysisPlot } from "../analysis";
import { forward } from "./axes";
import { plotRange } from "./resultPlot";
import type { PlotState, Range } from "./resultPlot";
import type { ResultTextAnnotation } from "./resultText";

export interface PlotBinding
{
  index: number;
  plot: AnalysisPlot;
  state: PlotState;
  annotations?: readonly ResultTextAnnotation[];
}

/** Assign the same palette slot after activation or hiding individual traces. */
export function bindingColor(index: number, curve: number, overlays: readonly PlotBinding[] = [])
{
  return overlays.reduce((slot, peer) => peer.index < index ? slot + peer.plot.curves.length : slot, curve) % 8;
}

export interface ProjectedBinding extends PlotBinding
{
  range: Range;
  x: (sample: number) => number;
  y: (sample: number) => number;
}

/** All saved axis pairs share a rectangle, but each maps its own data units. */
export function projectBinding(binding: PlotBinding, grouped: boolean): ProjectedBinding | null
{
  const { plot, state } = binding;
  let range = plotRange(plot, state);
  if (!range && grouped)
  {
    // Hiding the active pair must leave the other pairs and their axes visible.
    const { x, y } = state.axes;
    if (x.manualScale && y.manualScale)
    {
      range = [forward(x.lower, x), forward(x.upper, x), forward(y.lower, y), forward(y.upper, y)];
    }
    else if (!state.visible.size)
    {
      range = plotRange(plot, { ...state, visible: new Set(plot.curves.keys()) });
    }
  }
  if (!range) { return null; }
  const [minX, maxX, minY, maxY] = range;
  return { ...binding, range,
    x: value => 78 + (forward(value, state.axes.x) - minX) / (maxX - minX) * 740,
    y: value => 340 - (forward(value, state.axes.y) - minY) / (maxY - minY) * 310,
  };
}
