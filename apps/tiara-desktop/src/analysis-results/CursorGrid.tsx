import { Rsx } from "../instruments/Rsx";
import type { AnalysisPlot } from "../analysis";
import type { PlotState } from "./resultPlot";
import { curveAxes } from "./amplitude";

type Point = [number, number];

export function CursorGrid({ plot, state, a, b, frequency }: {
  plot: AnalysisPlot; state: PlotState; a?: Point | null; b?: Point | null; frequency: boolean;
})
{
  return <Rsx view="CursorGrid" snapshot={{
    xLabel: plot.xLabel, a, b, frequency, first: state.a, second: state.b,
    curves: plot.curves.map((curve, i) => {
      const axes = curveAxes(state, i);
      return {
        title: state.styles[i]?.title ?? curve.name,
        samples: { points: curve.points, logX: axes.x.scale === "logarithmic", logY: axes.y.scale === "logarithmic" },
      };
    }),
  }} />;
}

export function FrequencySlope({ dx, dy }: { dx: number; dy: number })
{
  return <Rsx view="FrequencySlope" snapshot={{ dx, dy }} />;
}
