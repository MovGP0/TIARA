export type TraceMode = "live" | "maxHold" | "minHold" | "videoAverage" | "powerAverage" | "freeze" | "blank";
export type TraceMath = { kind: "off" } | { kind: "difference"; a: number; b: number } | { kind: "offset"; a: number; db: number };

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
  trace: TraceMode;
  secondary?: [TraceMode, TraceMode];
  averages?: [number, number, number];
  math?: TraceMath;
  markersHz: [number, number];
  tracking: boolean;
  trackingDbm: number;
  powerSweep?: boolean;
  powerRangeDb?: number;
  trackingOffsetDb?: number;
}

export interface Bin { frequencyHz: number; dbm: number | null }
export interface ZeroSpan
{
  centerHz: number;
  sweepSeconds: number;
  detector: SpectrumSettings["detector"];
  videoDbm: number | null;
  markersSeconds: [number, number];
}
export interface EnvelopePoint { seconds: number; dbm: number | null }
export interface Envelope
{
  settings: ZeroSpan;
  waiting: boolean;
  sweep: { startPs: number; durationSeconds: number; points: EnvelopePoint[]; markers: [EnvelopePoint, EnvelopePoint] } | null;
}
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
export type SpectrumMeasure =
  | { kind: "off" }
  | { kind: "channel"; widthHz: number }
  | { kind: "adjacent"; widthHz: number; adjacentHz: number; spacingHz: number }
  | { kind: "occupied"; percent: number };
export type SpectrumMeasurement =
  | { kind: "channel"; powerDbm: number | null; densityDbmHz: number | null }
  | { kind: "adjacent"; powerDbm: number | null; lowerDbm: number | null; upperDbm: number | null;
      lowerDbc: number | null; upperDbc: number | null }
  | { kind: "occupied"; lowerHz: number; upperHz: number; widthHz: number; errorHz: number }
  | { kind: "unresolved"; reason: string };
export interface Spectrum
{
  mode: "run" | "stop" | "single";
  settings: SpectrumSettings;
  trace: SpectrumTrace | null;
  secondary?: [SpectrumTrace | null, SpectrumTrace | null];
  mathTrace?: SpectrumTrace | null;
  averageCounts?: number[];
  envelope?: Envelope | null;
  mask?: SpectrumMask;
  statistics?: { passed: number; sweeps: number; failure: string | null };
  normalized?: boolean;
  hasReference?: boolean;
  referenceError?: string | null;
  pair?: number;
  limits?: PeakLimits;
  bandwidth?: { leftHz: number; rightHz: number; widthHz: number } | null;
  measure?: SpectrumMeasure;
  measurement?: SpectrumMeasurement | null;
}
