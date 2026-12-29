import type { AnalysisRun, AnalysisPlot, DigitalLane, ResultCell } from "../analysis";
import { label, phasorValues } from "./clipboardData";
import { digitalBus } from "./digitalBus";
import type { PlotState, ResultSession } from "./resultPlot";
import { amplitudeCaption, amplitudeTitle, curveAxes } from "./amplitude";

type ExportText = { target: "curve" | "diagram"; text: string };
const decimal = new Intl.NumberFormat().formatToParts(0.5).find(part => part.type === "decimal")?.value ?? ".";

function number(value: ResultCell)
{
  if (typeof value === "string") { return value; }
  // Keep the full sample precision, including small transition times.
  return Number.isFinite(value) ? String(value).replace(".", decimal) : "";
}

function digitalRows(lines: string[], lane: DigitalLane, display: ReturnType<typeof digitalBus>, end?: number)
{
  function row(time: number, value: string)
  {
    if (lane.members.length && value.length !== lane.members.length) { throw new Error("Missing digital bus states."); }
    lines.push([number(time), ...display.cells(value).map(label)].join("\t"));
  }
  // The table contains original transitions, including coincident events.
  // As Text from a diagram also writes both ends of each held interval.
  lane.events.forEach(({ time, value }, i) =>
  {
    if (end !== undefined && i) { row(time, lane.events[i - 1].value); }
    row(time, value);
  });
  const last = lane.events.at(-1);
  if (last && end !== undefined && end > last.time) { row(end, last.value); }
}

function sameGrid(a: AnalysisPlot["curves"][number], b: AnalysisPlot["curves"][number])
{
  return a.points.length === b.points.length && (a.amplitudePoints ?? a.points).every((point, row) =>
    point?.[0] === (b.amplitudePoints ?? b.points)[row]?.[0]);
}

/** Export plotted samples in diagram order, without interpolation, cursor
 * clipping, display precision, axis scaling or pagination. */
export function resultText(run: AnalysisRun, session: ResultSession, plot: AnalysisPlot | undefined,
  state: PlotState | null, table: boolean, tableIndex: number): ExportText
{
  if (run.phasorDiagram) { return { target: "diagram", text: phasorValues(run, session) + "\r\n" }; }
  const lines: string[] = [];
  function finish(selected = false): ExportText
  {
    if (lines.length < 2) { throw new Error("No values are available to export."); }
    return { target: selected ? "curve" : "diagram", text: lines.join("\r\n") + "\r\n" };
  }
  // Fourier plots contain only the displayed component. Their source table
  // retains the harmonic orders, frequencies and unrounded coefficients.
  if (!run.archive && (table || run.fourierSeries || run.domain === "point" || run.domain === "smith"))
  {
    lines.push(run.table.columns.map(label).join("\t"));
    for (const row of run.table.rows) { lines.push(row.map(number).join("\t")); }
    return finish();
  }
  if (!plot || !state) { throw new Error("No result diagram is active."); }
  const traces = plot.digital ?? plot.curves;
  const selected = table ? tableIndex : traces.findIndex((_, i) => state.selected.has(i));
  const indexes = selected < 0 ? [...traces.keys()] : [selected];
  if (!indexes.length || !traces[indexes[0]]) { throw new Error("The result has no matching curves."); }
  const name = (i: number) =>
  {
    const title = state.styles[i]?.title ?? traces[i].name;
    return label(plot.curves[i]?.amplitudePoints && curveAxes(state, i).y.scale === "decibels" ? amplitudeTitle(title, "decibels") : title);
  };
  const axis = state.axes.x.title || plot.xLabel || "X";
  const x = table ? label(plot.xLabel || "X") : (selected < 0 ? "*" : "") + label(axis.split(/[\[(]/, 1)[0].trim());
  if (run.noiseAnalysis?.diagram === "signalToNoise" && indexes.every(i => i + 1 < run.table.columns.length))
  {
    lines.push([x, ...indexes.map(name)].join("\t"));
    for (const row of run.table.rows) { lines.push([number(row[0]), ...indexes.map(i => number(row[i + 1]))].join("\t")); }
    return finish(selected >= 0);
  }
  if (plot.digital)
  {
    const end = table ? undefined : plot.xRange?.[1] ?? Math.max(...plot.digital.map(lane => lane.events.at(-1)?.time ?? 0));
    for (const i of indexes)
    {
      const lane = plot.digital[i];
      if (lines.length) { lines.push(""); }
      const display = digitalBus(lane, state, i);
      lines.push([x, ...display.columns.length ? display.columns.map(label) : [name(i)]].join("\t"));
      digitalRows(lines, lane, display, end);
    }
    return finish(selected >= 0);
  }
  // Adjacent curves sharing their X grid form one block. Separate grids retain
  // their own X values and missing samples, even if the row counts happen to match.
  const groups: number[][] = [];
  for (const index of indexes)
  {
    const last = groups.at(-1);
    if (last && sameGrid(plot.curves[last[0]], plot.curves[index])) { last.push(index); }
    else { groups.push([index]); }
  }
  for (const group of groups)
  {
    if (lines.length) { lines.push(""); }
    const caption = amplitudeCaption(plot, state, group[0]);
    const columns = table ? [caption ? label(caption) : name(group[0])] : group.map(name);
    lines.push([x, ...columns].join("\t"));
    plot.curves[group[0]].points.forEach((point, row) =>
    {
      const frequency = point?.[0] ?? plot.curves[group[0]].amplitudePoints?.[row]?.[0];
      lines.push([number(frequency ?? NaN), ...group.map(i => number(plot.curves[i].points[row]?.[1] ?? NaN))].join("\t"));
    });
  }
  return finish(selected >= 0);
}
