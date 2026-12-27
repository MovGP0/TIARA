import type { Snapshot } from "../types";

export interface MeasurementValues
{
  generatorMatching: boolean;
  disableHardware: boolean;
}

export type MeasurementAction = { type: "read"; owner: string } | { type: "setup"; owner: string } |
  ({ type: "apply"; owner: string; expected: MeasurementValues } & MeasurementValues);

export interface MeasurementReply extends MeasurementValues
{
  owner: string;
  matchingUnavailable: string | null;
  setupUnavailable: string | null;
  document: Snapshot | null;
  hardware?: HardwareInfo | null;
}

export interface HardwareInfo
{
  owner: string;
  devices: { id: string; name: string; unavailable: string | null }[];
  session: { id: string; token: string } | null;
  testcard?: { active: { name: string; token: string } | null } | null;
  notice: string | null;
  services: { command: string; unavailable: string | null }[];
}

export type HardwareAction =
  | { type: "refresh"; owner: string }
  | { type: "connect"; owner: string; id: string }
  | { type: "closeTestcard"; owner: string; token: string; cardToken: string }
  | { type: "disconnect" | "information" | "openTestcard"; owner: string; token: string };
