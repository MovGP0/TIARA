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

export type TriggerSource = "internal" | "manual" | "external";
export interface Sweep
{
  kind: "linear" | "log" | "step";
  points: number;
  startHoldSeconds: number;
  stopHoldSeconds: number;
  returnSeconds: number;
  markerHz: number | null;
  trigger: TriggerSource;
  falling: boolean;
}

export interface Burst
{
  kind: "finite" | "infinite" | "gated";
  trigger: TriggerSource;
  falling: boolean;
  delaySeconds: number;
  idle: "center" | "first" | "top" | "bottom" | "point";
  idlePoint: number;
}

export const defaultSweep: Sweep = {
  kind: "linear", points: 2, startHoldSeconds: 0, stopHoldSeconds: 0, returnSeconds: 0,
  markerHz: null, trigger: "internal", falling: false,
};
export const defaultBurst: Burst = {
  kind: "finite", trigger: "internal", falling: false, delaySeconds: 0, idle: "center", idlePoint: 0,
};

export interface Timing
{
  state: "off" | "waiting" | "delay" | "running" | "finishing";
  externalHigh: boolean;
  frequencyHz: number | null;
  markerHigh: boolean;
  markerSeconds: number | null;
}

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
  sweep?: Sweep;
  burst?: Burst;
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

export type Axis = "frequency" | "amplitude" | "phase";
export type Track = "off" | "normal" | "invert";
export interface Relation { enabled: boolean; kind: "deviation" | "ratio"; value: number }
export type Coupling = Record<Axis, Relation>;
export const defaultCoupling: Coupling = {
  frequency: { enabled: false, kind: "deviation", value: 0 },
  amplitude: { enabled: false, kind: "deviation", value: 0 },
  phase: { enabled: false, kind: "deviation", value: 0 },
};

export interface CounterSettings
{
  gateSeconds: number | null;
  measure: "frequency" | "period" | "duty" | "positiveWidth" | "negativeWidth";
  coupling: "ac" | "dc";
  levelVolts: number;
  sensitivityPercent: number;
  hfSuppression: boolean;
  statistics: boolean;
  display: "digital" | "curve";
}

export const defaultCounter: CounterSettings = {
  gateSeconds: 0.00131, measure: "frequency", coupling: "ac", levelVolts: 0,
  sensitivityPercent: 25, hfSuppression: false, statistics: false, display: "digital",
};

export interface CounterReading
{
  frequencyHz: number;
  periodSeconds: number;
  dutyPercent: number;
  positiveSeconds: number;
  negativeSeconds: number;
}

export function counterMetric(reading: CounterReading, measure: CounterSettings["measure"]): number
{
  switch (measure)
  {
    case "frequency": return reading.frequencyHz;
    case "period": return reading.periodSeconds;
    case "duty": return reading.dutyPercent;
    case "positiveWidth": return reading.positiveSeconds;
    case "negativeWidth": return reading.negativeSeconds;
  }
}

export interface CounterStatistics
{
  count: number;
  min: number;
  max: number;
  mean: number;
  deviation: number;
  history: number[];
}

export type CounterAction = "run" | "single" | "stop" | "off" | "clear";
export interface CounterPanel
{
  state: Exclude<CounterAction, "clear">;
  connected: boolean;
  gateSeconds: number;
  reading: CounterReading | null;
  atPs: number | null;
  statistics: CounterStatistics | null;
}

export interface SyncOutput { enabled: boolean; inverted: boolean; delaySeconds: number }
export const defaultSyncOutput: SyncOutput = { enabled: true, inverted: false, delaySeconds: 0 };
export interface SyncPatch { channel: 1 | 2; patch: Partial<SyncOutput> }

export interface GeneratorSettings
{
  channels: [Waveform, Waveform];
  coupling?: Coupling;
  track?: Track;
  counter?: CounterSettings;
  syncOutputs?: [SyncOutput, SyncOutput];
}

export function editSyncOutput(settings: GeneratorSettings, { channel, patch }: SyncPatch): [SyncOutput, SyncOutput]
{
  const [a, b] = settings.syncOutputs ?? [defaultSyncOutput, defaultSyncOutput];
  return channel === 1 ? [{ ...a, ...patch }, b] : [a, { ...b, ...patch }];
}

export function couplingActive(coupling: Coupling = defaultCoupling)
{
  return coupling.frequency.enabled || coupling.amplitude.enabled || coupling.phase.enabled;
}

export function couplingCarrier(wave: Waveform)
{
  return wave.mode === "continuous" && (wave.shape === "sine" || wave.shape === "square" ||
    wave.shape === "ramp" || (wave.shape === "arbitrary" && wave.sampleRateHz == null && wave.samples.length <= 8192));
}

export interface Preview { volts: number[]; durationSeconds: number; timesSeconds?: number[]; clipped: boolean }
export interface Generator
{
  settings: GeneratorSettings;
  enabled: [boolean, boolean];
  preview: [Preview, Preview];
  rmsVolts?: [number | null, number | null];
  dbm?: [number | null, number | null];
  timing?: [Timing, Timing];
  counter?: CounterPanel;
  syncConnected?: [boolean, boolean];
  syncAvailable?: [boolean, boolean];
  syncDelayAllowed?: [boolean, boolean];
}

