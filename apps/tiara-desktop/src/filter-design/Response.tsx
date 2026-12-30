import { useId, useState } from "react";
import { readingText } from "../instruments/controls/units";
import { SourceCode } from "../shared/SourceCode";
import { bands, download, type FilterPreview, type FilterSpec } from "./settings";

interface Props { spec: FilterSpec; preview: FilterPreview }

function Magnitude({ spec, preview }: Props)
{
  const clip = useId();
  const { startHz, stopHz, stopDb } = spec;
  const { points, edges } = preview;
  const low = Math.log10(startHz);
  const high = Math.log10(stopHz);
  const offset = (hz: number) => Math.log1p((hz - startHz) / startHz);
  const span = offset(stopHz);
  const x = (hz: number) => 55 + 390 * offset(hz) / span;
  // A transmission zero can be far below the useful display range.
  const maxLoss = Math.max(...points.map(point => -point.db));
  const extent = Math.max(stopDb, ...edges.map(point => -point.db), Math.min(2 * stopDb + 10, maxLoss));
  const step = Math.max(1, Math.ceil(extent / 25) * 5);
  const floor = -step * 5;
  const y = (db: number) => 18 + 174 * db / floor;
  const ticks = [startHz];
  for (let power = Math.ceil(low); power < high; power++)
  {
    const hz = 10 ** power;
    if (x(hz) - x(ticks.at(-1)!) > 92 && x(stopHz) - x(hz) > 92) { ticks.push(hz); }
  }
  ticks.push(stopHz);
  return <svg viewBox="0 0 490 230" role="img" aria-label="Magnitude in dB over logarithmic frequency">
    {ticks.map(hz => <g key={hz}>
      <line x1={x(hz)} x2={x(hz)} y1="18" y2="192" />
      <text x={x(hz)} y="214" textAnchor="middle">{readingText(hz, "Hz")}</text>
    </g>)}
    {Array.from({ length: 6 }, (_, index) => -index * step).map(db => <g key={db}>
      <line x1="55" x2="445" y1={y(db)} y2={y(db)} />
      <text x="46" y={y(db) + 4} textAnchor="end">{db || "0 dB"}</text>
    </g>)}
    {[-spec.passDb, -spec.stopDb].map(db =>
      <line key={db} className="filter-limit" x1="55" x2="445" y1={y(db)} y2={y(db)} />)}
    <defs><clipPath id={clip}><rect x="55" y="16" width="390" height="176" /></clipPath></defs>
    <polyline clipPath={`url(#${clip})`} points={points.map(({ hz, db }) => `${x(hz)},${y(db)}`).join(" ")} />
    {edges.map(({ hz, db }) => <circle key={hz} cx={x(hz)} cy={y(db)} r={4}>
      <title>{readingText(hz, "Hz")} · {db.toFixed(2)} dB</title>
    </circle>)}
  </svg>;
}

const views = ["Response", "Components", "SPICE"] as const;

export function Response({ spec, preview }: Props)
{
  const [view, setView] = useState<typeof views[number]>("Response");
  const { order, drive, load, edges, parts, netlist } = preview;
  return <section className="filter-results" aria-label="Filter preview">
    <div className="filter-views" role="group" aria-label="Preview">
      {views.map(label => <button key={label} type="button" aria-pressed={view === label}
        onClick={() => setView(label)}>{label}</button>)}
    </div>
    <div className="filter-summary">
      <strong>Order {order}</strong><span>Drive {readingText(drive, "V")}</span><span>Load {readingText(load, "Ω")}</span>
    </div>
    {view === "Response" && <>
      <Magnitude spec={spec} preview={preview} />
      <table aria-label="Edge response">
        <thead><tr><th>Edge</th><th>Frequency</th><th>Gain</th><th>Phase</th></tr></thead>
        <tbody>{edges.map(({ hz, db, phase }, i) => <tr key={hz}>
          <td>{bands[spec.selectivity].labels[i]}</td><td>{readingText(hz, "Hz")}</td>
          <td>{db.toFixed(2)} dB</td><td>{phase.toFixed(2)}°</td>
        </tr>)}</tbody>
      </table>
      <p>Gain is relative to 1 V at the load. Dashed lines mark the requested passband and stopband limits.</p>
    </>}
    {view === "Components" && <div className="filter-parts">
      <table aria-label="Components">
        <thead><tr><th>Reference</th><th>Value</th></tr></thead>
        <tbody>{parts.map(({ name, value }) => <tr key={name}><td>{name}</td><td>{value}</td></tr>)}</tbody>
      </table>
    </div>}
    {view === "SPICE" && <>
      <SourceCode tabIndex={0} aria-label="Filter netlist" language="spice">{netlist}</SourceCode>
      <button type="button" onClick={() => download("filter.cir", netlist, "text/plain")}>Download .cir</button>
    </>}
  </section>;
}
