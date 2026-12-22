import type { GerberAperture, GerberBounds, GerberLayer, GerberPoint, GerberPolarity } from "./types";

/** Screen mapping in CSS pixels: screenX = offsetX + x * scale, screenY = offsetY - y * scale (Gerber Y points up). */
export interface GerberView { scale: number; offsetX: number; offsetY: number }

/** Blank border kept around the artwork when fitting, in CSS pixels. */
export const FIT_MARGIN_PX = 24;
/** Zoom factor of one button press, key press or 100 px wheel notch. */
export const ZOOM_STEP = 1.25;
/** Zoom range relative to the fitted view: 1/8 leaves room around the board; 4096x keeps canvas coordinates well inside float precision. */
export const MIN_ZOOM = 1 / 8;
export const MAX_ZOOM = 4096;
/** Each layer is stacked with this opacity so lower layers stay visible below upper ones. */
export const LAYER_OPACITY = 0.75;
/**
 * Distinct swatch colours, assigned in layer order. They are drawn on the fixed dark artwork
 * background, so they do not follow the light/dark workbench theme. More than eight layers reuse the cycle.
 */
export const LAYER_COLORS = ["#e8b04b", "#4fa8e8", "#e5534b", "#57c26a", "#b58cf0", "#e07bc0", "#d8dbe2", "#4dd0c4"] as const;

export function layerColor(index: number): string
{
  return LAYER_COLORS[index % LAYER_COLORS.length];
}

/** One compositing operation. Operations of a layer must run in order; polarity decides paint or erase. */
export type GerberOperation =
  | { polarity: GerberPolarity; kind: "fill"; path: Path2D; rule: CanvasFillRule }
  | { polarity: GerberPolarity; kind: "stroke"; path: Path2D; width: number };

/**
 * Builds reusable millimetre paths once per layer. Consecutive primitives of the same polarity commute
 * (a union of dark or of clear areas), so each polarity run is merged into one nonzero fill for flashes
 * and one stroke path per width. Every flash outline is wound in the same direction, which makes the
 * nonzero union exact. Regions keep their own even-odd fill so cut-in holes stay open.
 */
export function compileLayer(layer: GerberLayer): GerberOperation[]
{
  const operations: GerberOperation[] = [];
  let polarity: GerberPolarity | null = null;
  let shapes: Path2D | null = null;
  let strokes = new Map<number, Path2D>();
  const flush = () =>
  {
    if (polarity && shapes) { operations.push({ polarity, kind: "fill", path: shapes, rule: "nonzero" }); }
    if (polarity) { for (const [width, path] of strokes) { operations.push({ polarity, kind: "stroke", path, width }); } }
    shapes = null; strokes = new Map();
  };
  const shapePath = () => shapes ??= new Path2D();
  for (const primitive of layer.geometry.primitives)
  {
    if (primitive.polarity !== polarity) { flush(); polarity = primitive.polarity; }
    switch (primitive.kind)
    {
      case "stroke": {
        const { start, end, width } = primitive;
        // A zero-width stroke has no area; a zero-length one is the round dot of its circular aperture,
        // which canvas stroking would prune, so it is filled explicitly.
        if (!(width > 0)) { break; }
        if (start.x === end.x && start.y === end.y) { addCircle(shapePath(), start, width / 2); break; }
        let path = strokes.get(width);
        if (!path) { path = new Path2D(); strokes.set(width, path); }
        path.moveTo(start.x, start.y); path.lineTo(end.x, end.y);
        break;
      }
      case "region": {
        // Fewer than three vertices enclose no area.
        if (primitive.points.length < 3) { break; }
        const path = new Path2D();
        primitive.points.forEach((point, index) => index === 0 ? path.moveTo(point.x, point.y) : path.lineTo(point.x, point.y));
        path.closePath();
        operations.push({ polarity: primitive.polarity, kind: "fill", path, rule: "evenodd" });
        break;
      }
      case "flash":
        addAperture(shapePath(), primitive.position, primitive.aperture);
        break;
    }
  }
  flush();
  return operations;
}

/** Outlines wind with increasing angle (counter-clockwise in Gerber coordinates). */
function addCircle(path: Path2D, center: GerberPoint, radius: number)
{
  if (!(radius > 0)) { return; }
  path.moveTo(center.x + radius, center.y);
  path.arc(center.x, center.y, radius, 0, 2 * Math.PI, false);
  path.closePath();
}

