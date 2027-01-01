import { explorer_pan } from "../wasm.ts";
import type { Camera } from "../geometry";
import type { Point } from "../types";

export function panToComponent(camera: Camera, at: Point, width: number, height: number, grid: number, margin = 50): Camera {
  const offset = explorer_pan(new Float64Array([camera.x, camera.y, camera.scale, at.x, at.y, width, height, grid, margin]));
  return offset ? { x: offset[0], y: offset[1], scale: camera.scale } : camera;
}
