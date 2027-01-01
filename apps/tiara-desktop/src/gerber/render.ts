import {
  GerberArtwork, gerber_color as layerColor, gerber_extent, gerber_fit, gerber_millimetres as formatMillimetres,
  gerber_point, gerber_zoom,
} from "../wasm.ts";
import type { GerberBounds, GerberLayer, GerberPoint } from "./types";

export { layerColor, formatMillimetres };
export interface GerberView { scale: number; offsetX: number; offsetY: number }

export const ZOOM_STEP = 1.25;
export const LAYER_OPACITY = 0.75;

export function compileLayer(layer: GerberLayer): GerberArtwork
{
  return new GerberArtwork(JSON.stringify(layer.geometry.primitives));
}

export function artworkExtent(layers: GerberLayer[]): GerberBounds | null
{
  // Only transmit bounds here. The paths of unchanged layers stay cached.
  const bounds = layers.map(({ geometry }) => geometry.primitives.length ? geometry.bounds : null);
  return JSON.parse(gerber_extent(JSON.stringify(bounds)));
}

function camera([scale, offsetX, offsetY]: Float64Array): GerberView
{
  return { scale, offsetX, offsetY };
}

export function fitView(extent: GerberBounds, width: number, height: number): GerberView | null
{
  const fit = gerber_fit(JSON.stringify(extent), width, height);
  return fit ? camera(fit) : null;
}

export function zoomView(view: GerberView, fitScale: number, factor: number, screenX: number, screenY: number): GerberView
{
  return camera(gerber_zoom(view.scale, view.offsetX, view.offsetY, fitScale, factor, screenX, screenY));
}

export function toArtwork(view: GerberView, screenX: number, screenY: number): GerberPoint
{
  const [x, y] = gerber_point(view.scale, view.offsetX, view.offsetY, screenX, screenY);
  return { x, y };
}

export function paintLayer(context: CanvasRenderingContext2D, artwork: GerberArtwork, color: string, view: GerberView, pixelRatio: number)
{
  artwork.paint(context, color, view.scale, view.offsetX, view.offsetY, pixelRatio);
}