function addAperture(path: Path2D, at: GerberPoint, aperture: GerberAperture)
{
  switch (aperture.kind)
  {
    case "circle":
      addCircle(path, at, aperture.diameter / 2);
      return;
    case "rectangle": {
      const { width, height } = aperture;
      if (!(width > 0 && height > 0)) { return; }
      const left = at.x - width / 2; const bottom = at.y - height / 2;
      path.moveTo(left, bottom); path.lineTo(left + width, bottom);
      path.lineTo(left + width, bottom + height); path.lineTo(left, bottom + height); path.closePath();
      return;
    }
    case "obround": {
      const { width, height } = aperture;
      if (!(width > 0 && height > 0)) { return; }
      const radius = Math.min(width, height) / 2;
      if (width >= height)
      {
        const reach = width / 2 - radius;
        path.moveTo(at.x + reach, at.y - radius);
        path.arc(at.x + reach, at.y, radius, -Math.PI / 2, Math.PI / 2, false);
        path.lineTo(at.x - reach, at.y + radius);
        path.arc(at.x - reach, at.y, radius, Math.PI / 2, 3 * Math.PI / 2, false);
      }
      else
      {
        const reach = height / 2 - radius;
        path.moveTo(at.x + radius, at.y + reach);
        path.arc(at.x, at.y + reach, radius, 0, Math.PI, false);
        path.lineTo(at.x - radius, at.y - reach);
        path.arc(at.x, at.y - reach, radius, Math.PI, 2 * Math.PI, false);
      }
      path.closePath();
      return;
    }
    case "polygon": {
      const { diameter, vertices, rotation_degrees: rotation } = aperture;
      if (!(diameter > 0) || vertices < 3) { return; }
      const radius = diameter / 2;
      for (let index = 0; index < vertices; index++)
      {
        const angle = (rotation + index * 360 / vertices) * Math.PI / 180;
        const x = at.x + radius * Math.cos(angle); const y = at.y + radius * Math.sin(angle);
        if (index === 0) { path.moveTo(x, y); } else { path.lineTo(x, y); }
      }
      path.closePath();
    }
  }
}

/** Union of the bounds of layers that carry artwork, or null when nothing has a drawable extent. */
export function artworkExtent(layers: GerberLayer[]): GerberBounds | null
{
  const drawn = layers.filter((layer) => layer.geometry.primitives.length > 0).map((layer) => layer.geometry.bounds);
  if (!drawn.length) { return null; }
  const extent = {
    min: { x: Math.min(...drawn.map((bounds) => bounds.min.x)), y: Math.min(...drawn.map((bounds) => bounds.min.y)) },
    max: { x: Math.max(...drawn.map((bounds) => bounds.max.x)), y: Math.max(...drawn.map((bounds) => bounds.max.y)) },
  };
  const width = extent.max.x - extent.min.x; const height = extent.max.y - extent.min.y;
  return Number.isFinite(width) && Number.isFinite(height) && (width > 0 || height > 0) ? extent : null;
}

/** Centres the extent and scales its larger relative side into the viewport minus the fit margin. */
export function fitView(extent: GerberBounds, width: number, height: number): GerberView | null
{
  const room = { x: width - 2 * FIT_MARGIN_PX, y: height - 2 * FIT_MARGIN_PX };
  if (room.x <= 0 || room.y <= 0) { return null; }
  const size = { x: extent.max.x - extent.min.x, y: extent.max.y - extent.min.y };
  const scale = Math.min(size.x > 0 ? room.x / size.x : Infinity, size.y > 0 ? room.y / size.y : Infinity);
  const center = { x: (extent.min.x + extent.max.x) / 2, y: (extent.min.y + extent.max.y) / 2 };
  return { scale, offsetX: width / 2 - center.x * scale, offsetY: height / 2 + center.y * scale };
}

/** Zooms by `factor` keeping the artwork point under (screenX, screenY) fixed; the scale stays inside the zoom range. */
export function zoomView(view: GerberView, fitScale: number, factor: number, screenX: number, screenY: number): GerberView
{
  const scale = Math.min(fitScale * MAX_ZOOM, Math.max(fitScale * MIN_ZOOM, view.scale * factor));
  const ratio = scale / view.scale;
  return { scale, offsetX: screenX - (screenX - view.offsetX) * ratio, offsetY: screenY - (screenY - view.offsetY) * ratio };
}

export function toArtwork(view: GerberView, screenX: number, screenY: number): GerberPoint
{
  return { x: (screenX - view.offsetX) / view.scale, y: (view.offsetY - screenY) / view.scale };
}

/** Paints one layer into its own canvas: dark adds the layer colour, clear erases only this layer. */
export function paintLayer(context: CanvasRenderingContext2D, operations: GerberOperation[], color: string, view: GerberView, pixelRatio: number)
{
  const { canvas } = context;
  context.setTransform(1, 0, 0, 1, 0, 0);
  context.globalCompositeOperation = "source-over";
  context.clearRect(0, 0, canvas.width, canvas.height);
  context.setTransform(pixelRatio * view.scale, 0, 0, -pixelRatio * view.scale, pixelRatio * view.offsetX, pixelRatio * view.offsetY);
  context.fillStyle = color; context.strokeStyle = color;
  context.lineCap = "round"; context.lineJoin = "round";
  for (const operation of operations)
  {
    context.globalCompositeOperation = operation.polarity === "dark" ? "source-over" : "destination-out";
    if (operation.kind === "fill") { context.fill(operation.path, operation.rule); }
    else { context.lineWidth = operation.width; context.stroke(operation.path); }
  }
  context.globalCompositeOperation = "source-over";
  context.setTransform(1, 0, 0, 1, 0, 0);
}

export function formatMillimetres(value: number): string
{
  const rounded = Math.round(value * 1000) / 1000;
  return `${(rounded === 0 ? 0 : rounded).toFixed(3)} mm`;
}
