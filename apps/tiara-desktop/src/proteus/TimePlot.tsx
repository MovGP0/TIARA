import { useState } from "react";
import { readingText } from "../instruments/controls/units";
import { left, Trace, usePlotSize } from "./AnalysisPlot";

type Row = [number, number, number];

export function TimePlot({ rows, unit }: { rows: Row[]; unit: string })
{
  const { panel, width, size } = usePlotSize();
  const [cursor, setCursor] = useState(0);
  const [showTable, setShowTable] = useState(false);
  const [time, drive, voltage] = rows[cursor];
  const last = rows.length - 1;
  const pageSize = 100;
  const start = Math.floor(cursor / pageSize) * pageSize;
  const end = Math.min(start + pageSize, rows.length);
  const stop = rows[last][0];
  const positions = rows.map(([t]) => t / stop);
  const cursorX = left + width * positions[cursor];
  const divisions = Math.min(4, Math.floor(width / 110));
  const seconds = (t: number) => readingText(t, "s");

  // Corners inserted between regular steps can be very close to a grid point.
  // Position both traces in real time. Keyboard navigation visits every sample.
  function nearest(fraction: number)
  {
    let lo = 0, hi = last;
    while (lo < hi)
    {
      const i = Math.floor((lo + hi) / 2);
      if (positions[i] < fraction) { lo = i + 1; } else { hi = i; }
    }
    setCursor(lo && fraction - positions[lo - 1] < positions[lo] - fraction ? lo - 1 : lo);
  }
  return <div className="proteus-ac-results" ref={panel}>
    <output aria-label="Transient reading">
      <strong>{seconds(time)}</strong>
      <span>Source {readingText(drive, unit)}</span>
      <span>Output {readingText(voltage, "V")}</span>
    </output>
    <svg role="img" aria-label="Applied source and output voltage versus time" viewBox={"0 0 " + size + " 258"}
      onPointerDown={event =>
      {
        const transform = event.currentTarget.getScreenCTM();
        if (!transform) { return; }
        const { x } = new DOMPoint(event.clientX, event.clientY).matrixTransform(transform.inverse());
        nearest((x - left) / width);
      }}>
      {Array.from({ length: divisions + 1 }, (_, i) =>
      {
        const x = left + width * i / divisions;
        return <g key={i}>
          <line x1={x} x2={x} y1="30" y2="102" />
          <line x1={x} x2={x} y1="148" y2="220" />
          <text x={x} y="244" textAnchor="middle">{seconds(stop * (i / divisions))}</text>
        </g>;
      })}
      <line className="ac-cursor" x1={cursorX} x2={cursorX} y1="30" y2="220" />
      <Trace width={width} positions={positions} values={rows.map(r => r[1])} cursor={cursor} top={30}
        label={unit === "A" ? "Applied current" : "Applied voltage"} unit={unit} />
      <Trace width={width} positions={positions} values={rows.map(r => r[2])} cursor={cursor} top={148}
        label="Output voltage" unit="V" secondary />
    </svg>
    <input style={{ marginLeft: 100 * left / size + "%", width: 100 * width / size + "%" }}
      type="range" min="0" max="1" step="any" value={positions[cursor]} aria-label="Time cursor"
      aria-valuetext={seconds(time)} onChange={event => nearest(Number(event.target.value))}
      onKeyDown={event =>
      {
        const delta = { ArrowRight: 1, ArrowUp: 1, ArrowLeft: -1, ArrowDown: -1 }[event.key];
        if (!delta) { return; }
        event.preventDefault();
        setCursor(Math.max(0, Math.min(last, cursor + delta)));
      }} />
    <details onToggle={event => setShowTable(event.currentTarget.open)}>
      <summary>Samples ({rows.length})</summary>
      {showTable && rows.length > pageSize && <div className="proteus-drive">
        <button type="button" disabled={!start} onClick={() => setCursor(start - pageSize)}>Previous</button>
        <span>Samples {start + 1}–{end} of {rows.length}</span>
        <button type="button" disabled={end > last} onClick={() => setCursor(end)}>Next</button>
      </div>}
      {showTable && <div key={start} className="proteus-table">
        <table aria-label="Transient samples">
          <thead><tr><th>Time</th><th>Source</th><th>Output</th></tr></thead>
          <tbody>{rows.slice(start, end).map(([t, a, v], i) => <tr key={i}>
            <td><button type="button" aria-pressed={cursor === start + i} onClick={() => setCursor(start + i)}>{seconds(t)}</button></td>
            <td>{readingText(a, unit)}</td><td>{readingText(v, "V")}</td>
          </tr>)}</tbody>
        </table>
      </div>}
    </details>
  </div>;
}
