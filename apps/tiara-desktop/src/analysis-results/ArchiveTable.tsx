import { useState } from "react";
import type { AnalysisPlot } from "../analysis";
import { amplitudeCaption } from "./amplitude";
import { digitalBus } from "./digitalBus";
import type { PlotState } from "./resultPlot";

export function ArchiveTable({ plot, state }: { plot: AnalysisPlot; state?: PlotState })
{
  const [index, setIndex] = useState(0);
  const [page, setPage] = useState(0);
  const digital = plot.digital?.[index];
  const display = digital && digitalBus(digital, state, index);
  const points = plot.curves[index]?.points;
  const traces = plot.digital ?? plot.curves;
  const count = digital?.events.length ?? points?.length ?? 0;
  const first = page * 100;
  const last = Math.min(first + 100, count);
  return <div className="run-results">
    {traces.length > 0 && <label>Curve <select aria-label="Curve" value={index} onChange={(event) => { setIndex(Number(event.target.value)); setPage(0); }}>
      {traces.map((trace, curve) => <option key={curve} value={curve}>{trace.name}</option>)}
    </select></label>}
    {count === 0 ? <p>No recorded values.</p> : <>
      <table aria-label={digital ? "Digital transitions" : "Archived analysis values"}>
        <caption className="result-print-caption">{traces[index].name}</caption>
        <thead><tr><th>{plot.xLabel || "X"}</th>{display?.columns.length
          ? display.columns.map((member, bit) => <th key={bit}>{member}</th>)
          : <th>{amplitudeCaption(plot, state, index) || "Value"}</th>}</tr></thead>
        <tbody>{digital && display ? digital.events.slice(first, last).map(({ time, value }, row) => <tr key={`${index}:${first + row}`}>
          <td>{String(time)}</td>{display.cells(value).map((cell, bit) => <td key={bit}>{cell || "—"}</td>)}</tr>)
          : points?.slice(first, last).map((point, row) => <tr key={`${index}:${first + row}`}>
            <td>{point?.[0] ?? plot.curves[index].amplitudePoints?.[first + row]?.[0] ?? "—"}</td><td>{point?.[1] ?? "—"}</td></tr>)}</tbody>
      </table>
      <div className="table-pages"><button disabled={first === 0} onClick={() => setPage(page - 1)}>Previous</button><span>Rows {first + 1}–{last} of {count}</span><button disabled={last === count} onClick={() => setPage(page + 1)}>Next</button></div>
    </>}
  </div>;
}
