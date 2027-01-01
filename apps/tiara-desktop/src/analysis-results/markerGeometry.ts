import { result_marker_geometry } from "../wasm.ts";
import type { Markers } from "./presentation";

type Point = [number, number];
type Box = [number, number, number, number];

export function markerGeometry(segments: Point[][], options: Markers, box: Box) {
  const vertices = new Float64Array(segments.reduce((n, segment) => n + 2 * (segment.length + 1), 0));
  let offset = 0;
  for (const segment of segments) {
    for (const [x, y] of segment) {
      vertices[offset++] = x;
      vertices[offset++] = y;
    }
    vertices[offset++] = NaN;
    vertices[offset++] = NaN;
  }
  const data = result_marker_geometry(vertices, options.marker, options.count, options.size, new Float64Array(box));
  const points: Point[] = [];
  for (let i = 1; i < data.length; i += 2) points.push([data[i], data[i + 1]]);
  return { radius: data[0], points };
}
