import { detect_image_wires } from "../wasm.ts";
import type { Detection, Raster, Wire } from "./types.ts";

export function detectWires({ width, height, ink, stroke }: Raster, symbols: Detection[]): Wire[] {
  return JSON.parse(detect_image_wires(width, height, stroke, ink, JSON.stringify(symbols)));
}