export type GeneratorEntry = { periodSeconds: number } | { highVolts: number } | { lowVolts: number } |
  { rmsVolts: number } | { dbm: number } | { widthSeconds: number };

export type GeneratorEvent = { trigger: { channel: 1 | 2 } } | { external: { channel: 1 | 2; high: boolean } };
export type GeneratorLink = { couple: { axis: Axis; relation: Relation } } | { track: Track } | { copy: { from: 1 | 2 } };
export type GeneratorControl = "reset" | "sync" | GeneratorEvent | GeneratorLink | { settings: GeneratorSettings } |
  { counter: CounterAction } | { counterSettings: CounterSettings } |
  { syncOutput: { channel: 1 | 2; output: SyncOutput } } |
  { entry: { channel: 1 | 2; value: GeneratorEntry } } |
  { output: { channel: 1 | 2; enabled: boolean } };

export type GeneratorPatch = Partial<Omit<Waveform, "modulation" | "sum" | "sweep" | "burst">> & {
  modulation?: Partial<Modulation>;
  dutyDeviationPercent?: number;
  sum?: Partial<Sum>;
  sweep?: Partial<Sweep>;
  markerEnabled?: boolean;
  burst?: Partial<Burst>;
};
type ChannelEdit = { channel: 1 | 2; patch: GeneratorPatch };
export type GeneratorKey = GeneratorControl | ChannelEdit | { counterPatch: Partial<CounterSettings> } | { syncPatch: SyncPatch };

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
  if (wave.shape === "dc" || (wave.shape === "noise" && wave.mode !== "burst") || wave.shape === "harmonic" ||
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

export function minimumBurstPeriod(wave: Waveform)
{
  return wave.burstCycles / wave.frequencyHz + 1e-6;
}

export function internalBurstAvailable(wave: Waveform)
{
  return wave.burstCycles <= 500000 && minimumBurstPeriod(wave) <= 500;
}

function updateBurst(wave: Waveform, patch: GeneratorPatch)
{
  const burst = { ...(wave.burst ?? defaultBurst), ...patch.burst };
  if (wave.shape === "noise") { burst.kind = "gated"; }
  if (burst.kind === "gated")
  {
    burst.trigger = "external";
    burst.delaySeconds = 0;
  }
  else if (burst.kind === "infinite")
  {
    if (patch.burst?.kind || burst.trigger === "internal") { burst.trigger = "manual"; }
  }
  else if (burst.trigger === "internal")
  {
    // At very low carrier rates even a single cycle can exceed the
    // internal timer range. Keep the requested waveform available.
    // Older periodic profiles can exceed today's 500,000-cycle entry
    // limit. Preserve them on reselect when the timer still fits.
    if (patch.mode === "burst" && minimumBurstPeriod(wave) > 500) { burst.trigger = "manual"; }
    else if (patch.burstPeriodSeconds === undefined)
    { wave.burstPeriodSeconds = Math.max(wave.burstPeriodSeconds, minimumBurstPeriod(wave)); }
  }
  wave.burst = burst;
}

function updateSweep(wave: Waveform, patch: GeneratorPatch)
{
  const sweep = { ...(wave.sweep ?? defaultSweep), ...patch.sweep };
  if (patch.mode || patch.shape) { wave.stopHz = Math.min(wave.stopHz, frequencyLimit[wave.shape]); }
  const low = Math.min(wave.frequencyHz, wave.stopHz);
  const high = Math.max(wave.frequencyHz, wave.stopHz);
  if (patch.markerEnabled !== undefined)
  { sweep.markerHz = patch.markerEnabled ? (low + high) / 2 : null; }
  else if (sweep.markerHz !== null && patch.sweep?.markerHz === undefined)
  { sweep.markerHz = Math.max(low, Math.min(high, sweep.markerHz)); }
  wave.sweep = sweep;
}

export function editGenerator(settings: GeneratorSettings, edit: ChannelEdit): GeneratorSettings
{
  const channels: GeneratorSettings["channels"] = [...settings.channels];
  const index = edit.channel - 1;
  const { modulation, sum, dutyDeviationPercent, sweep, burst, markerEnabled, ...direct } = edit.patch;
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
  if (wave.mode === "burst") { updateBurst(wave, edit.patch); }
  if (wave.mode === "sweep") { updateSweep(wave, edit.patch); }
  if (wave.shape === "pulse" && ("dutyPercent" in edit.patch || "frequencyHz" in edit.patch))
  {
    // Narrowing a pulse shortens overlong slopes. An explicit slope entry
    // still goes through normal validation without silently changing it.
    const bound = Math.max(10e-9, 0.625 * wave.dutyPercent / 100 / wave.frequencyHz);
    if (wave.riseSeconds !== undefined && !("riseSeconds" in edit.patch)) { wave.riseSeconds = Math.min(wave.riseSeconds, bound); }
    if (wave.fallSeconds !== undefined && !("fallSeconds" in edit.patch)) { wave.fallSeconds = Math.min(wave.fallSeconds, bound); }
  }
  channels[index] = wave;
  return { ...settings, channels };
}
