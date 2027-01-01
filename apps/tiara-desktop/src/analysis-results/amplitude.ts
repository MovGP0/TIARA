import {
  result_amplitude_caption, result_amplitude_plot, result_amplitude_title, result_axis_points,
  result_can_change_amplitude, result_curve_axes,
} from "../wasm.ts";
import type { AnalysisPlot } from "../analysis";
import type { AxisPair, AxisPresentation } from "./axes";
import type { PlotState } from "./resultPlot";

type Scale = AxisPresentation["scale"];
type Curve = AnalysisPlot["curves"][number];

export const axisPoints: (curve: Curve, scale: Scale) => Curve["points"] = result_axis_points;
export const curveAxes: (state: PlotState, index: number) => AxisPair = result_curve_axes;
export const amplitudePlot: (plot: AnalysisPlot, state?: PlotState) => AnalysisPlot = result_amplitude_plot;
export const amplitudeCaption: (plot: AnalysisPlot, state: PlotState | undefined, index: number) => string = result_amplitude_caption;
export const amplitudeTitle: (title: string, scale: Scale) => string = result_amplitude_title;
export const canChangeAmplitude: (plots: AnalysisPlot[], index: number, row?: number[]) => boolean = result_can_change_amplitude;
