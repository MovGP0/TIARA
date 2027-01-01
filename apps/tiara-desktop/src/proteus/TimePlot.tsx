import { Rsx } from "../instruments/Rsx";
import { left, usePlotSize } from "./AnalysisPlot";

type Row = [number, number, number];

export function TimePlot({ rows, unit }: { rows: Row[]; unit: string })
{
  const { panel, width, size } = usePlotSize();
  return <div className="proteus-ac-results" ref={panel}>
    <Rsx view="ProteusTimePlot" snapshot={{ rows, unit, left, width, size }} />
  </div>;
}
