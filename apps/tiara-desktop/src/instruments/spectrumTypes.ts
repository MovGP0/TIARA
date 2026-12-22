export interface SpectrumSettings
{
  startHz: number;
  stopHz: number;
  referenceDbm: number;
  attenuationDb: number;
  rbwHz: number;
  vbwHz: number;
  impedanceOhms: number;
  detector: "sample" | "peak" | "rms";
  trace: "live" | "maxHold";
  markersHz: [number, number];
  tracking: boolean;
  trackingDbm: number;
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
export interface Spectrum
{
  mode: "run" | "stop" | "single";
  settings: SpectrumSettings;
  trace: SpectrumTrace | null;
}
