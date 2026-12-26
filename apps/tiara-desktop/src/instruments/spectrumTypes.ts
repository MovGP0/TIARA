export interface SpectrumSettings
{
  startHz: number;
  stopHz: number;
  referenceDbm: number;
  attenuationDb: number;
  rbwHz: number;
  vbwHz: number;
  impedanceOhms: number;
  detector: "sample" | "peak" | "rms" | "negativePeak" | "normal" | "voltageAverage";
  trace: "live" | "maxHold";
  markersHz: [number, number];
  tracking: boolean;
  trackingDbm: number;
  powerSweep?: boolean;
  powerRangeDb?: number;
  trackingOffsetDb?: number;
}

export interface Bin { frequencyHz: number; dbm: number | null }
export interface SpectrumTrace
{
  bins: Bin[];
  peak: Bin;
  markers: [Bin, Bin];
  deltaHz: number;
  deltaDb: number | null;
  resolutionHz: number;
}
export interface Boundary { enabled: boolean; points: [number, number][] }
export interface SpectrumMask { upper: Boundary; lower: Boundary }
export interface PeakLimits { excursionDb: number; threshold: number; nDb: number }
export interface Spectrum
{
  mode: "run" | "stop" | "single";
  settings: SpectrumSettings;
  trace: SpectrumTrace | null;
  mask?: SpectrumMask;
  statistics?: { passed: number; sweeps: number; failure: string | null };
  normalized?: boolean;
  hasReference?: boolean;
  referenceError?: string | null;
  pair?: number;
  limits?: PeakLimits;
  bandwidth?: { leftHz: number; rightHz: number; widthHz: number } | null;
}
