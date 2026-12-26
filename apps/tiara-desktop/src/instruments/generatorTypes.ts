export type Shape = "sine" | "square" | "pulse" | "ramp" | "arbitrary" | "dc" | "noise" | "harmonic";

export interface HarmonicOrder { enabled: boolean; amplitudeVpp: number; phaseDegrees: number }
export interface Harmonics {
  selection: "even" | "odd" | "all" | "custom";
  orders: HarmonicOrder[];
}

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
  riseSeconds?: number;
  fallSeconds?: number;
  sampleRateHz?: number | null;
  noiseSeed?: number;
  harmonics?: Harmonics;
}

export interface GeneratorSettings { channels: [Waveform, Waveform] }
export interface Preview { volts: number[]; durationSeconds: number; timesSeconds?: number[]; clipped: boolean }
export interface Generator
{
  settings: GeneratorSettings;
  enabled: [boolean, boolean];
  preview: [Preview, Preview];
  rmsVolts?: [number | null, number | null];
  dbm?: [number | null, number | null];
}

export type GeneratorEntry = { periodSeconds: number } | { highVolts: number } | { lowVolts: number } |
  { rmsVolts: number } | { dbm: number } | { widthSeconds: number };

export type GeneratorControl = "reset" | "sync" | { settings: GeneratorSettings } |
  { entry: { channel: 1 | 2; value: GeneratorEntry } } |
  { output: { channel: 1 | 2; enabled: boolean } };

type ChannelEdit = { channel: 1 | 2; patch: Partial<Waveform> };
export type GeneratorKey = GeneratorControl | ChannelEdit;

export function editGenerator(settings: GeneratorSettings, edit: ChannelEdit): GeneratorSettings
{
  const channels: GeneratorSettings["channels"] = [...settings.channels];
  const index = edit.channel - 1;
  const wave = { ...channels[index], ...edit.patch };
  if (wave.shape === "pulse" && ("dutyPercent" in edit.patch || "frequencyHz" in edit.patch))
  {
    // Narrowing a pulse shortens overlong slopes. An explicit slope entry
    // still goes through normal validation without silently changing it.
    const bound = Math.max(10e-9, 0.625 * wave.dutyPercent / 100 / wave.frequencyHz);
    if (wave.riseSeconds !== undefined && !("riseSeconds" in edit.patch)) { wave.riseSeconds = Math.min(wave.riseSeconds, bound); }
    if (wave.fallSeconds !== undefined && !("fallSeconds" in edit.patch)) { wave.fallSeconds = Math.min(wave.fallSeconds, bound); }
  }
  channels[index] = wave;
  return { channels };
}
