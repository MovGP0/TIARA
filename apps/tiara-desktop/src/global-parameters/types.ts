import type { Point, Snapshot } from "../types";

export interface ParameterRow { id: string; name: string; value: string; visible: boolean }
export interface GlobalParameterInfo { session: string; rows: ParameterRow[]; lockedNames: string[]; canApply: boolean; canPlace?: boolean; attached?: number }
export interface ParameterResult { name: string; value: string }
export interface GlobalParameterReply { document: Snapshot | null; results: ParameterResult[]; closed: boolean; changed: boolean }
export type GlobalParameterAction =
  | { type: "check" | "accept"; rows: ParameterRow[] }
  | { type: "place"; rows: ParameterRow[]; at: Point }
  | { type: "cancel" };
