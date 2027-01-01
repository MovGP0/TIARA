import { clipboard_plots, clipboard_values, comparison_curves, phasor_values, result_cell_label } from "../wasm.ts";
import type { AnalysisPlot, AnalysisRun } from "../analysis";
import type { ClipboardPlot } from "./clipboardArtwork";
import { amplitudeTitle, curveAxes } from "./amplitude";
import { digitalBus } from "./digitalBus";
import { initialPlot, type PlotState, type ResultSession } from "./resultPlot";
import { curveStyle, type CurveStyle } from "./presentation";

const helpers = { amplitudeTitle, curveAxes, digitalBus, initialPlot, curveStyle };
export interface ComparisonCurve {
  points: AnalysisPlot["curves"][number]["points"];
  style: CurveStyle;
}

export function selectionPlots(run: AnalysisRun, plots: AnalysisPlot[], states: Record<number, PlotState>,
  session: ResultSession, active: number, all: boolean): ClipboardPlot[] {
  return clipboard_plots({ run, plots, states, session, active, all }, helpers);
}
export function editableCurves(entries: ClipboardPlot[]): ComparisonCurve[] {
  return comparison_curves(entries, helpers);
}
export { result_cell_label as label };

export function selectionText(name: string, entries: ClipboardPlot[]): string {
  return clipboard_values(name, entries, helpers);
}

export function phasorValues(run: AnalysisRun, session: ResultSession): string {
  return phasor_values(run, session);
}
