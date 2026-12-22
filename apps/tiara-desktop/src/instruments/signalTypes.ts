export interface SignalSettings
{
  sampleRateHz: number;
  samples: number;
  fftSize: number;
  trigger: "auto" | "rising" | "falling";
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
  spectrogram: { atPs: number; rmsVolts: number[] }[];
}

export interface Signal { settings: SignalSettings; mode: "run" | "stop" | "single"; capture: SignalCapture | null }
