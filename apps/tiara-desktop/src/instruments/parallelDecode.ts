import { parallel_events } from "../wasm.ts";
import type { LogicCapture } from "./digitalTypes";

export interface ParallelConfig
{
  lanes: number[];
  clock: number | null;
  falling: boolean;
  inverted: boolean;
  msbFirst: boolean;
  radix: number;
}

export function parallelEvents(capture: LogicCapture, config: ParallelConfig): { atPs: number; bits: string; value: string }[] {
  return JSON.parse(parallel_events(JSON.stringify(capture.channels), JSON.stringify(config)));
}
