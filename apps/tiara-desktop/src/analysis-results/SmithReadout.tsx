import type { AnalysisRun } from "../analysis";
import type { Cursor } from "./resultPlot";

type Pair = [number, number];
const entries = ["S11", "S12", "S21", "S22"];

function matrixAt(run: AnalysisRun, position?: Cursor | null)
{
  const row = position && run.table.rows[position.sample];
  if (!row || row.length !== 9) { return undefined; }
  return entries.map((_, i): Pair | null =>
  {
    const re = row[1 + i * 2]; const im = row[2 + i * 2];
    return typeof re === "number" && typeof im === "number" && Number.isFinite(re) && Number.isFinite(im)
      ? [re, im] : null;
  });
}

function value(v: number)
{
  return Number.isFinite(v) ? <td title={String(v)}>{Number(v.toPrecision(7))}</td> : <td title="Undefined">—</td>;
}

function Matrix({ name, data, polar }: { name: string; data?: (Pair | null)[]; polar: boolean })
{
  if (!data) { return null; }
  return <table aria-label={name + " matrix"}>
    <thead><tr><th>S</th><th>{polar ? "Magnitude" : "Real"}</th><th>{polar ? "Phase [°]" : "Imaginary"}</th></tr></thead>
    <tbody>{data.map((pair, i) =>
    {
      const [re, im] = pair ?? [NaN, NaN];
      return <tr key={i}><th scope="row">{entries[i]}</th>
        {value(polar ? Math.hypot(re, im) : re)}
        {value(polar ? re === 0 && im === 0 ? NaN : Math.atan2(im, re) * 180 / Math.PI : im)}
      </tr>;
    })}</tbody>
  </table>;
}

export function SmithReadout({ run, a, b, polar, change, tool, pick, disabled, move }: {
  move: (key: "a" | "b") => React.ReactNode;
  run: AnalysisRun; a?: Cursor | null; b?: Cursor | null; polar: boolean;
  change: (value: boolean) => void; tool: string; pick: (key: "a" | "b") => void; disabled: boolean;
})
{
  const first = matrixAt(run, a); const second = matrixAt(run, b);
  const difference = first && second && first.map((point, i): Pair | null =>
  {
    const other = second[i];
    return point && other ? [point[0] - other[0], point[1] - other[1]] : null;
  });
  function readout(key: "a" | "b", cursor: Cursor | null | undefined, data?: (Pair | null)[])
  {
    const name = "Cursor " + key.toUpperCase();
    const frequency = cursor && run.table.rows[cursor.sample]?.[0];
    return <section className="result-readout" aria-label={name + " readout"}>
      <button disabled={disabled} aria-pressed={!!cursor || tool === key} onClick={() => pick(key)}>{name}</button>
      {move(key)}
      {cursor && frequency != null
        ? <> <span>{run.plots?.[0]?.curves[cursor.curve]?.name} · {frequency} Hz</span><Matrix name={name} data={data} polar={polar} /></>
        : <p>{tool === key ? "Select a reflection sample." : "Not placed"}</p>}
    </section>;
  }
  return <div className="result-cursors smith-readout" aria-label="Cursor controls">
    {readout("a", a, first)}{readout("b", b, second)}
    <section className="result-readout" aria-label="Cursor differences">
      <label>Cursor format <select value={polar ? "polar" : "rectangular"} onChange={event => change(event.currentTarget.value === "polar")}>
        <option value="rectangular">Re/Im</option><option value="polar">Mag/Ph (°)</option>
      </select></label> {difference && <strong>A − B</strong>}
      <Matrix name="A − B" data={difference} polar={polar} />
    </section>
  </div>;
}
