import type { ReactNode } from "react";
import { flushSync } from "react-dom";
import { createRoot } from "react-dom/client";
import type { AnalysisPlot } from "../analysis";
import { svgClipboardImage, svgNamespace } from "../svgClipboard";
import { digitalDomain } from "./axes";
import { coordinateGroups, sharedRanges } from "./coordinateGroups";
import { bindingColor } from "./plotBindings";
import { DigitalResults } from "./DigitalResults";
import { curveStyle, dashes } from "./presentation";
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

const width = 880;
const plotHeight = 400;
const digitalTop = 14;
const laneHeight = 42;
const plotGap = 16;
const settleLimit = 5000;
const paint = [
  "color", "fill", "fill-opacity", "fill-rule", "stroke", "stroke-width", "stroke-dasharray", "stroke-dashoffset",
  "stroke-linecap", "stroke-linejoin", "stroke-miterlimit", "stroke-opacity", "opacity", "display", "visibility",
  "font-family", "font-size", "font-style", "font-weight", "text-decoration", "text-anchor", "dominant-baseline",
  "white-space", "vector-effect",
];
// Interaction state is not part of the copied picture.
const decorations = [
  ".result-playback-position", ".result-zoom-box", ".result-selection",
  ".phasor-hit-target", ".phasor-drawing-hit", ".phasor-drawing-preview", ".phasor-drawing-target", ".curve-drawing-interactions",
  "[data-result-text-preview]", "[data-result-text-placement]", ".result-text-overlay", "[data-equation-link]",
  "rect[data-annotation-hit]", "line[data-annotation-hit][stroke=\"transparent\"]", "title",
].join(", ");
const affordances = decorations + ", .result-cursor, .digital-cursor";
let copies = 0;

interface Block
{
  heading?: string;
  height: number;
  /** Drawn at the block origin after the main drawing, for digital text. */
  overlay?: number;
}
interface Diagram
{
  title: string;
  legend: { style: CurveStyle; color: string }[];
  blocks: Block[];
}

const ignore = () => undefined;

function svgElement<K extends keyof SVGElementTagNameMap>(name: K, attributes: Record<string, string | number>): SVGElementTagNameMap[K]
{
  const element = document.createElementNS(svgNamespace, name);
  for (const [key, value] of Object.entries(attributes)) { element.setAttribute(key, String(value)); }
  return element;
}

