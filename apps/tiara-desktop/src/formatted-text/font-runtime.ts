import { invoke, isTauri } from "@tauri-apps/api/core";
import { SymbolFontManager } from "./symbol-font";
import { equationProbes } from "./probes";
import type { EquationText } from "./types";
import type { LoadedSymbolFont, SymbolFontResource } from "./symbol-font";

let symbolBytes: Uint8Array<ArrayBuffer> | undefined;
const symbols = new SymbolFontManager({
  read: async () =>
  {
    if (!isTauri())
    {
      throw new Error("The installed Symbol font requires the desktop application.");
    }
    return invoke<SymbolFontResource>("symbol_font_resource");
  },
  load: async (family, bytes) =>
  {
    const data = new Uint8Array(bytes);
    const face = new FontFace(family, data.buffer);
    await face.load();
    if (face.status !== "loaded")
    {
      throw new Error("The installed Symbol font could not be loaded.");
    }
    document.fonts.add(face);
    symbolBytes = data;
  },
});

/** SVG images cannot see the document's loaded faces. Supply this face for rasterizing only. */
export async function symbolFontImageCss(): Promise<string>
{
  await symbols.load();
  if (!symbolBytes) { throw new Error("The Symbol font could not be prepared for the diagram image."); }
  const font = new Blob([symbolBytes], { type: "font/ttf" });
  const reader = new FileReader();
  const url = await new Promise<string>((resolve, reject) =>
  {
    reader.onload = () => resolve(String(reader.result));
    reader.onerror = () => reject(new Error("The Symbol font could not be prepared for the diagram image."));
    reader.readAsDataURL(font);
  });
  return `@font-face { font-family: "TIARA Symbol"; src: url("${url}"); }`;
}

/** No font API runs until a Symbol scope needs it. */
export async function ensureEquationFonts(content: EquationText): Promise<LoadedSymbolFont | undefined>
{
  const probes = equationProbes(content).filter((probe) => probe.font === "Symbol");
  if (!probes.length)
  {
    return undefined;
  }
  const face = await symbols.load();
  for (const probe of probes)
  {
    face.encode(probe.text);
  }
  return face;
}
