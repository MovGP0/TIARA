import { rf_sweep_list } from "../wasm.ts";
import type { RFPoint } from "./rfTypes";

export function readRFList(text: string): RFPoint[] {
  return JSON.parse(rf_sweep_list(text));
}
