export interface Segment { enabled: boolean; startHz: number; stopHz: number; points: number }
export type Standard = "open" | "short" | "load" | "through";
export type Correction = "osl1" | "osl2" | "solt";
export type Search = {
  direction: "left" | "right" | "all"; slope: "rising" | "falling" | "either";
  startHz: number; stopHz: number; targetDb: number | null; tracking: boolean;
};
export interface Extension { enabled: boolean; delaySeconds: number; lossDb: number }
export type TraceMath = "off" | "sum" | "difference" | "product" | "ratio";
export type NetworkControl =
  | { networkLimits: import("./NetworkLimits").Limits }
  | { extensions: [Extension, Extension] }
  | { traceMath: TraceMath }
  | "storeMemory"
  | { collect: { port: number; standard: Standard } }
  | { apply: Correction | null }
  | { fixMarker: { marker: number; fixed: boolean } }
  | { searchMarker: { marker: number; search: Search } };

export interface NetworkSettings
{
  startHz: number;
  stopHz: number;
  points: number;
  logarithmic: boolean;
  referenceOhms: number;
  parameter: "s11" | "s21" | "s12" | "s22" | "transfer";
  format: "magnitude" | "phase" | "smith" | "bode" | "unwrapped" | "delay" | "polar" | "swr";
  segments?: Segment[];
  aperture?: number;
  fixture?: boolean;
  referenceMarker?: number | null;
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
  band?: number;
  unwrappedDegrees?: number | null;
  delaySeconds?: number | null;
  apertureHz?: number | null;
  matching?: { swr: number | null; impedance: [number, number] | null; admittance: [number, number] | null } | null;
}

type Marker = "normal" | { fixed: NetworkPoint } | { tracking: Search };
export interface NetworkTrace { points: NetworkPoint[]; markers: [NetworkPoint | null, NetworkPoint | null]; calibrated: boolean }
export interface Network {
  settings: NetworkSettings;
  trace: NetworkTrace | null;
  markers?: [Marker, Marker];
  limits?: import("./NetworkLimits").LimitStatus;
  processing?: { extensions: [Extension, Extension]; math: TraceMath; memory: NetworkPoint[] | null };
  calibration?: { active: Correction | null; standards: [Standard[], Standard[]] };
}

export function bounds({ segments, startHz, stopHz, points }: NetworkSettings)
{
  const enabled = segments?.filter(segment => segment.enabled);
  if (!enabled?.length) { return { startHz, stopHz, points }; }
  return { startHz: enabled[0].startHz, stopHz: enabled[enabled.length - 1].stopHz,
    points: enabled.reduce((count, segment) => count + segment.points, 0) };
}
