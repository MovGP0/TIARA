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

export interface IbisDetails
{
  ground: number;
  power: number | null;
  inputLow: number | null;
  inputHigh: number | null;
  resistance: number;
  inductance: number;
  capacitance: number;
  dieCapacitance: number;
}
