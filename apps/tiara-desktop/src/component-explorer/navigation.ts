import type { Camera } from "../geometry";
import type { Point } from "../types";

// main navigation::object_of uses a one-grid-square object. The reveal uses
// bring_into_view's 50-square margin and grid rounding, preserving the zoom.
// TIARA's unbounded sheet also permits negative origins, unlike main's clamp.
export function panToComponent(camera: Camera, at: Point, width: number, height: number, grid: number, margin = 50): Camera
{
  if (width <= 0 || height <= 0 || camera.scale <= 0 || grid <= 0) { return camera; }
  const left = -camera.x / camera.scale / grid;
  const top = -camera.y / camera.scale / grid;
  const across = width / camera.scale / grid;
  const down = height / camera.scale / grid;
  if (at.x >= left && at.y >= top && at.x + 1 <= left + across && at.y + 1 <= top + down) { return camera; }
  function reveal(value: number, start: number, extent: number)
  {
    const padding = Math.min(Math.max(0, margin), extent / 2);
    if (value - padding < start) { return value - padding; }
    if (value + padding >= start + extent) { return value + padding - extent + 1; }
    return start;
  }
  return { x: 12 - Math.round(reveal(at.x, left, across)) * grid * camera.scale,
    y: 12 - Math.round(reveal(at.y, top, down)) * grid * camera.scale, scale: camera.scale };
}
