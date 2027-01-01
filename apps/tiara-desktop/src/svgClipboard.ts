import { symbolFontImageCss } from "./formatted-text/font-runtime";
import { clipboard_svg_image } from "./wasm.ts";

export const svgNamespace = "http://www.w3.org/2000/svg";

export function svgClipboardImage(
  copy: SVGSVGElement,
  measure: () => Pick<DOMRect, "x" | "y" | "width" | "height">,
  target: "clipboard" | "picture" = "clipboard",
): Promise<Uint8Array> {
  return clipboard_svg_image(copy, measure, target === "picture", symbolFontImageCss);
}
