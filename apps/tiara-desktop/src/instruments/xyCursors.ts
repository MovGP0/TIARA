import { xy_cursor_axis } from "../wasm.ts";
import type { XYSettings } from "./xyTypes";

export type CursorAxis = "xDiv" | "yDiv";

export function cursorAxis(settings: XYSettings, key: CursorAxis) {
  const snapshot = JSON.stringify(settings);
  const horizontal = key === "xDiv";
  const axis: { values: number[]; scale: number; min: number; max: number } =
    JSON.parse(xy_cursor_axis(snapshot, horizontal, undefined, 0, false));
  return { ...axis, move(index: number, value: number, linked: boolean): number[] {
    return JSON.parse(xy_cursor_axis(snapshot, horizontal, index, value, linked));
  } };
}
