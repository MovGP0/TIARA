export type SignalWindow = "rectangular" | "hann" | "blackmanHarris" | "flatTop" | "kaiser" | "gaussian";
export type SignalInspect = { trace: number } | { timePs: number } | { markerTrace: number } | { markerBin: number } | { couple: boolean };
export interface SignalMask {
  startHz: number;
  stopHz: number;
  upper: [number, number] | null;
  lower: [number, number] | null;
  criterion: "inside" | "outside" | "enter" | "leave" | "enterLeave" | "leaveEnter";
}

export interface SignalSettings
{
  sampleRateHz: number;
  samples: number;
  fftSize: number;
  trigger: "auto" | "rising" | "falling" | "mask";
  window?: SignalWindow;
  rbw?: number | null;
  centerHz?: number | null;
  spanHz?: number | null;
  persistenceSeconds?: number | null;
  impedanceOhms?: number;
  mask?: SignalMask | null;
  levelVolts: number;
  pretriggerPercent: number;
}

export interface SignalCapture
{
  startPs: number;
  stepPs: number;
  triggerPs: number | null;
  volts: number[];
  minVolts: number;
  maxVolts: number;
  meanVolts: number;
  rmsVolts: number;
  binHz: number;
  spectrogram: { atPs: number; rmsVolts: number[]; durationPs?: number; windowRmsVolts?: number }[];
}

export interface SignalBand {
  fftSize: number; binHz: number; rbwHz: number; firstHz: number; lastHz: number; nyquistHz: number;
}

export interface SignalInspection {
  history: SignalCapture["spectrogram"];
  power?: { atPs: number; watts: number | null; joules: number | null; dbm: number | null }[];
  selected: number;
  markerTrace: number;
  markerBin: number;
  coupled: boolean;
  density: { bin: number; bucket: number; hits: number; opacity: number }[];
  floorDbv: number;
  bucketDb: number;
  height: number;
}

export interface Signal {
  settings: SignalSettings;
  mode: "run" | "stop" | "single";
  capture: SignalCapture | null;
  band?: SignalBand;
  inspection?: SignalInspection;
}