/** Wait for fonts and formatted text, bounded so a broken font cannot hang the copy. */
async function settle(host: HTMLElement)
{
  const deadline = performance.now() + settleLimit;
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

/** Copy the drawing with resolved paint so it no longer depends on page CSS. */
function detach(source: SVGSVGElement, prefix: string, omit = affordances): SVGSVGElement
{
  const copy = source.cloneNode(true) as SVGSVGElement;
  const originals = [source, ...source.querySelectorAll<SVGElement>("*")];
  const clones = [copy, ...copy.querySelectorAll<SVGElement>("*")];
  originals.forEach((original, index) =>
  {
    const style = getComputedStyle(original);
    const values = paint.map((property) => style.getPropertyValue(property));
    paint.forEach((property, at) => { if (values[at]) { clones[index].style.setProperty(property, values[at]); } });
  });
  for (const element of copy.querySelectorAll(omit)) { element.remove(); }
  // React ids repeat between copies and contain colons. Give each one a fresh name.
  const names = new Map<string, string>();
  for (const element of [copy, ...copy.querySelectorAll("[id]")])
  {
    const id = element.getAttribute("id");
    if (id) { const name = `${prefix}-${names.size}`; names.set(id, name); element.setAttribute("id", name); }
  }
  for (const element of [copy, ...copy.querySelectorAll("*")])
  {
    for (const { name, value } of [...element.attributes])
    {
      if (name === "class" || name === "tabindex" || name === "role" || name.startsWith("aria-") || name.startsWith("data-"))
      {
        element.removeAttribute(name);
        continue;
      }
      if (value.includes("url("))
      {
        element.setAttribute(name, value.replace(/url\(\s*(["']?)#([^"')]+)\1\s*\)/g, (whole, _quote: string, id: string) =>
        {
          const target = names.get(id);
          return target ? `url(#${target})` : whole;
        }));
      }
      else if ((name === "href" || name === "xlink:href") && value.startsWith("#") && names.has(value.slice(1)))
      {
        element.setAttribute(name, `#${names.get(value.slice(1))}`);
      }
    }
  }
  return copy;
}

/** Preserve every visible row of the active diagram, including scrolled rows,
 * cursors and annotations. Resolve paint on a light copy without changing the
 * live diagram or rerendering sampled curves on a different grid. */
export function resultPicture(dialog: HTMLDialogElement): Promise<Uint8Array>
{
  const sources = [...dialog.querySelectorAll<SVGSVGElement>(".results-window-content svg[data-result-canvas]")];
  if (!sources.length) { throw new Error("No visible diagram is available to export."); }
  const rectangles = sources.map(source => source.getBoundingClientRect());
  const headings = sources.map(source => source.closest("[data-curve-row]")?.querySelector("h3"));
  const left = Math.min(...rectangles.map(rect => rect.left));
  const top = Math.min(...rectangles.map((rect, i) => headings[i]?.getBoundingClientRect().top ?? rect.top));
  const width = Math.max(...rectangles.map(rect => rect.right)) - left;
  const height = Math.max(...rectangles.map(rect => rect.bottom)) - top;
  const composed = svgElement("svg", { xmlns: svgNamespace });
  const paper = document.createElement("div");
  paper.className = "workbench";
  paper.dataset.theme = "light";
  paper.style.cssText = "position:fixed;left:-10000px;top:0;pointer-events:none";
  paper.inert = true;
  document.body.append(paper);
  try
  {
    sources.forEach((source, i) =>
    {
      if (source.querySelector('[data-equation-text][visibility="hidden"], [data-equation-error]'))
      {
        throw new Error("Wait for the diagram text to finish formatting, then export again.");
      }
      const rect = rectangles[i];
      const heading = headings[i];
      if (heading)
      {
        const bounds = heading.getBoundingClientRect();
        const title = svgElement("text", { x: bounds.left - left, y: bounds.top - top + 12 });
        title.style.cssText = "font-size:12px;font-weight:bold;fill:#000";
        title.textContent = heading.textContent;
        composed.append(title);
      }
      const clone = source.cloneNode(true) as SVGSVGElement;
      const host = document.createElement("div");
      host.className = source.parentElement?.className ?? "";
      paper.append(host);
      host.append(clone);
      const copy = detach(clone, "tiara-export-" + i, decorations);
      copy.setAttribute("x", String(rect.left - left));
      copy.setAttribute("y", String(rect.top - top));
      copy.setAttribute("width", String(rect.width));
      copy.setAttribute("height", String(rect.height));
      composed.append(copy);
      host.remove();
    });
  }
  finally { paper.remove(); }
  return svgClipboardImage(composed, () => ({ x: 0, y: 0, width, height }), "picture");
}

function prepare(item: ClipboardPlot, peers: ClipboardPlot[], palette: (index: number) => string): { diagram: Diagram; drawings: ReactNode[] } | null
{
  const { plot, state } = item;
  const traces = plot.digital ?? plot.curves;
  const chosen = [...new Set(item.indexes)].filter((index) => Number.isInteger(index) && index >= 0 && index < traces.length).sort((a, b) => a - b);
  if (!chosen.length) { return null; }
  const drawings: ReactNode[] = [];
  const blocks: Block[] = [];
  const annotations = item.annotations ?? [];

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
    const height = digitalTop + chosen.length * laneHeight + 44;
    const original = digitalTop + lanes.length * laneHeight + 44;
    drawings.push(<DigitalResults plot={subset} mode="Curves" state={view} />);
    if (annotations.length)
    {
      drawings.push(<div className="digital-results"><svg viewBox={`0 0 ${width} ${original}`}>
        <ResultTextLayer annotations={annotations} width={width} height={original} />
      </svg></div>);
    }
    blocks.push({ height: annotations.length ? Math.max(height, original) : height, overlay: annotations.length ? original : undefined });
    return { diagram: { title: plot.title, legend: [], blocks }, drawings };
  }

  const base: PlotState = { ...state, drawings: undefined, visible: new Set(chosen), selected: new Set(), a: null, b: null };
  const styleOf = (index: number) => state.styles[index] ?? curveStyle(plot.curves[index].name, state.birthWidth);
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
  const groups = item.groups && item.groups.length > 1 ? item.groups : undefined;
  if (!groups)
  {
    drawings.push(canvas(base, annotations));
    blocks.push({ height: plotHeight });
  }
  else
  {
    const placed = new Set<number>();
    groups.forEach((members, row) =>
    {
      const shown = members.filter((index) => chosen.includes(index));
      for (const index of members) { placed.add(index); }
      if (!shown.length) { return; }
      drawings.push(canvas(curveRow(base, members, row), annotations.filter((text) => (text.row ?? 0) === row), row));
      blocks.push({ heading: shown.map((index) => styleOf(index).title).join(", "), height: plotHeight });
    });
    // A selected trace outside the layout keeps the diagram's shared axes.
    const rest = chosen.filter((index) => !placed.has(index));
    if (rest.length)
    {
      drawings.push(canvas({ ...base, visible: new Set(rest) }, [], groups.length));
      blocks.push({ heading: rest.map((index) => styleOf(index).title).join(", "), height: plotHeight });
    }
  }
  return { diagram: { title: plot.title, legend, blocks }, drawings };
}

function textWidth(text: SVGTextElement, fallback: number)
{
  try
  {
    const length = text.getComputedTextLength();
    return Number.isFinite(length) && length > 0 ? length : fallback;
  }
  catch { return fallback; }
}

function drawLegend(target: SVGGElement, legend: Diagram["legend"], top: number): number
{
  const lineHeight = 16;
  let x = 8; let y = top;
  for (const { style, color } of legend)
  {
    const entry = svgElement("g", {});
    entry.style.color = color;
    target.append(entry);
    const name = svgElement("text", { "font-size": 11, fill: "currentColor", "dominant-baseline": "middle" });
    name.style.fontSize = "11px";
    name.textContent = style.title;
    entry.append(name);
    const sample = style.lineStyle === "clear" ? 0 : 18;
    const span = sample + (sample ? 4 : 0) + textWidth(name, style.title.length * 6.5);
    if (x > 8 && x + span > width - 8) { x = 8; y += lineHeight; }
    if (sample)
    {
      const line = svgElement("line", { x1: x, x2: x + sample, y1: y + lineHeight / 2, y2: y + lineHeight / 2, stroke: "currentColor",
        "stroke-width": style.lineWidth || 1 });
      const dash = dashes[style.lineStyle];
      if (dash) { line.setAttribute("stroke-dasharray", dash); }
      if (style.lineWidth === 0) { line.setAttribute("vector-effect", "non-scaling-stroke"); }
      entry.prepend(line);
    }
    name.setAttribute("x", String(x + sample + (sample ? 4 : 0)));
    name.setAttribute("y", String(y + lineHeight / 2));
    x += span + 14;
  }
  return legend.length ? y + lineHeight - top + 4 : 0;
}

/**
 * Draw the chosen traces of one or more diagrams, top to bottom, as one
 * self-contained SVG and return the native clipboard image frame.
 */
export async function clipboardArtwork(plots: ClipboardPlot[]): Promise<Uint8Array>
{
  const paper = document.createElement("div");
  paper.className = "workbench";
  paper.dataset.theme = "light";
  paper.style.cssText = `position:fixed;left:-10000px;top:0;width:${width}px;pointer-events:none;background:#fff`;
  paper.inert = true;
  paper.setAttribute("aria-hidden", "true");
  document.body.append(paper);
  const host = document.createElement("div");
  paper.append(host);
  const root = createRoot(host);
  let artwork: SVGSVGElement | undefined;
  let total = 0;
  try
  {
    const colors = new Map<number, string>();
    const palette = (index: number) =>
    {
      const slot = index % 8;
      let color = colors.get(slot);
      if (color === undefined)
      {
        const probe = document.createElement("span");
        probe.className = `color-${slot}`;
        paper.append(probe);
        color = getComputedStyle(probe).color;
        probe.remove();
        colors.set(slot, color);
      }
      return color;
    };
    const prepared = coordinateGroups(plots.map(item => item.plot))
      .map(([first, ...rest]) => prepare(plots[first], rest.map(index => plots[index]), palette))
      .filter(item => item !== null);
    if (!prepared.length) { throw new Error("Select at least one curve to copy."); }
    flushSync(() =>
    {
      root.render(<>{prepared.flatMap(({ drawings }, plot) => drawings.map((drawing, at) =>
        <div key={`${plot}-${at}`} data-clipboard-drawing={`${plot}-${at}`} style={{ width }}>{drawing}</div>))}</>);
    });
    await settle(host);

    const prefix = `tiara-copy-${Date.now().toString(36)}-${copies++}`;
    const composed = document.createElementNS(svgNamespace, "svg");
    composed.setAttribute("xmlns", svgNamespace);
    paper.append(composed);
    let y = 0; let drawn = 0;
    prepared.forEach(({ diagram, drawings }, plot) =>
    {
      const sources = drawings.map((_, at) => host.querySelector<SVGSVGElement>(`[data-clipboard-drawing="${plot}-${at}"] svg`));
      // Rows without plottable values render a message, not a drawing.
      let next = 0;
      const placed: { block: Block; drawing: SVGSVGElement; overlay?: SVGSVGElement }[] = [];
      for (const block of diagram.blocks)
      {
        const drawing = sources[next++];
        const overlay = block.overlay === undefined ? undefined : sources[next++] ?? undefined;
        if (drawing) { placed.push({ block, drawing, overlay }); }
      }
      if (!placed.length) { return; }
      if (drawn++) { y += plotGap; }
      const group = svgElement("g", {});
      composed.append(group);
      const title = svgElement("text", { x: 8, y: y + 14 });
      title.style.cssText = "font-size:14px;font-weight:bold;fill:var(--text, #000)";
      title.textContent = diagram.title;
      group.append(title);
      y += 22;
      y += drawLegend(group, diagram.legend, y);
      placed.forEach(({ block, drawing, overlay }, at) =>
      {
        if (block.heading)
        {
          const heading = svgElement("text", { x: 12, y: y + 13 });
          heading.style.cssText = "font-size:12px;font-weight:bold;fill:var(--text, #000)";
          heading.textContent = block.heading;
          group.append(heading);
          y += 18;
        }
        for (const [source, height] of [[drawing, drawing.viewBox.baseVal.height], [overlay, block.overlay ?? 0]] as const)
        {
          if (!source) { continue; }
          const copy = detach(source, `${prefix}-${plot}-${at}-${source === drawing ? "d" : "t"}`);
          const box = source.viewBox.baseVal;
          copy.setAttribute("x", "0"); copy.setAttribute("y", String(y));
          copy.setAttribute("width", String(width));
          copy.setAttribute("height", String(height || block.height));
          copy.setAttribute("viewBox", [box.x, box.y, box.width || width, box.height || height || block.height].join(" "));
          copy.setAttribute("overflow", "hidden");
          copy.style.overflow = "hidden";
          group.append(copy);
        }
        y += Math.max(block.height, drawing.viewBox.baseVal.height);
      });
    });
    if (!drawn) { throw new Error("The selected curves have no values to draw."); }
    total = y;
    composed.remove();
    artwork = composed;
  }
  finally
  {
    root.unmount();
    paper.remove();
  }
  if (!artwork) { throw new Error("The clipboard drawing could not be composed."); }
  return svgClipboardImage(artwork, () => ({ x: 0, y: 0, width, height: total }));
}
