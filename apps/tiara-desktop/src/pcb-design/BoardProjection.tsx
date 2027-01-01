import { Rsx } from "../instruments/Rsx";
import type { Layers } from "./BoardPrintArtwork";
import { padBounds } from "./geometry";
import type { Layer, Layout, Package } from "./types";

export interface Camera { spin: number; tilt: number; zoom: number; x: number; y: number }
export const angled = { spin: -22, tilt: 42, zoom: 1, x: 0, y: 0 };
export function face(tilt: number): Layer { return Math.abs(tilt) <= 90 ? "front" : "back"; }

export function BoardProjection({ layout, camera, layers, mask, thickness, selected }: {
  layout: Layout; camera: Camera; layers: Layers; mask: string; thickness: number; selected?: Package;
})
{
  return <Rsx view="BoardProjection" snapshot={{ layout, camera, layers, mask, thickness,
    selected: selected?.at && { reference: selected.reference, at: selected.at, ...padBounds(selected) } }} />;
}
