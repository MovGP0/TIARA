import { useId, useSyncExternalStore, type ReactNode } from "react";
import type { AnalysisPlot } from "../analysis";
import { Rsx } from "../instruments/Rsx";
import { curveSnapshot } from "./CurvePath";
import { shiftedPlot, curveRow, initialPlot, plotRange, ResultSession } from "./resultPlot";
import type { PlotState } from "./resultPlot";
import { curveStyle } from "./presentation";
import { forward } from "./axes";
import { axisLabels } from "./PlotAxes";
import { smithSnapshot, smithRange } from "./SmithGrid";
import { stemSnapshot, stemBaseline } from "./HarmonicStems";
import { ResultTextLayer } from "./ResultTextLayer";
import type { ResultTextAnnotation } from "./resultText";

type VisibilityCommand = { plot: number; index: number; visible: boolean };

function rowSnapshot(plot: AnalysisPlot, state: PlotState, annotations: readonly ResultTextAnnotation[],
  indexes: number[] | undefined, clip: string, slots: Record<string, ReactNode>)
{
  const view = plotRange(plot, state);
  const range = view && plot.smith ? smithRange(view, 128) : view;
  const [minX, maxX, minY, maxY] = range ?? [0, 1, 0, 1];
  const { axes, visible, showGrid: grid, showAxes: show } = state;
  const x = (value: number) => 78 + (forward(value, axes.x) - minX) / (maxX - minX || 1) * 740;
  const y = (value: number) => 154 - (forward(value, axes.y) - minY) / (maxY - minY || 1) * 128;
  const box: [number, number, number, number] = [78, 26, 740, 128];
  const style = (i: number) => state.styles[i] ?? curveStyle(plot.curves[i].name, state.birthWidth);
  function item(index: number) {
    const { color, title } = style(index);
    return { index, color, title, checked: visible.has(index) };
  }
  slots[clip] = <ResultTextLayer annotations={annotations} width={880} height={210} projection={range ? { x, y } : undefined} />;
  return {
    clip, annotations: !!annotations.length, selected: !!visible.size,
    legend: (indexes ?? [...plot.curves.keys()]).map(item),
    axes: range && !plot.smith ? { box, show, grid, ...axisLabels({ plot, axes, visible, range, wholeX: plot.harmonicStems }) } : undefined,
    smith: range && plot.smith ? smithSnapshot({ x, y, axes: show, grid, compact: true }) : undefined,
    curves: range ? [...visible].map(index => {
      const props = { x, y, axes, points: plot.curves[index].points, style: style(index) };
      return { ...item(index), ...(plot.harmonicStems
        ? { stems: stemSnapshot({ ...props, baseline: stemBaseline(range, axes.y, 154, 128) }) }
        : { path: curveSnapshot({ ...props, compact: true, box }) }) };
    }) : [],
  };
}

export function AcPlots({ plots, session, width, groups }: { plots: AnalysisPlot[]; session: ResultSession; width: number; groups?: number[][] })
{
  const prefix = useId().replaceAll(":", "");
  const states = useSyncExternalStore(session.subscribe, session.getPresentationSnapshot);
  const annotations = useSyncExternalStore(session.subscribe, session.getText);
  const slots: Record<string, ReactNode> = {};
  const presentations = plots.map((plot, i) => states[i] ?? initialPlot(plot, width));
  const snapshot = plots.map((source, i) => {
    const state = presentations[i];
    const plot = shiftedPlot(source, state);
    const rows = state.groups ?? groups;
    const notes = annotations[i] ?? [];
    const clip = prefix + "-" + i;
    return {
      title: plot.title, yLabel: plot.yLabel, harmonicStems: plot.harmonicStems,
      samples: plot.curves.map(curve => ({ count: curve.points.length, gap: curve.points.includes(null) })),
      rows: !rows || rows.length < 2 ? [rowSnapshot(plot, state, notes, undefined, clip, slots)]
        : rows.map((indexes, row) => rowSnapshot(plot, curveRow(state, indexes, row),
          notes.filter(item => (item.row ?? 0) === row), indexes, clip + "-" + row, slots)),
    };
  });
  return <Rsx view="AcPlots" snapshot={snapshot} slots={slots}
    send={({ plot, index, visible }: VisibilityCommand) => session.setVisible(plot, presentations[plot], index, visible)} />;
}
