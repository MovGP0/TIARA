import { footprint_arc } from "../wasm.ts";

export type SvgPoint = [number, number];

// The shared SVG renderer uses positive Y down and preserves full-circle arcs.
export function arcPath(start: SvgPoint, mid: SvgPoint, end: SvgPoint): string {
  return footprint_arc(new Float64Array([...start, ...mid, ...end]));
}
