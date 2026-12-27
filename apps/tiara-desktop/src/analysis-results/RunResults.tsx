import { useMemo, useEffect, useId, useState, useSyncExternalStore } from "react";
import type { AnalysisRun } from "../analysis";
import { AcPlots, segments } from "./AcPlots";
import { ResultSession, initialPlot, plotRange, resultPlots } from "./resultPlot";
import { forward, validPoint } from "./axes";
import { PlotAxes } from "./PlotAxes";
import { curveStyle, dashes } from "./presentation";
import { ArchiveTable } from "./ArchiveTable";
import { amplitudePlot } from "./amplitude";
import { DigitalResults } from "./DigitalResults";
import { PhasorDiagram, PhasorTable } from "./PhasorDiagram";
import type { PhasorTools } from "./PhasorDiagram";
import { ResultTextLayer } from "./ResultTextLayer";
import type { ResultTextTools } from "./resultText";

export function SnrLimits({ run }: { run: AnalysisRun })
{
  const limits = useMemo(() =>
  {
    const seen = new Set<string>();
    for (const row of run.table.rows)
    {
      for (const value of row) { if (typeof value === "string") { seen.add(value); } }
    }
    return [
      seen.has("+∞") && "+∞ dB for zero integrated noise",
      seen.has("−∞") && "−∞ dB for zero signal",
      seen.has("Undefined") && "Undefined for zero signal and noise (0/0)",
    ].filter(Boolean);
  }, [run.table.rows]);
  return limits.length ? <p className="snr-note" role="note">S/N curve gaps · {limits.join(" · ")}. The table retains these samples.</p> : null;
}

