import type { AnalysisPlot } from "../analysis";
import { Rsx } from "../instruments/Rsx";
import { amplitudeCaption } from "./amplitude";
import { digitalBus } from "./digitalBus";
import type { PlotState } from "./resultPlot";

export function ArchiveTable({ plot, state }: { plot: AnalysisPlot; state?: PlotState })
{
  const traces = plot.digital?.map((lane, index) => {
    const display = digitalBus(lane, state, index);
    const values = new Set(lane.events.map(event => event.value));
    return {
      kind: "digital", name: lane.name, events: lane.events, columns: display.columns,
      values: Object.fromEntries([...values].map(raw => [raw, display.cells(raw)])),
      caption: amplitudeCaption(plot, state, index),
    };
  }) ?? plot.curves.map((curve, index) => ({
    kind: "analog", name: curve.name, points: curve.points, original: curve.amplitudePoints,
    caption: amplitudeCaption(plot, state, index),
  }));
  return <Rsx view="ArchiveTable" snapshot={{ traces, horizontal: plot.xLabel }} />;
}
