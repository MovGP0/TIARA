import type { AnalysisPlot, AnalysisRun } from "../analysis";
import type { ClipboardPlot } from "./clipboardArtwork";
import { amplitudeTitle, curveAxes } from "./amplitude";
import { digitalBus } from "./digitalBus";
import { initialPlot } from "./resultPlot";
import type { PlotState, ResultSession } from "./resultPlot";
import { curveStyle } from "./presentation";
import type { CurveStyle } from "./presentation";

export interface ComparisonCurve
{
  points: AnalysisPlot["curves"][number]["points"];
  style: CurveStyle;
}

export function selectionPlots(run: AnalysisRun, plots: AnalysisPlot[], states: Record<number, PlotState>,
  session: ResultSession, active: number, all: boolean): ClipboardPlot[]
{
  return plots.flatMap((plot, index) =>
  {
    if (!all && index !== active) { return []; }
    const state = states[index] ?? initialPlot(plot, run.curveWidth);
    const indexes = (plot.digital ?? plot.curves).flatMap((_, trace) => all || state.selected.has(trace) ? [trace] : []);
    if (!indexes.length) { return []; }
    const copied = { ...plot, savedFigures: all ? state.drawings ?? plot.savedFigures : undefined };
    return [{ plot: copied, state, indexes, groups: state.groups ?? run.curveGroups, annotations: all ? session.getText()[index] : undefined }];
  });
}

function pen({ state, plot }: ClipboardPlot, index: number)
{
  const trace = (plot.digital ?? plot.curves)[index];
  return state.styles[index] ?? curveStyle(trace.name, state.birthWidth, trace.pen);
}

/** Keep original samples, including gaps and repeated X values, independent of display decimation. */
export function editableCurves(entries: ClipboardPlot[]): ComparisonCurve[]
{
  return entries.flatMap(entry => entry.plot.digital ? [] : entry.indexes.map(index => ({
    points: entry.plot.curves[index].points, style: pen(entry, index),
  })));
}

// Quote spreadsheet formulas in labels without changing numeric samples.
export function label(value: string)
{
  const cell = value.replace(/[\t\r\n\0]/g, " ");
  return /^\s*[=+\-@]/.test(cell) ? "'" + cell : cell;
}

/** Separate X columns keep unrelated grids, digital transitions and blank samples aligned. */
export function selectionText(name: string, entries: ClipboardPlot[]): string
{
  const lines = [label(name)];
  let length = lines[0].length;
  function line(cells: (string | number)[])
  {
    const row = cells.join("\t");
    length += row.length + 2;
    if (length > 32 * 1024 * 1024) { throw new Error("Too many values for the clipboard. Select fewer curves."); }
    lines.push(row);
  }
  for (const entry of entries)
  {
    const { plot, indexes } = entry;
    line([label(plot.title)]);
    const lanes = plot.digital;
    const displays = lanes && indexes.map(index => digitalBus(lanes[index], entry.state, index));
    const series = indexes.map(index => lanes ? lanes[index].events : plot.curves[index].points);
    line(indexes.flatMap((index, column) =>
    {
      const display = displays?.[column];
      const members = display?.members;
      const name = pen(entry, index).title;
      const title = plot.curves[index]?.amplitudePoints && curveAxes(entry.state, index).y.scale === "decibels"
        ? amplitudeTitle(name, "decibels") : name;
      const numeric = display?.format ? [label(title + " (" + display.format + ")")] : [];
      return [label(plot.xLabel), ...numeric, label(members?.length ? title + " (" + members.join(", ") + ")" : title)];
    }));
    const count = series.reduce((max, items) => Math.max(max, items.length), 0);
    for (let i = 0; i < count; ++i)
    {
      const cells: (string | number)[] = [];
      for (const [column, values] of series.entries())
      {
        const sample = values[i];
        const display = displays?.[column];
        if (!sample)
        {
          cells.push(plot.curves[indexes[column]]?.amplitudePoints?.[i]?.[0] ?? "", "");
          if (display?.format) { cells.push(""); }
        }
        else if ("time" in sample)
        {
          cells.push(sample.time);
          if (display?.format) { cells.push(label(display.value(sample.value))); }
          cells.push(label(display ? display.select(sample.value) : sample.value));
        }
        else { cells.push(sample[0], sample[1]); }
      }
      line(cells);
    }
  }
  return lines.join("\r\n");
}

export function phasorValues(run: AnalysisRun, session: ResultSession): string
{
  const diagram = run.phasorDiagram;
  if (!diagram) { throw new Error("No phasor page is active."); }
  const styles = session.getPhasor().styles;
  return ["Vector\tReal part\tImaginary part\tAmplitude\tPhase [°]\tUnit",
    ...diagram.vectors.map((v, i) => [label(styles[i]?.name ?? v.name), v.real, v.imaginary, v.amplitude, v.phase ?? "", label(v.unit)].join("\t")),
  ].join("\r\n");
}
