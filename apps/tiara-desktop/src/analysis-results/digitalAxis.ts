import type { DigitalLane } from "../analysis";
import type { AxisPresentation } from "./axes";
import { curveStyle } from "./presentation";
import type { PlotState } from "./resultPlot";

/** Source names are display fallbacks. Never write one back as an empty axis caption. */
export function digitalAxis(lane: DigitalLane, state?: PlotState): AxisPresentation | undefined
{
  if (lane.yAxis == null || !lane.yFormatting || lane.caption == null) { return undefined; }
  return state?.laneAxes?.[lane.yAxis] ?? {
    ...lane.yFormatting, title: lane.caption + (lane.unitSuffix ?? ""),
    lower: 0, upper: 1, scale: "linear", manualScale: true,
  };
}

export function withDigitalAxis(lanes: DigitalLane[], state: PlotState, id: number, axis: AxisPresentation): PlotState
{
  const styles = { ...state.styles };
  lanes.forEach((lane, index) =>
  {
    if (lane.yAxis !== id) { return; }
    const style = styles[index] ?? curveStyle(lane.name, state.birthWidth, lane.pen);
    styles[index] = { ...style, title: axis.title || lane.sourceName || lane.name };
  });
  return { ...state, styles, laneAxes: { ...state.laneAxes, [id]: axis } };
}
