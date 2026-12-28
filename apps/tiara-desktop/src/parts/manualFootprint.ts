import type { Point } from "./types";

export type ManualPad = {
  kind:"pad"; number:string; mount:"throughHole"|"front"|"back"; shape:"circle"|"rect"|"oval"|"roundrect";
  at:Point; size:Point; rotation:number; drill?:Point; innerSize?:Point; mask:boolean; paste:boolean;
};
type Stroke = { width:number; layers:string[] };
export type Item = ManualPad | (Stroke & (
  {kind:"line"|"rect"; start:Point; end:Point} |
  {kind:"arc"; start:Point; mid:Point; end:Point} |
  {kind:"circle"; center:Point; end:Point} |
  {kind:"text"; at:Point; text:string; size:number; rotation:number}
));
export type ManualSpec = {name:string; origin:Point; items:Item[]};
export type Tool = Item["kind"] | "select" | "origin";
export type Unit = "mm" | "mil";
export const tools:Record<Tool,string> = {
  select:"Select",pad:"Pad",line:"Line",rect:"Rectangle",circle:"Circle",arc:"Arc",text:"Text",origin:"Origin",
};

export const mm = (value:number) => Math.round(value*1e6)/1e6 + 0; // Canonicalize snapped −0 without hiding invalid input.
export const factor = (unit:Unit) => unit==="mm" ? 1 : 0.0254;
export const show = (value:number,unit:Unit) => Number.isFinite(value) ? mm(value/factor(unit)) : "";
export const delta = (a:Point,b:Point):Point => [mm(a[0]-b[0]),mm(a[1]-b[1])];
export const plus = (a:Point,b:Point):Point => [mm(a[0]+b[0]),mm(a[1]+b[1])];

function freeNumber(items:Item[])
{
  const used = new Set(items.flatMap(i=>i.kind==="pad" ? [i.number] : []));
  let n = 1;
  while (used.has(String(n))) { n++; }
  return String(n);
}

export function move(item:Item,by:Point):Item
{
  if ("at" in item) { return {...item,at:plus(item.at,by)}; }
  const end = plus(item.end,by);
  if (item.kind==="circle") { return {...item,center:plus(item.center,by),end}; }
  const start = plus(item.start,by);
  return item.kind==="arc" ? {...item,start,mid:plus(item.mid,by),end} : {...item,start,end};
}

export function duplicate(item:Item,items:Item[],distance:number)
{
  const copy = move(item,[distance,distance]);
  if (copy.kind==="pad") { copy.number = freeNumber(items); }
  return copy;
}

// A click places a fully editable default. Dragging sizes the artwork.
// The previous pad is a template for subsequent pads, never a shared record.
export function draw(kind:Item["kind"],start:Point,to:Point,items:Item[]):Item
{
  if (kind==="pad")
  {
    const number = freeNumber(items);
    const previous = [...items].reverse().find((i):i is ManualPad => i.kind==="pad");
    return previous ? {...previous,at:to,number} : {
      kind,at:to,number,mount:"throughHole",shape:"circle",size:[1.6,1.6],drill:[0.8,0.8],mask:true,paste:false,rotation:0,
    };
  }
  const stroke = {layers:["F.SilkS"],width:0.127};
  if (kind==="text") { return {kind,...stroke,text:"Label",at:to,size:1,rotation:0}; }
  const click = start[0]===to[0] && start[1]===to[1];
  const end = click ? plus(start,[kind==="circle" ? 2:4,kind==="rect" ? 2:0]) : to;
  if (kind==="circle") { return {kind,...stroke,center:start,end}; }
  if (kind==="arc")
  {
    const [x,y] = delta(end,start);
    return {kind,...stroke,start,mid:plus(start,[(x+y)/2,(y-x)/2]),end};
  }
  return {kind,...stroke,start,end};
}

export function localError(spec:ManualSpec)
{
  if (!spec.name.trim()) { return "Enter a footprint name."; }
  if (!spec.origin.every(Number.isFinite)) { return "Enter both origin coordinates."; }
  for (const [i,item] of spec.items.entries())
  {
    if (!finite(item)) { return "Complete the dimensions of item "+(i+1)+"."; }
    if ("layers" in item && !item.layers.length) { return "Select at least one layer for item "+(i+1)+"."; }
  }
}

export function finite(item:Item)
{
  return Object.values(item).every(v => Array.isArray(v)
    ? v.every(n => typeof n!=="number" || Number.isFinite(n)) : typeof v!=="number" || Number.isFinite(v));
}
