import {
  footprint_belongs, footprint_face_description, footprint_face_layer, footprint_faces, footprint_layers,
  footprint_number, footprint_pad_view, footprint_placed, footprint_stack_layers,
} from "../wasm.ts";
import type { CopperFace, Pad, Point } from "./types";

export type Drawing = {
  kind: "line" | "rect" | "circle" | "poly" | "arc" | "curve";
  points: Point[]; arcs?: number[]; width: number; fill: boolean; dash: string;
};
export type Land = {
  delta: Point; chamfer: string[]; chamfer_ratio: number; mask: number; paste: Point;
  anchor: "rect" | "circle" | null; primitives: Drawing[]; stacked: boolean;
};
export type Geometry = {
  translate: Point; rotate: number; scale: Point; pads: Land[];
  graphics: {layer:string; drawing:Drawing}[];
  texts: {value:string; layer:string; at:Point; angle:number; size:Point; bold:boolean;
    italic:boolean; hidden:boolean; justify:string[]; frame?:Point[] | null}[];
  zones: {name:string; keepout:boolean; polygons:Point[][]; arcs?:number[][]; layers:string[]}[];
  groups: {name:string; members:number}[];
  warnings: string[];
};

export const format = footprint_number;
export const belongs = footprint_belongs;

export function faceLayer(pad: Pad, layer: string, extra?: Land) {
  return footprint_face_layer(pad.layers, layer, !!extra && !extra.stacked);
}

// Keep the original bore and coordinate arrays when selecting a layer.
export function copperContours(pad: Pad, layer = "all"): Pad[] {
  const faces = pad.copper_faces;
  if (!faces?.length) return [pad];
  const selection: [number, boolean][] = JSON.parse(footprint_faces(JSON.stringify(faces), layer));
  return selection.map(([index, has_shape_overrides]) => {
    const face = faces[index];
    return { ...pad, layers: [face.layer], shape: face.shape, size_mm: face.size_mm, offset_mm: face.offset_mm,
      corner_radius_mm: face.corner_radius_mm, copper_faces: undefined, has_shape_overrides };
  });
}

export const faceDescription = (face: CopperFace) => footprint_face_description(JSON.stringify(face));
export const stackLayers = (pads: Pad[]) => footprint_stack_layers(
  pads.flatMap(pad => pad.copper_faces?.map(face => face.layer) ?? []), pads.flatMap(pad => pad.layers),
);

export function padView(pad: Pad, extra: Land | undefined, layer: string): {
  w: number; h: number; radius: number; path?: string; unknown: boolean; mx: number; my: number;
} {
  return JSON.parse(footprint_pad_view(JSON.stringify([pad, extra]), layer));
}

export function placed([x, y]: Point, geometry?: Geometry | null): Point {
  if (!geometry) return [x, y];
  const [u, v] = footprint_placed(x, y, geometry.rotate, ...geometry.scale, ...geometry.translate);
  return [u, v];
}

export const layerList = (geometry?: Geometry | null) => footprint_layers(geometry ? [
  ...geometry.graphics.map(g => g.layer), ...geometry.texts.map(t => t.layer),
  ...geometry.zones.flatMap(zone => zone.layers),
] : []);
