import { RecordingBuffer } from "../wasm.ts";
import type { View } from "./types";

export interface Recording extends Pick<RecordingBuffer, "length" | "wrapped" | "clear" | "csv"> {
  append(view: Extract<View, { state: "live" }>): boolean;
}

export const Recording: new () => Recording = RecordingBuffer;
