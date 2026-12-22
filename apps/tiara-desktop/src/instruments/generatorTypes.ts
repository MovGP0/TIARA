export type Shape = "sine" | "square" | "pulse" | "ramp" | "arbitrary" | "dc";

export interface Waveform
{
  shape: Shape;
  frequencyHz: number;
  amplitudeVpp: number;
  offsetVolts: number;
  phaseDegrees: number;
  dutyPercent: number;
  loadOhms: number | null;
  mode: "continuous" | "sweep" | "burst";
  stopHz: number;
  sweepSeconds: number;
  burstCycles: number;
  burstPeriodSeconds: number;
  samples: number[];
}

export interface GeneratorSettings { channels: [Waveform, Waveform] }
export interface Preview { volts: number[]; durationSeconds: number; clipped: boolean }
export interface Generator
{
  settings: GeneratorSettings;
  enabled: [boolean, boolean];
  preview: [Preview, Preview];
}

export type GeneratorControl = "reset" | "sync" | { settings: GeneratorSettings } |
  { output: { channel: 1 | 2; enabled: boolean } };
