export interface IbisDraft
{
  token: string;
  file: string;
  components: { name: string; pins: { number: string; signal: string; model: string }[] }[];
  selectors: { name: string; choices: [string, string][] }[];
  models: [string, string][];
}

export interface IbisSelection
{
  token: string;
  component: string;
  pin: string;
  model: string;
  corner: "typical" | "minimum" | "maximum";
}

interface PackageDetails
{
  ground: number;
  power: number | null;
  resistance: number;
  inductance: number;
  capacitance: number;
  dieCapacitance: number;
}

export type IbisDetails = PackageDetails & (
  | { kind: "receiver"; inputLow: number | null; inputHigh: number | null }
  | { kind: "driver"; inverting: boolean; enableActiveHigh: boolean | null;
      bidirectional: boolean; inputLow: number | null; inputHigh: number | null;
      riseSeconds: number; fallSeconds: number; loadOhms: number;
      groundClamp: number | null; powerClamp: number | null }
  | { kind: "terminator"; groundReference: number | null; rgnd: number | null; rpower: number | null;
      rac: number | null; cac: number | null; packageOnly: boolean }
);
