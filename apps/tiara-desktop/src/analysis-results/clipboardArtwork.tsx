import type { ReactNode } from "react";
import { flushSync } from "react-dom";
import { createRoot } from "react-dom/client";
import type { AnalysisPlot } from "../analysis";
import { ClipboardPaper, clipboard_layout, result_picture } from "../wasm.ts";
import { svgClipboardImage } from "../svgClipboard";
import { digitalDomain } from "./axes";
import { coordinateGroups, sharedRanges } from "./coordinateGroups";
import { bindingColor } from "./plotBindings";
import { DigitalResults } from "./DigitalResults";
import { curveStyle } from "./presentation";
import type { CurveStyle } from "./presentation";
import { ResultCanvas } from "./ResultCanvas";
import { curveRow } from "./resultPlot";
import type { PlotState } from "./resultPlot";
import { ResultTextLayer } from "./ResultTextLayer";
import type { ResultTextAnnotation } from "./resultText";

/** One complete diagram and the trace indexes chosen for the clipboard. */
export interface ClipboardPlot
{
  plot: AnalysisPlot;
  state: PlotState;
  /** Curve or lane indexes to draw. Hidden indexes are drawn as well. */
  indexes: number[];
  /** The diagram's row layout, as the results window shows it. */
  groups?: number[][];
  /** Text objects, for Copy all only. */
  annotations?: readonly ResultTextAnnotation[];
}

interface Block {
  height: number;
  overlay: number | null;
  heading: string | null;
  row: number;
  members: number[] | null;
  rest: number[] | null;
}

interface LayoutResponse { width: number; chosen: number[]; blocks: Block[] }
interface Diagram
{
  title: string;
  legend: { style: CurveStyle; color: string }[];
  blocks: Block[];
}

const ignore = () => undefined;

/** Wait for fonts and formatted text, bounded so a broken font cannot hang the copy. */
async function settle(host: HTMLElement)
{
  const deadline = performance.now() + 5000;
  let stable = 0;
  while (stable < 2)
  {
    await new Promise((resolve) => { setTimeout(resolve, 16); });
    const pending = document.fonts.status === "loading" || host.querySelector('[data-equation-text][visibility="hidden"]') !== null;
    stable = pending ? 0 : stable + 1;
    const error = host.querySelector("[data-equation-error]")?.getAttribute("data-equation-error");
    if (error) { throw new Error(error); }
    if (performance.now() > deadline)
    {
      throw new Error("Wait for the diagram text to finish formatting, then copy again.");
    }
  }
}

function frame(svg: SVGSVGElement, target: "clipboard" | "picture") {
  return svgClipboardImage(svg, () => ({
    x: 0, y: 0, width: Number(svg.getAttribute("width")), height: Number(svg.getAttribute("height")),
  }), target);
}

export function resultPicture(dialog: HTMLDialogElement): Promise<Uint8Array> {
  return frame(result_picture(dialog), "picture");
}

