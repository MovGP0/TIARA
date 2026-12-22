import { svgClipboardImage } from "../svgClipboard";

const decorations = ".phasor-hit-target, .phasor-drawing-hit, .phasor-drawing-preview, .phasor-drawing-target, [data-result-text-preview], [data-result-text-placement]";

export async function phasorClipboardImage(source: SVGSVGElement): Promise<Uint8Array>
{
  if (source.querySelector('.result-text-object [data-equation-text][visibility="hidden"], .result-text-static [data-equation-text][visibility="hidden"]'))
  {
    throw new Error("Wait for the diagram text to finish formatting, then copy again.");
  }
  const copy = source.cloneNode(true) as SVGSVGElement;
  for (const element of copy.querySelectorAll(decorations)) { element.remove(); }
  return svgClipboardImage(copy, () => source.viewBox.baseVal);
}
