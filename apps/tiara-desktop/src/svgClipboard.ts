import { symbolFontImageCss } from "./formatted-text/font-runtime";

export const svgNamespace = "http://www.w3.org/2000/svg";
const paint = [
  "color", "fill", "fill-opacity", "stroke", "stroke-width", "stroke-dasharray", "stroke-dashoffset",
  "stroke-linecap", "stroke-linejoin", "stroke-opacity", "opacity", "display", "visibility",
  "font-family", "font-size", "font-style", "font-weight", "text-decoration", "white-space",
];

/** Render an isolated, self-contained drawing to the native clipboard image frame. */
export async function svgClipboardImage(
  copy: SVGSVGElement,
  measure: () => Pick<DOMRect, "x" | "y" | "width" | "height">,
  target: "clipboard" | "picture" = "clipboard",
): Promise<Uint8Array>
{
  const paper = document.createElement("div");
  paper.className = "workbench";
  paper.dataset.theme = "light";
  paper.style.cssText = "position:fixed;left:-10000px;top:0;pointer-events:none";
  paper.inert = true;
  paper.append(copy);
  document.body.append(paper);
  let usesSymbolFont = false;
  let bounds;
  try
  {
    bounds = measure();
    for (const element of copy.querySelectorAll<SVGElement>("g, text, tspan, line, circle, path, rect, polyline, polygon, ellipse, image"))
    {
      const style = getComputedStyle(element);
      const values = paint.map((property) => style.getPropertyValue(property));
      paint.forEach((property, index) => element.style.setProperty(property, values[index]));
      usesSymbolFont ||= ["text", "tspan"].includes(element.localName) && style.fontFamily.includes("TIARA Symbol");
    }
  }
  finally { paper.remove(); }

  const { x, y, width, height } = bounds;
  const margin = target === "picture" ? 0 : 10;
  const across = width + 2 * margin, down = height + 2 * margin;
  if (![x, y, across, down].every(Number.isFinite) || across <= 0 || down <= 0)
  {
    throw new Error("The clipboard drawing bounds are invalid.");
  }
  // Clipboard clients expect a double-resolution bitmap. File export preserves
  // the diagram rectangle, without clipboard margins or downsampling.
  const scale = target === "picture" ? 1 : Math.min(1, 1024 / Math.max(across, down));
  const vectorWidth = Math.max(1, Math.round(across * scale));
  const vectorHeight = Math.max(1, Math.round(down * scale));
  const pixelWidth = target === "picture" ? vectorWidth : vectorWidth * 2;
  const pixelHeight = target === "picture" ? vectorHeight : vectorHeight * 2;
  if (pixelWidth > 16384 || pixelHeight > 16384 || pixelWidth * pixelHeight > 15 * 1024 * 1024)
  {
    throw new Error("The diagram is too large to export at its displayed size.");
  }
  copy.removeAttribute("class");
  copy.setAttribute("viewBox", [x - margin, y - margin, across, down].join(" "));
  copy.setAttribute("width", String(vectorWidth));
  copy.setAttribute("height", String(vectorHeight));
  const serializer = new XMLSerializer();
  const encoded = new TextEncoder().encode(serializer.serializeToString(copy));
  // Embedded pictures are present in the RGBA image. A partial metafile would
  // take precedence over that complete image in clipboard clients.
  const artwork = copy.querySelector("image") || encoded.length > 4 * 1024 * 1024 ? new Uint8Array() : encoded;
  if (usesSymbolFont)
  {
    const style = document.createElementNS(svgNamespace, "style");
    style.textContent = await symbolFontImageCss();
    copy.prepend(style);
  }
  copy.setAttribute("width", String(pixelWidth));
  copy.setAttribute("height", String(pixelHeight));
  const image = new Image();
  image.src = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(serializer.serializeToString(copy))}`;
  await image.decode();
  const canvas = document.createElement("canvas");
  canvas.width = pixelWidth;
  canvas.height = pixelHeight;
  const context = canvas.getContext("2d", { alpha: false });
  if (!context) { throw new Error("The clipboard image could not be created."); }
  context.fillStyle = "#fff";
  context.fillRect(0, 0, canvas.width, canvas.height);
  context.drawImage(image, 0, 0, canvas.width, canvas.height);
  const { data } = context.getImageData(0, 0, canvas.width, canvas.height);
  const frame = new Uint8Array(8 + data.length + artwork.length);
  const dimensions = new DataView(frame.buffer);
  dimensions.setUint32(0, pixelWidth, true);
  dimensions.setUint32(4, pixelHeight, true);
  frame.set(data, 8);
  frame.set(artwork, 8 + data.length);
  return frame;
}
