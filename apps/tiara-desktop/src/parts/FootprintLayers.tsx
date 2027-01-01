import { Rsx } from "../instruments/Rsx";
import { belongs, copperContours, faceDescription, faceLayer, format, padView, placed } from "./footprintDrawing";
import type { Geometry, Drawing, Land } from "./footprintDrawing";
import type { Pad } from "./types";

export function colour(layer:string)
{
  if (layer.endsWith(".Mask")) { return "#46d5a5"; }
  if (layer.endsWith(".Paste")) { return "#b9dbe5"; }
  if (layer.endsWith(".Cu")) { return layer === "B.Cu" ? "#6baaff" : layer.startsWith("In") ? "#56e0bc" : "#f2ae54"; }
  if (layer.endsWith(".CrtYd")) { return "#f397db"; }
  if (layer.endsWith(".Fab")) { return "#72c8c0"; }
  return "#e2e8ec";
}

export function padHint(pad:Pad,extra:Land|undefined,geometry?:Geometry|null,board=false,layer="all")
{
  const [x,y] = placed(pad.position_mm,board?geometry:null);
  const deg = pad.angle - (board ? 0 : geometry?.rotate ?? 0);
  const faces = pad.copper_faces?.filter(face => layer === "all" || face.layer === faceLayer(pad,layer,extra));
  const outline = pad.copper_faces?.length ? faces?.map(faceDescription).join(" · ")
    : pad.shape + " · " + pad.size_mm.map(format).join(" × ") + " mm";
  return ["Pad " + (pad.number || "—"), outline,
    "X " + format(x) + " Y " + format(y), format(deg)+"°",
    pad.drill_mm && "Drill " + pad.drill_mm.map(format).join(" × ") + " mm",
    extra && "Mask " + format(extra.mask), extra && "Paste " + extra.paste.map(format).join(" / "),
    !pad.copper_faces?.length && pad.layers.join(", ")].filter(Boolean).join(" · ");
}

type PadProps = {
  pad:Pad; index:number; geometry?:Geometry|null; board:boolean; layer:string; numbers:boolean;
  select:(i:number)=>void; selected:boolean; fitSmdNumbers:boolean;
};

// Use the same KiCad contour resolution as the layer inspector and assembly preview.
export function padLayer({pad,index,geometry,board,layer,numbers,fitSmdNumbers,selected}:Omit<PadProps,"select">)
{
  const extra = geometry?.pads[index];
  const face = faceLayer(pad,layer,extra);
  const stacked = !!pad.copper_faces?.length;
  const resolved = stacked && face === layer;
  const land = resolved ? undefined : extra;
  return {
    index,board,numbers,fitSmdNumbers,selected,stacked,resolved,
    number:pad.number,kind:pad.kind,angle:pad.angle,rotate:geometry?.rotate ?? 0,
    position:pad.position_mm,size:pad.size_mm,drill:pad.drill_mm,belongs:belongs(pad.layers,layer),
    hint:padHint(pad,extra,geometry,board,layer),
    tone:colour(layer === "all" ? pad.layers.find(s => s.endsWith(".Cu")) ?? "F.Cu" : layer),
    contours:copperContours(pad,face).map(item => ({
      ...padView(item,land,layer),offset:item.offset_mm,primitives:land?.primitives,
      face:resolved ? item.layers[0] : undefined,ink:resolved ? colour(item.layers[0]) : undefined,
    })),
  };
}

export function artworkLayer(g:Geometry,layer:string,labels:boolean)
{
  return {
    rotate:g.rotate,
    zones:g.zones.filter(z => layer === "all" || layer === "zones" || belongs(z.layers,layer)),
    graphics:g.graphics.map(item => ({...item,ink:colour(item.layer)})),
    texts:labels ? g.texts.map(t => ({...t,ink:colour(t.layer)})) : [],
  };
}

export function Mark({drawing,margin=0}:{drawing:Drawing; margin?:number})
{
  return <Rsx svg view="FootprintLayers" snapshot={{drawing,margin}} />;
}

export function PadMark({select,...props}:PadProps)
{
  return <Rsx<number> svg view="FootprintLayers" send={select} snapshot={{layer:props.layer,pads:[padLayer(props)]}} />;
}

export function Artwork({geometry,layer,labels}:{geometry:Geometry;layer:string;labels:boolean})
{
  return <Rsx svg view="FootprintLayers" snapshot={{layer,artwork:artworkLayer(geometry,layer,labels)}} />;
}
