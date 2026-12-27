import { createRoot } from "react-dom/client";
import { initialResultText } from "../analysis-results/resultText";
import { copyEquationDrawing, exportEquationDrawing, prepareResultText } from "../bridge";
import { EquationDrawing } from "../formatted-text/EquationDrawing";
import type { EquationLayout, EquationText } from "../formatted-text/types";
import { annotationScale, colorInput, styledEquation, textFont } from "../insert-text/appearance";
import { svgClipboardImage, svgNamespace } from "../svgClipboard";
import type { TextProperties } from "../types";

export const pictureFormats = [
  ["bmp", "EEBMPMnu", "Bitmap…"], ["jpg", "EEJPEGMnu", "JPEG…"],
  ["emf", "EEWMFMnu", "Windows Metafile…"], ["svg", "EESVGMnu", "Scalable Vector Graphics…"],
] as const;
export type EquationFormat = typeof pictureFormats[number][0];

const blank: EquationText = {
  lines: [], lineHeight: 1, exponentSize: 0.7, exponentOverlap: 0.1, indexSize: 0.7,
  indexOverlap: 0.1, fractionDistance: 0.2, specialOverlap: 0.1,
};

function penWidth(properties?: TextProperties) { return (properties?.fontSize ?? 10) < 14 ? 1 : 2; }

function editable(layout: EquationLayout, svg: SVGSVGElement, properties?: TextProperties)
{
  const scale = annotationScale(properties);
  const px = (value: number) => Math.round(value * scale);
  const nodes = svg.querySelectorAll("text");
  if (nodes.length !== layout.runs.length) { throw new Error("Equation layout changed. Export again."); }
  // Send geometry and literal text only. In particular a link's destination,
  // the WebView's stylesheet and the installed font are never included.
  const data = {
    width: Math.ceil(layout.width * scale), height: Math.ceil(layout.height * scale),
    rgb: parseInt(colorInput(properties?.fontColor ?? 0).slice(1), 16), style: properties?.fontStyle ?? 0,
    runs: layout.runs.map((run, i) => ({
      x: px(run.x), y: px(nodes[i].y.baseVal.getItem(0).value), size: Math.max(1, px(11 * (run.scale ?? 1))),
      text: run.text, symbol: run.font === "Symbol", underline: !!run.underlined,
    })),
    bars: layout.bars.map(bar => ({ x: px(bar.x), y: px(bar.y), width: px(bar.width), weight: penWidth(properties) })),
  };
  return new TextEncoder().encode(JSON.stringify(data));
}

/** Render the complete memo independently of the visible tab, selection and viewport. */
async function render(format: EquationFormat, content: EquationText, properties?: TextProperties)
{
  const container = document.createElement("div");
  container.style.cssText = "position:fixed;left:-100000px;top:0;pointer-events:none;opacity:0";
  container.inert = true;
  document.body.append(container);
  const root = createRoot(container);
  let timeout: number | undefined;
  try
  {
    const { layout, lineHeight } = await new Promise<{layout: EquationLayout; lineHeight: number}>((resolve, reject) =>
    {
      timeout = window.setTimeout(() => reject(new Error("Cannot measure the equation for export.")), 15000);
      root.render(<svg><EquationDrawing content={styledEquation(content, properties)} font={textFont(properties)}
        onLayout={(layout, lineHeight) =>
        {
          if (layout && lineHeight) { resolve({ layout, lineHeight }); }
          else { reject(new Error(container.querySelector("[data-equation-error]")?.textContent || "Cannot render equation.")); }
        }} /></svg>);
    });
    const drawing = container.querySelector("svg")!.cloneNode(true) as SVGSVGElement;
    if (format === "svg") { return editable(layout, drawing, properties); }
    const scale = annotationScale(properties);
    const margin = Math.ceil(lineHeight * scale);
    const width = Math.ceil(layout.width * scale) + 2 * margin;
    const height = Math.ceil(layout.height * scale) + 3 * margin;
    const group = drawing.querySelector("g")!;
    group.setAttribute("transform", `translate(${margin} ${margin}) scale(${scale})`);
    group.style.color = textFont(properties)?.color ?? "black";
    group.querySelectorAll("line[data-annotation-hit]").forEach(node => node.remove());
    group.querySelectorAll("line").forEach(line => line.setAttribute("stroke-width", String(penWidth(properties) / scale)));
    // Ensure an empty equation also yields a valid, margin-only metafile.
    const paper = document.createElementNS(svgNamespace, "rect");
    paper.setAttribute("width", String(width));
    paper.setAttribute("height", String(height));
    paper.setAttribute("fill", "white");
    drawing.prepend(paper);
    return await svgClipboardImage(drawing, () => ({ x: 0, y: 0, width, height }), "picture");
  }
  finally { window.clearTimeout(timeout); root.unmount(); container.remove(); }
}

export async function exportDrawing(format: EquationFormat, source: string, properties?: TextProperties)
{
  const content = source ? await prepareResultText({ ...initialResultText, format: "Tina", body: source }) : blank;
  const bytes = await render(format, content, properties);
  const frame = new Uint8Array(3 + bytes.length);
  frame.set(new TextEncoder().encode(format));
  frame.set(bytes, 3);
  return exportEquationDrawing(frame);
}

export async function nativeCopy(frame: Uint8Array, text: string, source: string, properties?: TextProperties)
{
  const metadata = new TextEncoder().encode(JSON.stringify({ text, source, properties }));
  const payload = new Uint8Array(4 + metadata.length + frame.length);
  new DataView(payload.buffer).setUint32(0, metadata.length, true);
  payload.set(metadata, 4);
  payload.set(frame, 4 + metadata.length);
  return copyEquationDrawing(payload);
}
