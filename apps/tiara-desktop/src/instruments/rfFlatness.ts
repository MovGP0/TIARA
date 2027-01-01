import { rf_flatness } from "../wasm.ts";
import type { RFLevelSettings } from "./rfTypes";

export function readFlatness(text: string): RFLevelSettings["rows"] {
  return JSON.parse(rf_flatness(text));
}
