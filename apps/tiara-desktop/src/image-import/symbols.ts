import { detect_image_symbols } from "../wasm.ts";
import type { Detection, Raster } from "./types.ts";

/** Recognize axis-aligned schematic bodies without erasing any of the input. */
export function detectSymbols({ width, height, stroke, ink }: Raster): Detection[] {
  return JSON.parse(detect_image_symbols(
    width,
    height,
    stroke,
    ink,
  ));
}
