import type { AxisKey, AxisPair } from "./axes";
import { axisTicks, engineeringReading, fontStyle, inverse, nativeAxisTitle, transientAxis } from "./axes";
import type { AnalysisPlot } from "../analysis";
import type { Range } from "./resultPlot";

interface AxisSource
{
  axes: AxisPair; plot: AnalysisPlot; visible: ReadonlySet<number>; range: Range; wholeX?: boolean;
}

export function axisLabels({ axes: source, plot, visible, range, wholeX }: AxisSource)
{
  const axes = { ...source };
  if (plot.transientTime)
  {
    if (source.x.title === plot.xLabel) { axes.x = transientAxis(source.x, [range[0], range[1]], "Time", "s"); }
    if (source.y.title === plot.yLabel && visible.size)
    {
      const names = [...visible].map(index => plot.curves[index].name);
      if (names.every(name => /^I\(/i.test(name))) { axes.y = transientAxis(source.y, [range[2], range[3]], "Current", "A"); }
      if (names.every(name => /^V\(/i.test(name))) { axes.y = transientAxis(source.y, [range[2], range[3]], "Voltage", "V"); }
    }
  }
  let x = axisTicks(range[0], range[1], axes.x, wholeX);
  if (plot.frequencyTicks && axes.x.numberFormat === "general" && axes.x.divideByFactor === 1)
  {
    const span = range[1] - range[0];
    const decades = Math.round(span);
    if (axes.x.scale === "logarithmic" && decades >= 2 && decades <= 8 && Math.abs(span - decades) < 1e-8)
    {
      x = axisTicks(range[0], range[1], { ...axes.x, divisions: decades });
    }
    const ticks = x.map(({ fraction }) => ({ fraction, label: engineeringReading(inverse(range[0] + span * fraction, axes.x), "Hz") }));
    if (new Set(ticks.map(t => t.label)).size === ticks.length) { x = ticks; }
  }
  const y = axisTicks(range[2], range[3], axes.y);
  const labels = (key: AxisKey, ticks: typeof x, suffix: string | undefined, offset: number) => ({
    axis: axes[key],
    ticks: axes[key] === source[key] ? ticks : ticks.map(({ fraction, label }) => ({ fraction, label: Number.isFinite(Number(label)) ? String(Number(label)) : label })),
    title: nativeAxisTitle(axes[key], suffix, range[offset], range[offset + 1]) + (axes[key].scale === "logarithmic" ? " · logarithmic" : ""),
  });
  return { x: labels("x", x, plot.xSuffix, 0), y: labels("y", y, plot.ySuffix, 2) };
}

interface Props extends AxisSource
{
  box: [number, number, number, number]; grid?: boolean; show?: boolean; onEdit?: (key: AxisKey) => void;
}

export function PlotAxes({ box, grid = false, show = true, onEdit, ...source }: Props)
{
  const [left, top, width, height] = box;
  const labels = axisLabels(source);
  const x = labels.x.ticks; const y = labels.y.ticks;
  const axes = source.axes;
  return <>
    {grid && <g className="result-grid">{x.map(({ fraction }, index) => <path key={`x${index}`} d={`M${left + width * fraction} ${top}v${height}`} />)}{y.map(({ fraction }, index) => <path key={`y${index}`} d={`M${left} ${top + height * fraction}h${width}`} />)}</g>}
    {show && <g className="result-axes">
      <path className="plot-axis" d={`M${left} ${top}v${height}h${width}`} />
      {x.map(({ fraction, label }, index) => <text key={`x${index}`} data-axis-tick="x" x={left + width * fraction} y={top + height + 19} textAnchor={fraction === 0 ? "start" : fraction === 1 ? "end" : "middle"} style={fontStyle(axes.x.numberFont)}>{label}</text>)}
      {y.map(({ fraction, label }, index) => <text key={`y${index}`} data-axis-tick="y" x={left - 5} y={top + height * (1 - fraction)} textAnchor="end" style={fontStyle(axes.y.numberFont)}>{label}</text>)}
      <text data-axis-title="x" x={left + width / 2} y={top + height + 38} textAnchor="middle" style={fontStyle(axes.x.axisFont)} onDoubleClick={(event) => { event.stopPropagation(); onEdit?.("x"); }}>{labels.x.title}</text>
      <text data-axis-title="y" x={left + width / 2} y={top + height + 55} textAnchor="middle" style={fontStyle(axes.y.axisFont)} onDoubleClick={(event) => { event.stopPropagation(); onEdit?.("y"); }}>{labels.y.title}</text>
    </g>}
  </>;
}
