import type { Signal } from "./measurements.ts";
import { scope_move_cursor, scope_track_cursor } from "../../wasm.ts";

export interface Cursor { source: number; seconds: number; value: number }
export interface Tracking { axis: "off" | "seconds" | "value"; linked: boolean; cursors: Cursor[] }

export const move: (tracking: Tracking, index: number, value: number) => void = scope_move_cursor;
export const track: (signal: Signal | undefined, axis: Tracking["axis"], cursor: Cursor) =>
  { index: number; value: number; seconds: number; unit: string } | undefined = scope_track_cursor;
