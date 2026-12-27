import type { Snapshot } from "../types";

export interface MeasurementValues
{
  generatorMatching: boolean;
  disableHardware: boolean;
}

export type MeasurementAction = { type: "read" | "setup"; owner: string } |
  ({ type: "apply"; owner: string; expected: MeasurementValues } & MeasurementValues);

export interface MeasurementReply extends MeasurementValues
{
  owner: string;
  matchingUnavailable: string | null;
  setupUnavailable: string | null;
  document: Snapshot | null;
}
