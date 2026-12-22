export interface NetworkSettings
{
  startHz: number;
  stopHz: number;
  points: number;
  logarithmic: boolean;
  referenceOhms: number;
  parameter: "s11" | "s21" | "s12" | "s22" | "transfer";
  format: "magnitude" | "phase" | "smith" | "bode";
  markersHz: [number, number];
}

export interface NetworkPoint
{
  frequencyHz: number;
  real: number;
  imaginary: number;
  magnitude: number;
  db: number | null;
  phaseDegrees: number | null;
}

export interface NetworkTrace { points: NetworkPoint[]; markers: [NetworkPoint, NetworkPoint]; calibrated: boolean }
export interface Network { settings: NetworkSettings; trace: NetworkTrace | null }
