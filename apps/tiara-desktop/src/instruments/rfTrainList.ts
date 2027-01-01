import { rf_dwell_ps, rf_train } from "../wasm.ts";

export interface RFTrainRow { onSeconds: number; offSeconds: number; repeat: number }
export interface RFTrainSettings { enabled: boolean; rows: RFTrainRow[] }

export function readRFTrain(text: string): RFTrainRow[] {
  return JSON.parse(rf_train(text));
}

export function dwellPs(row: RFTrainRow) {
  return rf_dwell_ps(row.onSeconds, row.offSeconds, row.repeat);
}
