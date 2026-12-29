import type { AnalysisPlot } from "../analysis";

type Point = [number, number];

/** Match complex coordinates, including dimensionless gain and AC current. */
export function nyquistUnit(plot?: AnalysisPlot)
{
  if (!plot || !/^Nyquist\b/i.test(plot.title)) { return undefined; }
  const unit = /^Real( \[[^\]]+\])?$/.exec(plot.xLabel)?.[1] ?? "";
  return plot.xLabel === "Real" + unit && plot.yLabel === "Imaginary" + unit ? unit : undefined;
}

function datum(label: string, value: number)
{
  return <><dt>{label}</dt>{Number.isFinite(value)
    ? <dd title={String(value)}>{value.toPrecision(10)}</dd>
    : <dd title="Undefined">—</dd>}</>;
}

export function ComplexValues({ point: [real, imaginary], unit, polar }:
  { point: Point; unit: string; polar: boolean })
{
  if (!polar) { return <>{datum("Real" + unit, real)}{datum("Imaginary" + unit, imaginary)}</>; }
  const magnitude = Math.hypot(real, imaginary);
  const phase = magnitude && Number.isFinite(magnitude) ? Math.atan2(imaginary, real) * 180 / Math.PI : NaN;
  return <>{datum("Magnitude" + unit, magnitude)}{datum("Phase [°]", phase)}</>;
}

export function NyquistReadout({ a, b, unit, polar, change }:
  { a?: Point | null; b?: Point | null; unit: string; polar: boolean; change: (value: boolean) => void })
{
  return <div className="result-readout">
    <label>Cursor format <select value={polar ? "polar" : "rectangular"}
      onChange={event => change(event.currentTarget.value === "polar")}>
      <option value="rectangular">Re/Im</option>
      <option value="polar">Mag/Ph (°)</option>
    </select></label>
    {a && b && <section aria-label="Cursor differences">
      <strong>A − B</strong>
      <dl><ComplexValues point={[a[0] - b[0], a[1] - b[1]]} unit={unit} polar={polar} /></dl>
    </section>}
  </div>;
}
