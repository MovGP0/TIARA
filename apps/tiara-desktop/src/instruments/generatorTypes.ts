export type Shape = "sine" | "square" | "pulse" | "ramp" | "arbitrary" | "dc" | "noise" | "harmonic";
export type Mode = "continuous" | "sweep" | "burst" | "modulation";
export const frequencyLimit: Record<Shape, number> = {
  sine: 25e6, square: 25e6, pulse: 15e6, ramp: 500e3, arbitrary: 10e6, dc: 25e6, noise: 25e6, harmonic: 10e6,
};

export interface Modulation
{
  kind: "am" | "fm" | "pm" | "pwm" | "ask" | "fsk" | "psk";
  source: "internal" | "external";
  waveform: "sine" | "square" | "triangle" | "upRamp" | "downRamp" | "noise" | "arbitrary";
  rateHz: number;
  depthPercent: number;
  suppressed: boolean;
  deviationHz: number;
  deviationDegrees: number;
  widthDeviationSeconds: number;
  alternateVpp: number;
  hopHz: number;
  alternateDegrees: number;
  inverted: boolean;
  externalRateHz: number;
  externalVolts: number[];
  bits: boolean[];
}

export interface Sum
{
  enabled: boolean;
  source: "sine" | "square" | "ramp" | "noise" | "arbitrary";
  frequencyHz: number;
  ratioPercent: number;
}

export const defaultModulation: Modulation = {
  kind: "am", source: "internal", waveform: "sine", rateHz: 100, depthPercent: 100, suppressed: false,
  deviationHz: 1000, deviationDegrees: 90, widthDeviationSeconds: 0.0002, alternateVpp: 2, hopHz: 10000,
  alternateDegrees: 180, inverted: false, externalRateHz: 1000, externalVolts: [-5, 0, 5, 0], bits: [false, true],
};
export const defaultSum: Sum = { enabled: false, source: "sine", frequencyHz: 1000, ratioPercent: 10 };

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
  mode: Mode;
  modulation?: Modulation;
  sum?: Sum;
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

export type GeneratorPatch = Partial<Omit<Waveform, "modulation" | "sum">> & {
  modulation?: Partial<Modulation>;
  dutyDeviationPercent?: number;
  sum?: Partial<Sum>;
};
type ChannelEdit = { channel: 1 | 2; patch: GeneratorPatch };
export type GeneratorKey = GeneratorControl | ChannelEdit;

export function fmLimit(wave: Waveform)
{
  return Math.min(wave.frequencyHz, frequencyLimit[wave.shape] + 1000 - wave.frequencyHz);
}

/** Leave room for both extremes of the pulse and the full fall before the next cycle. */
export function pwmLimit(wave: Waveform)
{
  const { frequencyHz, dutyPercent, riseSeconds = 10e-9, fallSeconds = 10e-9 } = wave;
  const period = 1 / frequencyHz;
  const width = dutyPercent / (100 * frequencyHz);
  // Match the native width and duty conversion tolerance at inclusive
  // boundaries. The low interval must be strictly greater than 32 ns.
  const tolerance = 8 * Number.EPSILON;
  const min = Math.max(16e-9, period * 0.00001, Math.max(riseSeconds, fallSeconds) / 0.625) * (1 - tolerance);
  const max = Math.min(period * (1 - 2 * tolerance) - 32e-9,
    period * 0.99999 * (1 + tolerance), period * (1 + tolerance) - 0.625 * (riseSeconds + fallSeconds));
  return Math.max(0, Math.min(width - min, max - width));
}

export function canSum(wave: Waveform)
{
  return wave.mode === "continuous" && wave.shape !== "noise" && wave.shape !== "dc" &&
    !(wave.shape === "arbitrary" && wave.sampleRateHz != null);
}

function selectMode(wave: Waveform)
{
  if (wave.shape === "arbitrary" && wave.samples.length > 8192 && wave.sampleRateHz == null)
  {
    wave.sampleRateHz = Math.min(60e6, wave.frequencyHz * wave.samples.length);
  }
  if (wave.shape === "dc" || wave.shape === "noise" || wave.shape === "harmonic" ||
      (wave.shape === "arbitrary" && wave.sampleRateHz != null) || (wave.shape === "pulse" && wave.mode === "sweep"))
  { wave.mode = "continuous"; }
  if (wave.sum?.enabled && !canSum(wave)) { wave.sum = { ...wave.sum, enabled: false }; }
  if (wave.mode !== "modulation") { return; }
  // An inactive setting can be out of range after a carrier change. Select
  // a legal starting point on activation only. Never clip a direct edit.
  const mod = { ...(wave.modulation ?? defaultModulation) };
  if (wave.shape === "pulse")
  {
    mod.kind = "pwm";
    const limit = pwmLimit(wave);
    if (mod.widthDeviationSeconds > limit) { mod.widthDeviationSeconds = limit / 2; }
  }
  else if (mod.kind === "pwm") { mod.kind = "am"; }
  if (mod.kind === "fm") { mod.deviationHz = Math.min(mod.deviationHz, fmLimit(wave)); }
  if (mod.kind === "fsk") { mod.hopHz = Math.min(mod.hopHz, frequencyLimit[wave.shape]); }
  wave.modulation = mod;
}

export function editGenerator(settings: GeneratorSettings, edit: ChannelEdit): GeneratorSettings
{
  const channels: GeneratorSettings["channels"] = [...settings.channels];
  const index = edit.channel - 1;
  const { modulation, sum, dutyDeviationPercent, ...direct } = edit.patch;
  const wave = { ...channels[index], ...direct };
  // Resolve only the requested fields against the acknowledged settings.
  // Earlier commands may have changed a sibling parameter or the period.
  if (modulation || dutyDeviationPercent !== undefined)
  {
    wave.modulation = { ...(wave.modulation ?? defaultModulation), ...modulation };
    if (dutyDeviationPercent !== undefined)
    { wave.modulation.widthDeviationSeconds = dutyDeviationPercent / (100 * wave.frequencyHz); }
  }
  if (sum)
  {
    wave.sum = { ...(wave.sum ?? defaultSum), ...sum };
    if (sum.source) { wave.sum.frequencyHz = Math.min(wave.sum.frequencyHz, frequencyLimit[sum.source]); }
  }
  if (direct.shape || direct.mode || modulation?.kind || "sampleRateHz" in direct) { selectMode(wave); }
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
