import { useId, useState } from "react";
import { readingText } from "../instruments/controls/units";
import { SourceCode } from "../shared/SourceCode";
import { bands, download, type FilterPreview, type FilterSpec } from "./settings";

interface Props { spec: FilterSpec; preview: FilterPreview }

// Transition regions are unconstrained. Compare solved samples in the
// pass and stop bands, including each mask edge and any peaking.
function maskExcess(spec: FilterSpec, { hz, db }: FilterPreview["points"][number])
{
  const [a, b, c, d] = spec.edges;
  const inBand = hz >= b && hz <= c;
  const outside = hz <= a || hz >= d;
  const pass = spec.selectivity === "lowpass" ? hz <= a : spec.selectivity === "highpass" ? hz >= b
    : spec.selectivity === "bandpass" ? inBand : outside;
  const stop = spec.selectivity === "lowpass" ? hz >= b : spec.selectivity === "highpass" ? hz <= a
    : spec.selectivity === "bandpass" ? outside : inBand;
  const { passDb, stopDb } = designLimits(spec);
  if (pass) { return Math.max(db, -passDb - db, 0); }
  return stop ? Math.max(db + stopDb, 0) : 0;
}

type PlotSettings = Pick<FilterSpec, "startHz" | "stopHz" | "passDb" | "passDb2" | "stopDb" | "stopDb2">;

function designLimits(spec: PlotSettings)
{
  return {
    passDb: Math.min(spec.passDb, spec.passDb2 ?? spec.passDb),
    stopDb: Math.max(spec.stopDb, spec.stopDb2 ?? spec.stopDb),
  };
}

function worstMiss(spec: FilterSpec, points: FilterPreview["points"])
{
  let worst: { hz: number; excess: number } | undefined;
  for (const point of points)
  {
    const excess = maskExcess(spec, point);
    if (excess > (worst?.excess ?? 1e-6)) { worst = { hz: point.hz, excess }; }
  }
  return worst;
}

export function Magnitude({ spec, preview }: { spec: PlotSettings; preview: Pick<FilterPreview, "points" | "edges"> })
{
  const clip = useId();
  const { startHz, stopHz } = spec;
  const { passDb, stopDb } = designLimits(spec);
  const { points, edges } = preview;
  const low = Math.log10(startHz);
  const high = Math.log10(stopHz);
  const offset = (hz: number) => Math.log1p((hz - startHz) / startHz);
  const span = offset(stopHz);
  const x = (hz: number) => 55 + 390 * offset(hz) / span;
  // A transmission zero can be far below the useful display range.
  const maxLoss = Math.max(...points.map(point => -point.db));
  const extent = Math.max(stopDb, ...edges.map(point => -point.db), Math.min(2 * stopDb + 10, maxLoss));
  const peak = Math.max(0, ...points.map(point => point.db));
  const top = peak > 1e-6 ? Math.ceil(peak / 5) * 5 : 0;
  const step = Math.max(1, Math.ceil((extent + top) / 25) * 5);
  const y = (db: number) => 18 + 174 * (top - db) / (step * 5);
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
    {Array.from({ length: 6 }, (_, index) => top - index * step).map(db => <g key={db}>
      <line x1="55" x2="445" y1={y(db)} y2={y(db)} />
      <text x="46" y={y(db) + 4} textAnchor="end">{db === top ? db + " dB" : db}</text>
    </g>)}
    {[-passDb, -stopDb].map(db =>
      <line key={db} className="filter-limit" x1="55" x2="445" y1={y(db)} y2={y(db)} />)}
    <defs><clipPath id={clip}><rect x="55" y="16" width="390" height="176" /></clipPath></defs>
    <polyline clipPath={`url(#${clip})`} points={points.map(({ hz, db }) => `${x(hz)},${y(db)}`).join(" ")} />
    {edges.map(({ hz, db }) => <circle key={hz} cx={x(hz)} cy={y(db)} r={4}>
      <title>{readingText(hz, "Hz")} · {db.toFixed(2)} dB</title>
    </circle>)}
  </svg>;
}

const views = ["Response", "Components", "SPICE"] as const;

interface ResponseProps extends Props { onExport: () => void; exporting: boolean; disabled: boolean }

export function Response({ spec, preview, onExport, exporting, disabled }: ResponseProps)
{
  const [view, setView] = useState<typeof views[number]>("Response");
  const { order, drive, load, edges, targetEdges, parts, netlist } = preview;
  const missed = targetEdges && worstMiss(spec, preview.points);
  return <section className="filter-results" aria-label="Filter preview">
    <div className="filter-views" role="group" aria-label="Preview">
      {views.map(label => <button key={label} type="button" aria-pressed={view === label}
        onClick={() => setView(label)}>{label}</button>)}
      <button type="button" className="filter-export" onClick={onExport} disabled={disabled}>
        {exporting ? "Exporting…" : "Download macro (.tsm)"}
      </button>
    </div>
    <div className="filter-summary">
      <strong>Order {order}</strong><span>Drive {readingText(drive, "V")}</span><span>Load {readingText(load, "Ω")}</span>
    </div>
    {missed && <p className="filter-warning" role="status">The selected model misses the requested limits by
      {" "}{Number(missed.excess.toPrecision(3))} dB at {readingText(missed.hz, "Hz")}. Check the model, bandwidth and filter settings.</p>}
    {view === "Response" && <>
      <Magnitude spec={spec} preview={preview} />
      <table aria-label="Edge response">
        <thead><tr><th>Edge</th><th>Frequency</th><th>Gain{targetEdges && <small>Target</small>}</th>
          <th>Phase{targetEdges && <small>Target</small>}</th></tr></thead>
        <tbody>{edges.map(({ hz, db, phase }, i) => <tr key={hz}>
          <td>{bands[spec.selectivity].labels[i]}</td><td>{readingText(hz, "Hz")}</td>
          <td>{db.toFixed(2)} dB{targetEdges && <small>{targetEdges[i].db.toFixed(2)} dB</small>}</td>
          <td>{phase.toFixed(2)}°{targetEdges && <small>{targetEdges[i].phase.toFixed(2)}°</small>}</td>
        </tr>)}</tbody>
      </table>
      <p>{targetEdges && "The curve and first reading show the solved circuit. Targets show the ideal response. "}
        Gain is relative to 1 V at the load. Dashed lines mark the requested passband and stopband limits.</p>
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
    <p>The macro uses global ground. Connect IN through R1 ({readingText(spec.resistance, "Ω")}) to the source
      and OUT through R2 ({readingText(load, "Ω")}) to ground.</p>
  </section>;
}
