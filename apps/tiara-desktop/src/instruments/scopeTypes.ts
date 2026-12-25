import { triggerInputs, type Trigger, type Decoded } from "./scopeTrigger";

/** Device-owned settings and samples use SI units. CH1 is source index 0. */
export interface Vertical
{
  enabled: boolean;
  voltsPerDiv: number;
  offsetVolts: number;
  unit?: "V" | "A" | "W" | "U";
  label?: string;
  coupling?: "dc" | "ac" | "ground";
  bandwidthLimit?: boolean;
  loaded?: boolean;
  inverted?: boolean;
  bias?: number;
  probeRatio?: number;
  skewNs?: number;
}

export interface Acquisition
{
  mode: "normal" | "peak" | "average" | "segments" | "roll";
  depth: number;
  averages: number;
  frameLimit: number;
  intervalSeconds: number;
  timeoutSeconds: number;
}

export interface FrameStatus
{
  recording: boolean;
  segmented: boolean;
  selected: number | null;
  settings: ScopeSettings | null;
  reason: string | null;
  times: number[];
  previews: (number[] | null)[][];
  limit: number;
  capacity: number;
}

export interface ScopeSettings
{
  channels: Vertical[];
  acquisition?: Acquisition;
  secondsPerDiv: number;
  positionDiv: number;
  trigger: Trigger;
  cursors: { enabled: boolean; source: number; timeDiv: number[]; voltageDiv: number[] };
}

export interface Trace
{
  volts: number[];
  raw?: number[];
  peaks?: ([number, number] | null)[];
  measurements: {
    minVolts: number; maxVolts: number; peakToPeakVolts: number;
    meanVolts: number; rmsVolts: number; frequencyHz: number | null;
  };
}

export interface Capture
{
  forced?: boolean;
  sourceRanges?: ([number, number] | null)[];
  decoded?: Decoded[];
  startSeconds: number;
  timesSeconds?: number[];
  averaged?: number;
  sourceStepSeconds?: number;
  stepSeconds: number;
  triggerSeconds: number | null;
  channels: (Trace | null)[];
}

export interface Scope
{
  /** Latest raw simulation batch on the independent DVM and counter inputs. */
  monitor?: { sources: boolean[]; atPs: number[]; channels: (number[] | null)[] };
  mode: "run" | "single" | "stop";
  settings: ScopeSettings;
  capture: Capture | null;
  frames?: FrameStatus;
  stored: Capture | null;
}

export type ScopeControl = Scope["mode"] | "force" | "autoSetup" | "store" | "clearStorage" | "reset"
  | "recordFrames" | "stopFrames" | "liveFrame" | "clearFrames" | { selectFrame: number }
  | { settings: ScopeSettings } | { monitor: boolean[] };

export function scopeInputs(settings: ScopeSettings, channels: readonly { number: number }[])
{
  const active = (index: number) => settings.channels[index].enabled && channels.some(c => c.number === index + 1);
  const sources = triggerInputs(settings.trigger);
  return { connected: settings.channels.some((_, i) => active(i)),
    triggered: sources.length > 0 && sources.every(i => channels.some(c => c.number === i + 1)) };
}
