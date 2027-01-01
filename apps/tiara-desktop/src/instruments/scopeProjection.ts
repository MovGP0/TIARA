import { scope_zoom_range } from "../wasm.ts";
import type { Capture } from "./scopeTypes";

export interface Screen
{
  zoom: number;
  anchor: "Center" | "Trigger" | "Left" | "Right";
  pan: number;
  main: boolean;
  sideXY: boolean;
  mathPane: boolean;
  table: boolean;
  height: number;
  grid: "Full" | "Axes" | "None";
  dots: boolean;
  intensity: number;
  scales: boolean;
  persistence: number;
  grade: boolean;
}

export const standardScreen: Screen = {
  zoom: 1, anchor: "Center", pan: 0, main: true, sideXY: false, mathPane: false,
  table: false, height: 180, grid: "Full", dots: false, intensity: 1, scales: true, persistence: 0, grade: true,
};

export const zoomRange: (capture: Capture | null | undefined, screen: Screen) =>
  [number, number] | undefined = scope_zoom_range;