export function RunResults({ run, mode, session, phasorTools, textTools, axisLabels }: { run: AnalysisRun; axisLabels?: { xLabel: string; yLabel: string }; mode: "Table" | "Curves"; session?: ResultSession; phasorTools?: PhasorTools; textTools?: ResultTextTools })
{
  const [page, setPage] = useState(0);
  const clip = useId().replaceAll(":", "");
  const local = useMemo(() => new ResultSession(run), [run]);
  const store = session ?? local;
  const states = useSyncExternalStore(store.subscribe, store.getPresentationSnapshot);
  const annotations = useSyncExternalStore(store.subscribe, store.getText);
  useEffect(() => { setPage(0); }, [run.id ?? run]);
  const { columns, rows } = run.table;
  useEffect(() =>
  {
    setPage((current) => Math.min(current, Math.max(0, Math.ceil(rows.length / 100) - 1)));
  }, [rows.length]);
  if (run.phasorDiagram)
  {
    return mode === "Table" ? <PhasorTable diagram={run.phasorDiagram} session={store} />
      : <PhasorDiagram diagram={run.phasorDiagram} session={store} penWidth={run.curveWidth} tools={phasorTools}
        text={{ annotations: annotations[0] ?? [], tools: textTools }} />;
  }
  if (run.archive)
  {
    const [original] = run.archive.plots;
    if (!original) { return <p className="result-no-data">No saved curves on this page.</p>; }
    const plot = amplitudePlot(original, states[0]);
    if (plot.digital) { return <DigitalResults key={run.id} plot={plot} mode={mode} state={states[0]} text={{ annotations: annotations[0] ?? [] }} />; }
    if (mode === "Table") { return <ArchiveTable key={run.id} plot={plot} state={states[0]} />; }
    return <AcPlots plots={[plot]} session={store} width={run.curveWidth ?? 0} />;
  }
  if (mode === "Table")
  {
    return <div className="run-results">
      {run.noiseAnalysis?.diagram === "signalToNoise" && <SnrLimits run={run} />}
      <table aria-label="Analysis values"><thead><tr>{columns.map((name, index) => <th key={index}>{name}</th>)}</tr></thead>
      <tbody>{rows.slice(page * 100, (page + 1) * 100).map((row, index) => <tr key={page * 100 + index}>{row.map((value, column) => <td key={column} title={String(value)}>{typeof value === "number" ? value.toPrecision(7) : value}</td>)}</tr>)}</tbody></table>
      <div className="table-pages"><button disabled={page === 0} aria-label="Previous analysis rows" onClick={() => setPage(page - 1)}>Previous</button><span>Rows {page * 100 + 1}–{Math.min((page + 1) * 100, rows.length)} of {rows.length}</span><button disabled={(page + 1) * 100 >= rows.length} aria-label="Next analysis rows" onClick={() => setPage(page + 1)}>Next</button></div>
    </div>;
  }
  if (run.plots || (states[0]?.groups ?? run.curveGroups)?.length)
  {
    return <>
      {run.noiseAnalysis?.diagram === "signalToNoise" && <SnrLimits run={run} />}
      <AcPlots plots={resultPlots(run)} session={store} width={run.curveWidth ?? 0} groups={run.curveGroups} />
    </>;
  }
  const plot = { ...resultPlots(run)[0], ...axisLabels }; const state = states[0] ?? initialPlot(plot, run.curveWidth ?? 0);
  const range = plotRange(plot, state);
  const [minX, maxX, minY, maxY] = range ?? [0, 1, 0, 1];
  const style = (index: number) => state.styles[index] ?? curveStyle(plot.curves[index].name, state.birthWidth);
  const x = (value: number) => 58 + (forward(value, state.axes.x) - minX) / (maxX - minX || 1) * 780;
  const y = (value: number) => 154 - (forward(value, state.axes.y) - minY) / (maxY - minY || 1) * 132;
  return <div className="run-results curves">
    {range ? <svg viewBox="0 0 880 212" role="img" aria-label="Analysis curves">
      <defs><clipPath id={clip}><rect x="58" y="18" width="780" height="136" /></clipPath></defs>
      <PlotAxes plot={plot} visible={state.visible} axes={state.axes} range={range} box={[58, 22, 780, 132]} show={state.showAxes} grid={state.showGrid} />
      <g clipPath={`url(#${clip})`}>{[...state.visible].map((index) => <g key={index} className={`color-${index % 8}`} style={{ color: style(index).color ?? undefined }}><title>{style(index).title}</title>{style(index).lineStyle !== "clear" && segments(plot.curves[index].points.map((point) => validPoint(point, state.axes) ? point : null)).map((segment, part) => segment.length === 1
        ? <circle key={part} cx={x(segment[0][0])} cy={y(segment[0][1])} r="2" fill="currentColor" />
        : <polyline key={part} className="curve-line" style={{ strokeWidth: style(index).lineWidth || 1 / window.devicePixelRatio }} strokeDasharray={dashes[style(index).lineStyle]} vectorEffect={style(index).lineWidth === 0 ? "non-scaling-stroke" : undefined} points={segment.map((point) => `${x(point[0])},${y(point[1])}`).join(" ")} />)}</g>)}</g>
      <ResultTextLayer annotations={annotations[0] ?? []} width={880} height={212} />
    </svg> : annotations[0]?.length ? <svg viewBox="0 0 880 212" role="img" aria-label="Analysis curves">
      <ResultTextLayer annotations={annotations[0]} width={880} height={212} />
    </svg> : <p>{state.visible.size ? "Values exceed the supported plot range. Use the table." : "Select a curve to draw."}</p>}
    <div className="curve-legend" aria-label="Visible curves">{plot.curves.map((_, index) => <label key={index} className={`color-${index % 8}`} style={{ color: style(index).color ?? undefined }}><input type="checkbox" checked={state.visible.has(index)} onChange={(event) =>
    {
      store.setVisible(0, state, index, event.target.checked);
    }} />{style(index).title}</label>)}</div>
    {rows.length > 2000 && <p>Curves show up to 2,000 points. The table contains all values.</p>}
  </div>;
}
