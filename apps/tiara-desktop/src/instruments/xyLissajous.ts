import { xy_intercept, xy_lissajous } from "../wasm.ts";
import type { XYSettings } from "./xyTypes";

export type FrequencyRatio = "1:1" | "2:1" | "3:1" | "3:2" | "4:3" | "5:3";

export function lissajous(ratio: FrequencyRatio, degrees: number): { x: number; y: number }[] {
  return JSON.parse(xy_lissajous(ratio, degrees));
}

export function interceptPhase(settings: XYSettings, ratio: FrequencyRatio):
  "inactive" | "unequal" | "center" | "zero" | "range" | { fraction: number; rising: number; falling: number } {
  return JSON.parse(xy_intercept(JSON.stringify(settings), ratio));
}
