import type { Mesh, Pad } from "./types";
import { copperContours, stackLayers } from "./footprintDrawing.ts";
import { projectPads } from "../wasm.ts";

type PadGeometry = {
  surfaces: Mesh["surfaces"];
  surfaceLayers: string[][];
  layers: string[];
  warnings: string[];
  hasHoles: boolean;
};

export function padGeometry(pads: Pad[]): PadGeometry {
  // Resolve the same per-layer outlines as the 2D preview. Only stacked
  // pads need a separate representative pad for the common bore.
  const query = {
    layers: stackLayers(pads),
    pads: pads.map(pad => pad.copper_faces?.length ? { pad, contours: copperContours(pad) } : { pad }),
  };
  return JSON.parse(projectPads(JSON.stringify(query)));
}
