import type { AnalysisPlot } from "../analysis";
import type { PlotState } from "./resultPlot";
import { validPoint } from "./axes";
import { curveAxes } from "./amplitude";

type Point = [number, number];

function formatted(value: number)
{
  return Number.isFinite(value) ? value.toPrecision(10) : "—";
}

/** Use the original sample on the cursor's own trace. On other traces
 * interpolate only inside one uninterrupted segment. Multiple crossings
 * with different values are ambiguous and cannot supply a single reading. */
function atX(plot: AnalysisPlot, state: PlotState, index: number, kind: "a" | "b", x: number)
{
  const points = plot.curves[index].points;
  const cursor = state[kind];
  if (cursor?.curve === index) { return points[cursor.sample]?.[1] ?? NaN; }
  const axes = curveAxes(state, index);
  let value: number | undefined;
  let prior: Point | undefined;
  for (const point of points)
  {
    if (!validPoint(point, axes)) { prior = undefined; continue; }
    let hit: number | undefined;
    if (point[0] === x) { hit = point[1]; }
    else if (prior && Math.min(prior[0], point[0]) < x && x < Math.max(prior[0], point[0]))
    {
      const ratio = (x - prior[0]) / (point[0] - prior[0]);
      hit = prior[1] * (1 - ratio) + point[1] * ratio;
    }
    if (hit !== undefined)
    {
      if (value !== undefined && value !== hit) { return NaN; }
      value = hit;
    }
    prior = point;
  }
  return value ?? NaN;
}

export function CursorGrid({ plot, state, a, b, frequency }: {
  plot: AnalysisPlot; state: PlotState; a?: Point | null; b?: Point | null; frequency: boolean;
})
{
  const dx = a && b ? b[0] - a[0] : NaN;
  // The reference grid uses a tolerance. The selected pair uses exact zero.
  const interval = Math.abs(dx) < 1e-12 ? NaN : dx;
  return <table className="cursor-grid" aria-label="All curves at cursors">
    <thead><tr><th>Curve</th>{a && <th>A</th>}{b && <th>B</th>}
      {a && b && <><th>B − A</th>{frequency && <th>Freq &amp; Slope</th>}</>}</tr></thead>
    <tbody>
      <tr><th scope="row">{plot.xLabel}</th>{a && <td>{formatted(a[0])}</td>}{b && <td>{formatted(b[0])}</td>}
        {a && b && <><td>{formatted(dx)}</td>{frequency && <td>{formatted(1 / Math.abs(interval))}</td>}</>}</tr>
      {plot.curves.map((curve, i) =>
      {
        const first = a ? atX(plot, state, i, "a", a[0]) : NaN;
        const last = b ? atX(plot, state, i, "b", b[0]) : NaN;
        return <tr key={i}><th scope="row">{state.styles[i]?.title ?? curve.name}</th>
          {a && <td>{formatted(first)}</td>}{b && <td>{formatted(last)}</td>}
          {a && b && <><td>{formatted(last - first)}</td>{frequency && <td>{formatted((last - first) / interval)}</td>}</>}
        </tr>;
      })}
    </tbody>
  </table>;
}

export function FrequencySlope({ dx, dy }: { dx: number; dy: number })
{
  return <>
    <dt title="Reciprocal of the absolute X interval">Frequency</dt><dd>{formatted(dx === 0 ? 0 : 1 / Math.abs(dx))}</dd>
    <dt>Slope</dt><dd>{formatted(!Number.isFinite(dy) ? NaN : dx === 0 ? 0 : dy / dx)}</dd>
  </>;
}
