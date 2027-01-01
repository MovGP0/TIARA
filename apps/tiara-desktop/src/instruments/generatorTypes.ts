import {
  generator_carrier, generator_coupled, generator_defaults, generator_edit, generator_fm,
  generator_minimum_period, generator_pwm, generator_sum, generator_sync_edit,
} from "../wasm.ts";

export type Shape = "sine" | "square" | "pulse" | "ramp" | "arbitrary" | "dc" | "noise" | "harmonic";
export type Mode = "continuous" | "sweep" | "burst" | "modulation";
export const {
  frequencyLimit, defaultModulation, defaultSum, defaultSweep, defaultBurst, defaultCoupling, defaultCounter, defaultSyncOutput,
}: {
  frequencyLimit: Record<Shape, number>;
  defaultModulation: Modulation;
  defaultSum: Sum;
  defaultSweep: Sweep;
  defaultBurst: Burst;
  defaultCoupling: Coupling;
  defaultCounter: CounterSettings;
  defaultSyncOutput: SyncOutput;
} = JSON.parse(generator_defaults());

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

export interface CounterReading
{
  frequencyHz: number;
  periodSeconds: number;
  dutyPercent: number;
  positiveSeconds: number;
  negativeSeconds: number;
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
export interface SyncPatch { channel: 1 | 2; patch: Partial<SyncOutput> }

export interface GeneratorSettings
{
  channels: [Waveform, Waveform];
  coupling?: Coupling;
  track?: Track;
  counter?: CounterSettings;
  syncOutputs?: [SyncOutput, SyncOutput];
}

export function editSyncOutput(settings: GeneratorSettings, edit: SyncPatch): [SyncOutput, SyncOutput]
{
  return JSON.parse(generator_sync_edit(JSON.stringify({ outputs: settings.syncOutputs, ...edit })));
}

export function couplingActive(coupling: Coupling = defaultCoupling)
{
  return generator_coupled(coupling.frequency.enabled, coupling.amplitude.enabled, coupling.phase.enabled);
}

function carrier({ mode, shape, sampleRateHz, frequencyHz, dutyPercent }: Waveform)
{
  return JSON.stringify({ mode, shape, sampleRateHz, frequencyHz, dutyPercent });
}

export function couplingCarrier(wave: Waveform)
{
  return generator_carrier(carrier(wave), wave.samples.length);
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
  return generator_fm(carrier(wave));
}

export function pwmLimit(wave: Waveform)
{
  return generator_pwm(wave.frequencyHz, wave.dutyPercent, wave.riseSeconds, wave.fallSeconds);
}

export function canSum(wave: Waveform)
{
  return generator_sum(carrier(wave));
}

export function minimumBurstPeriod(wave: Waveform)
{
  return generator_minimum_period(wave.burstCycles, wave.frequencyHz);
}

export function editGenerator(settings: GeneratorSettings, edit: ChannelEdit): GeneratorSettings
{
  const channels: GeneratorSettings["channels"] = [...settings.channels];
  const index = edit.channel - 1;
  // The carrier rules need only the count. Keep potentially large sample buffers in place.
  const { samples: original, ...wave } = channels[index];
  const { samples = original, ...patch } = edit.patch;
  const command = JSON.stringify({ wave, patch, points: samples.length });
  channels[index] = { ...JSON.parse(generator_edit(command)), samples };
  return { ...settings, channels };
}
