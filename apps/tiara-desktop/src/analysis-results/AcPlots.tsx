import { useId, useSyncExternalStore } from "react";
import type { AnalysisPlot } from "../analysis";
import { CurvePath } from "./CurvePath";
import { shiftedPlot, curveRow, initialPlot, plotRange, ResultSession } from "./resultPlot";
import type { PlotState } from "./resultPlot";
import { curveStyle } from "./presentation";
import { forward } from "./axes";
import { PlotAxes } from "./PlotAxes";
import { SmithGrid, smithRange } from "./SmithGrid";
import { HarmonicStems, stemBaseline } from "./HarmonicStems";
import { ResultTextLayer } from "./ResultTextLayer";
import type { ResultTextAnnotation } from "./resultText";

function AcPlot({ plot, state, onVisible, annotations, indexes }: { plot: AnalysisPlot; state: PlotState; onVisible: (index: number, visible: boolean) => void; annotations: readonly ResultTextAnnotation[]; indexes?: number[] })
{
  const clip = useId().replaceAll(":", "");
  const view = plotRange(plot, state);
  const range = view && plot.smith ? smithRange(view, 128) : view;
  const [minX, maxX, minY, maxY] = range ?? [0, 1, 0, 1];
  const style = (index: number) => state.styles[index] ?? curveStyle(plot.curves[index].name, state.birthWidth);
  const x = (value: number) => 78 + (forward(value, state.axes.x) - minX) / (maxX - minX || 1) * 740;
  const y = (value: number) => 154 - (forward(value, state.axes.y) - minY) / (maxY - minY || 1) * 128;
  const baseline = range && plot.harmonicStems ? stemBaseline(range, state.axes.y, 154, 128) : undefined;
  return <section className="ac-plot" aria-label={`${plot.title} diagram`}>
    <h3>{plot.title}</h3>
    {range ? <svg viewBox="0 0 880 210" role="img" aria-label={plot.title}>
      <defs><clipPath id={clip}><rect x="78" y="22" width="740" height="132" /></clipPath></defs>
      {plot.smith ? <g clipPath={`url(#${clip})`}><SmithGrid x={x} y={y} axes={state.showAxes} grid={state.showGrid} compact /></g>
        : <PlotAxes plot={plot} visible={state.visible} axes={state.axes} range={range} box={[78, 26, 740, 128]} show={state.showAxes} grid={state.showGrid} wholeX={plot.harmonicStems} />}
      <g clipPath={`url(#${clip})`}>{[...state.visible].map((index) => <g key={index} className={`color-${index % 8}`} style={{ color: style(index).color ?? undefined }}><title>{style(index).title}</title>{baseline !== undefined
        ? <HarmonicStems points={plot.curves[index].points} axes={state.axes} x={x} y={y} baseline={baseline} style={style(index)} />
        : <CurvePath compact points={plot.curves[index].points} axes={state.axes} style={style(index)} x={x} y={y} box={[78, 26, 740, 128]} />}</g>)}</g>
      <ResultTextLayer annotations={annotations} width={880} height={210} projection={{ x, y }} />
    </svg> : annotations.length ? <svg viewBox="0 0 880 210" role="img" aria-label={plot.title}>
      <ResultTextLayer annotations={annotations} width={880} height={210} />
    </svg> : <p>{state.visible.size ? "No defined values are available in the supported plot range. Use the table." : "Select a curve to draw."}</p>}
    <div className="curve-legend" aria-label={`${plot.title} visible curves`}>{(indexes ?? plot.curves.map((_, i) => i)).map(index => <label key={index} className={`color-${index % 8}`} style={{ color: style(index).color ?? undefined }}><input type="checkbox" checked={state.visible.has(index)} onChange={(event) =>
    {
      onVisible(index, event.target.checked);
    }} />{style(index).title}</label>)}</div>
    {plot.title === "Bode amplitude" && plot.yLabel === "Amplitude [dBV]" && <p>Bode amplitude uses 1 V as its reference (dBV).</p>}
    {plot.title === "Bode amplitude" && plot.yLabel === "Amplitude [dB re 1 A]" && <p>Bode amplitude uses 1 A as its reference.</p>}
    {plot.title === "Group Delay" && <p>Delay is estimated from sampled phase. Use a finer sweep near sharp phase changes.</p>}
    {plot.curves.some((curve) => curve.points.includes(null)) && <p>Undefined values leave gaps. Phase and delay are undefined at zero magnitude.</p>}
    {!plot.harmonicStems && plot.curves.some((curve) => curve.points.length > 2000) && <p>Curves show up to 2,000 points. The table contains all source values.</p>}
  </section>;
}

export function AcPlots({ plots, session, width, groups }: { plots: AnalysisPlot[]; session: ResultSession; width: number; groups?: number[][] })
{
  const states = useSyncExternalStore(session.subscribe, session.getPresentationSnapshot);
  const annotations = useSyncExternalStore(session.subscribe, session.getText);
  return <div className="run-results ac-plots">{plots.length ? plots.map((source, index) =>
  {
    const state = states[index] ?? initialPlot(source, width);
    const plot = shiftedPlot(source, state);
    const onVisible = (curve: number, visible: boolean) => session.setVisible(index, state, curve, visible);
    const rows = state.groups ?? groups;
    if (!rows || rows.length < 2)
    {
      return <AcPlot key={index} plot={plot} state={state} annotations={annotations[index] ?? []} onVisible={onVisible} />;
    }
    return rows.map((indexes, row) => <AcPlot key={`${index}-${row}`} plot={plot} indexes={indexes}
      state={curveRow(state, indexes, row)} annotations={(annotations[index] ?? []).filter(item => (item.row ?? 0) === row)} onVisible={onVisible} />);
  }) : <p>No diagrams were selected. Use the table to inspect all values.</p>}</div>;
}
