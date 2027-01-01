import {
  result_coordinate_groups, result_linked_views, result_shared_ranges, result_zoom_bindings,
} from "../wasm.ts";
import type { AnalysisPlot } from "../analysis";
import type { PlotBinding } from "./plotBindings";
import { assertPlotCoordinates, extent, plotRange, zoomOut, type PlotState } from "./resultPlot";

type ViewChange = { index: number; next: PlotState };

export function coordinateGroups(plots: readonly AnalysisPlot[]): number[][] {
  return result_coordinate_groups(plots as AnalysisPlot[]);
}

// Keep the shared trace cache and its sample arrays in the owning result session.
export function sharedRanges(bindings: PlotBinding[]): PlotBinding[] {
  return result_shared_ranges(bindings, plotRange);
}

export function zoomOutBindings(display: PlotBinding[]): ViewChange[] {
  return result_zoom_bindings(display, extent, zoomOut, assertPlotCoordinates);
}

export function linkedViews(bindings: PlotBinding[], active: number, view: Pick<PlotState, "axes" | "range">): ViewChange[] {
  return result_linked_views(bindings, active, view, plotRange, assertPlotCoordinates);
}
