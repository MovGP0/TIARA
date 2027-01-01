import { Rsx } from "../instruments/Rsx";
import type { AnalysisPlot } from "../analysis";

type Point = [number, number];

/** Match complex coordinates, including dimensionless gain and AC current. */
export function nyquistUnit(plot?: AnalysisPlot)
{
  if (!plot || !/^Nyquist\b/i.test(plot.title)) { return undefined; }
  const unit = /^Real( \[[^\]]+\])?$/.exec(plot.xLabel)?.[1] ?? "";
  return plot.xLabel === "Real" + unit && plot.yLabel === "Imaginary" + unit ? unit : undefined;
}

export function ComplexValues({ point, unit, polar }:
  { point: Point; unit: string; polar: boolean })
{
  return <Rsx view="ComplexValues" snapshot={{ point, unit, polar }} />;
}

export function NyquistReadout({ a, b, unit, polar, change }:
  { a?: Point | null; b?: Point | null; unit: string; polar: boolean; change: (value: boolean) => void })
{
  type ReadoutCommand = { type: "format"; polar: boolean };
  return <Rsx view="NyquistReadout" snapshot={{ a, b, unit, polar }}
    send={(command: ReadoutCommand) => change(command.polar)} />;
}
