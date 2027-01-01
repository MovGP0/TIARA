import { Rsx } from "../instruments/Rsx";
import { usePlotSize } from "./AnalysisPlot";
import { useState } from "react";

export function SweepPlot({ rows, current }: { rows: [number, number, number][]; current: boolean })
{
  const { panel, width, size } = usePlotSize();
  const [pointer, setPointer] = useState<{ x: number; sequence: number }>();
  return <div className="proteus-ac-results" ref={panel} onPointerDown={event =>
  {
    const svg = (event.target as Element).closest("svg");
    const transform = svg?.getScreenCTM();
    if (!transform) { return; }
    const { x } = new DOMPoint(event.clientX, event.clientY).matrixTransform(transform.inverse());
    setPointer(previous => ({ x, sequence: (previous?.sequence ?? 0) + 1 }));
  }}>
    <Rsx view="ProteusSweepPlot" snapshot={{ rows, current, width, size, pointer }} />
  </div>;
}
