import { manual_draw, manual_duplicate, manual_local_error } from "../wasm.ts";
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

function decode(text:string):Item
{
  return JSON.parse(text, (_,v) => v === null ? NaN : v);
}

export function duplicate(item:Item,items:Item[],distance:number):Item
{
  return {...item,...decode(manual_duplicate(JSON.stringify([item,items]),distance))} as Item;
}

export function draw(kind:Item["kind"],start:Point,to:Point,items:Item[]):Item
{
  return decode(manual_draw(JSON.stringify([kind,start,to,items])));
}

export function localError(spec:ManualSpec)
{
  return manual_local_error(JSON.stringify(spec));
}