function prepare(item: ClipboardPlot, peers: ClipboardPlot[], palette: (index: number) => string): { diagram: Diagram; drawings: ReactNode[]; width: number } | null
{
  const { plot, state } = item;
  const traces = plot.digital ?? plot.curves;
  const annotations = item.annotations ?? [];
  const { chosen, blocks, width }: LayoutResponse = JSON.parse(clipboard_layout(JSON.stringify({
    indexes: item.indexes, groups: item.groups, digital: !!plot.digital, annotated: !!annotations.length,
    titles: traces.map((trace, index) => state.styles[index]?.title ?? trace.name),
  })));
  if (!chosen.length) { return null; }
  const drawings: ReactNode[] = [];
  if (plot.digital)
  {
    const lanes = plot.digital;
    const axis = state.axes.x;
    // Keep the screen's time span even though fewer lanes are drawn.
    const [lower, upper] = digitalDomain(plot, axis, state.adjust[0]);
    const styles: Record<number, CurveStyle> = {};
    chosen.forEach((index, at) =>
    {
      const style = state.styles[index] ?? curveStyle(lanes[index].name, state.birthWidth, lanes[index].pen);
      styles[at] = { ...style, color: style.color ?? palette(index) };
    });
    const subset: AnalysisPlot = { ...plot, digital: chosen.map((index) => lanes[index]) };
    const view: PlotState = { ...state, styles, visible: new Set(chosen.map((_, at) => at)), selected: new Set(), a: null, b: null,
      axes: { ...state.axes, x: { ...axis, manualScale: true, lower, upper } } };
    const original = blocks[0].overlay;
    drawings.push(<DigitalResults plot={subset} mode="Curves" state={view} />);
    if (original !== null)
    {
      drawings.push(<div className="digital-results"><svg viewBox={`0 0 ${width} ${original}`}>
        <ResultTextLayer annotations={annotations} width={width} height={original} />
      </svg></div>);
    }
    return { diagram: { title: plot.title, legend: [], blocks }, drawings, width };
  }

  const base: PlotState = { ...state, drawings: undefined, visible: new Set(chosen), selected: new Set(), a: null, b: null };
  const bindings = sharedRanges([{ plot, state: base, index: 0 }, ...peers.map((peer, i) => ({
    plot: peer.plot, index: i + 1, annotations: peer.annotations,
    state: { ...peer.state, drawings: undefined, visible: new Set(peer.indexes), selected: new Set<number>(), a: null, b: null },
  }))]);
  const legend = bindings.flatMap(binding => [...binding.state.visible].map(index =>
  {
    const style = binding.state.styles[index] ?? curveStyle(binding.plot.curves[index].name, binding.state.birthWidth);
    return { style, color: style.color ?? palette(bindingColor(binding.index, index, bindings)) };
  }));
  const canvas = (view: PlotState, text: readonly ResultTextAnnotation[], row = 0) => <ResultCanvas plot={plot} row={row} state={peers.length ? bindings[0].state : view} tool="select"
    bindingIndex={0} overlays={bindings.slice(1)}
    axes={state.showAxes} grid={state.showGrid} onPick={ignore} onZoom={ignore} onCancelZoom={ignore} onProperties={ignore}
    onAxisProperties={ignore} onRow={ignore} text={text.length ? { annotations: text } : undefined} />;
  for (const { row, members, rest } of blocks) {
    if (members) {
      drawings.push(canvas(curveRow(base, members, row), annotations.filter(text => (text.row ?? 0) === row), row));
    } else if (rest) {
      drawings.push(canvas({ ...base, visible: new Set(rest) }, [], row));
    } else {
      drawings.push(canvas(base, annotations));
    }
  }
  return { diagram: { title: plot.title, legend, blocks }, drawings, width };
}

export async function clipboardArtwork(plots: ClipboardPlot[]): Promise<Uint8Array> {
  const paper = new ClipboardPaper();
  const host = paper.host();
  const root = createRoot(host);
  let artwork: SVGSVGElement;
  try {
    const palette = (index: number) => paper.color(index);
    const prepared = coordinateGroups(plots.map(item => item.plot))
      .map(([first, ...rest]) => prepare(plots[first], rest.map(index => plots[index]), palette))
      .filter(item => item !== null);
    if (!prepared.length) { throw new Error("Select at least one curve to copy."); }
    flushSync(() =>
    {
      root.render(<>{prepared.flatMap(({ drawings, width }, plot) => drawings.map((drawing, at) =>
        <div key={`${plot}-${at}`} data-clipboard-drawing={`${plot}-${at}`} style={{ width }}>{drawing}</div>))}</>);
    });
    await settle(host);

    artwork = paper.compose(JSON.stringify(prepared.map(({ diagram }) => diagram)));
  } finally {
    try { root.unmount(); } finally { paper.free(); }
  }
  return frame(artwork, "clipboard");
}
