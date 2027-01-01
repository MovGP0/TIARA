import type { AnalysisRun, AnalysisPlot } from "../analysis";
import { result_export_text } from "../wasm.ts";
import { digitalBus } from "./digitalBus";
import type { PlotState, ResultSession } from "./resultPlot";
import { amplitudeCaption, amplitudeTitle, curveAxes } from "./amplitude";

type ExportText = { target: "curve" | "diagram"; text: string };
const decimal = new Intl.NumberFormat().formatToParts(0.5).find(part => part.type === "decimal")?.value ?? ".";

export function resultText(run: AnalysisRun, session: ResultSession, plot: AnalysisPlot | undefined,
  state: PlotState | null, table: boolean, tableIndex: number): ExportText {
  return result_export_text({ run, session, plot, state, table, tableIndex, decimal },
    { digitalBus, amplitudeCaption, amplitudeTitle, curveAxes });
}
