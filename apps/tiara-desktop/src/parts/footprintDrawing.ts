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

export const format = (n: number) => String(Number(n.toFixed(5)));

export function belongs(layers: string[], layer: string)
{
  return layers.some(l => l === layer || l === "*." + layer.split(".").slice(1).join(".")
    || (l === "F&B.Cu" && (layer === "F.Cu" || layer === "B.Cu")));
}

// Only a resolved KiCad stack carries the mask margins. FPL contours
// describe copper alone, so leave unverified apertures hidden.
export function faceLayer(pad: Pad, layer: string, extra?: Land)
{
  if (extra && !extra.stacked && /^(F|B)\.Mask$/.test(layer) && belongs(pad.layers,layer))
  {
    return layer[0] + ".Cu";
  }
  return layer;
}

// Never infer a missing face from the pad's representative size, or apply a
// face's offset to the common bore. Keep non-stacked KiCad overrides intact.
export function copperContours(pad: Pad, layer = "all"): Pad[]
{
  if (!pad.copper_faces?.length) { return [pad]; }
  return pad.copper_faces.filter(face => layer === "all" || face.layer === layer).map(face => ({
    ...pad, layers: [face.layer], shape: face.shape, size_mm: face.size_mm, offset_mm: face.offset_mm,
    corner_radius_mm: face.corner_radius_mm, copper_faces: undefined,
    has_shape_overrides: !["circle", "rect", "oval"].includes(face.shape)
      && !(face.shape === "roundrect" && face.corner_radius_mm != null && face.corner_radius_mm >= 0
        && face.corner_radius_mm <= Math.min(...face.size_mm) / 2),
  }));
}

export function faceDescription(face: CopperFace)
{
  const offset = face.offset_mm.some(v => v !== 0) ? " · local offset " + face.offset_mm.map(format).join(", ") + " mm" : "";
  const shape = face.shape === "custom" ? "outline unverified" : face.shape;
  const radius = face.corner_radius_mm == null ? "" : " · R " + format(face.corner_radius_mm) + " mm";
  return face.layer + " " + shape + " " + face.size_mm.map(format).join(" × ") + " mm" + radius + offset;
}

export function stackLayers(pads: Pad[])
{
  const layers = new Set<string>();
  for (const pad of pads)
  {
    for (const face of pad.copper_faces ?? []) { layers.add(face.layer); }
  }
  if (layers.size)
  {
    for (const pad of pads)
    {
      for (const layer of pad.layers)
      {
        if (layer.endsWith(".Cu") && !layer.includes("*") && !layer.includes("&")) { layers.add(layer); }
      }
    }
  }
  return [...layers];
}

export function padView(pad: Pad, extra: Land | undefined, layer: string)
{
  const [width,height] = pad.size_mm;
  const shape = extra?.anchor ?? pad.shape;
  const unknown = !!(extra?.stacked || (pad.has_shape_overrides && !extra?.chamfer.length)
    || (!extra && shape === "trapezoid") || !["oval","circle","rect","roundrect","trapezoid"].includes(shape));
  const mask = extra?.mask ?? 0;
  const [mx,my] = layer.endsWith(".Mask") ? [mask,mask] : layer.endsWith(".Paste") ? extra?.paste ?? [0,0] : [0,0];
  const w = width + 2*mx, h = height + 2*my;
  const r = Math.min(w,h)/2;
  const radius = ["oval","circle"].includes(shape) ? r
    : Math.min(r, Math.max(0, (pad.corner_radius_mm ?? 0) + Math.min(mx,my)));
  const path = shape === "trapezoid" && extra ? trapezoid(w,h,extra.delta)
    : extra?.chamfer.length ? corners(w,h,radius,Math.min(w,h)*extra.chamfer_ratio,extra.chamfer)
    : undefined;
  return { w,h,radius,path,unknown,mx,my };
}

// KiCad rect_delta.x changes the heights of the left and right sides.
// rect_delta.y changes the widths of the top and bottom sides.
function trapezoid(width:number,height:number,[dx,dy]:Point)
{
  return "M" + [(dy-width)/2,(-height-dx)/2] + "L" + [(width-dy)/2,(dx-height)/2]
    + "L" + [(width+dy)/2,(height-dx)/2] + "L" + [(-width-dy)/2,(height+dx)/2] + "Z";
}

function corners(width:number,height:number,radius:number,cut:number,bevels:string[])
{
  const x = width/2, y = height/2;
  const ends = ["top_left","top_right","bottom_right","bottom_left"].map(name => bevels.includes(name));
  const [tl,tr,br,bl] = ends.map(bevel => bevel ? cut : radius);
  const turn = (index:number) => ends[index] || !radius ? "L" : "A" + [radius,radius] + " 0 0 1 ";
  return "M" + [-x+tl,-y] + "L" + [x-tr,-y] + turn(1) + [x,-y+tr]
    + "L" + [x,y-br] + turn(2) + [x-br,y] + "L" + [-x+bl,y] + turn(3) + [-x,y-bl]
    + "L" + [-x,-y+tl] + turn(0) + [-x+tl,-y] + "Z";
}

export function placed([x,y]: Point, geometry?: Geometry | null): Point
{
  if (!geometry) { return [x,y]; }
  const theta = -geometry.rotate*Math.PI/180, cos = Math.cos(theta), sin = Math.sin(theta);
  const [sx,sy] = geometry.scale, [tx,ty] = geometry.translate;
  return [tx + x*sx*cos - y*sy*sin, ty + x*sx*sin + y*sy*cos];
}

export function layerList(geometry?: Geometry | null)
{
  const layers = new Set(["F.Cu","B.Cu","F.Mask","B.Mask","F.Paste","B.Paste"]);
  for (const {layer} of geometry?.graphics ?? []) { layers.add(layer); }
  for (const {layer} of geometry?.texts ?? []) { layers.add(layer); }
  for (const zone of geometry?.zones ?? []) { zone.layers.forEach(layer => layers.add(layer)); }
  return [...layers];
}
