import type { RecorderControl, RecorderReport } from "./power_supply/SupplyRecorder";
import type { Tick } from "./powerClock";
import type { Monitor, MonitorStatus } from "./power_supply/SupplyMonitor";
import type { TriggerLine, TriggerStatus } from "./power_supply/SupplyTrigger";
import type { LoadProgram, LoadTest, ProgramStatus, TestStatus, TriggerSource } from "./loadTypes";
import type { WaveformControl, WaveformPanel } from "./electronic_load/LoadWaveform";

export interface SupplyChannel
{
  volts: number;
  currentLimit: number;
  ovpVolts: number | null;
  ocpAmperes: number | null;
}
export interface Tracking { mode: "independent" | "synchronous"; channels: [boolean, boolean]; output: boolean }
export interface TimerGroup { volts: number; currentLimit: number; seconds: number }
export interface TimerProgram { groups: TimerGroup[]; cycles: number | null; end: "last" | "off" }
export interface TimerCursor
{
  enabled: boolean;
  group: number | null;
  cycle: number;
  nextPs: Tick | null;
  stop: "finished" | "interrupted" | "protection" | null;
}
export interface DelayGroup { enabled: boolean; seconds: number }
export interface DelayCondition { quantity: "voltage" | "current" | "power"; comparison: "below" | "above"; value: number }
export interface Delay { groups: DelayGroup[]; cycles: number | null; end: "on" | "off" | "last"; condition: DelayCondition | null }
export interface DelayCursor extends Omit<TimerCursor, "stop"> { stop: TimerCursor["stop"] | "condition" }
export interface SupplySettings
{
  channels: SupplyChannel[];
  tracking?: Tracking;
  programs?: (TimerProgram | null)[];
  delays?: (Delay | null)[];
  monitors?: (Monitor | null)[];
  triggers?: (TriggerLine | null)[];
}
export interface LoadSettings
{
  mode: "cc" | "cv" | "cr" | "cp";
  amperes: number;
  volts: number;
  ohms: number;
  watts: number;
  ovpVolts: number | null;
  ocpAmperes: number | null;
  oppWatts: number | null;
  dynamic: boolean;
  highAmperes: number;
  lowSeconds: number;
  highSeconds: number;
  slewAmperesPerSecond: number;
  range?: "auto" | "low" | "high";
  staticSlew?: number | null;
  vonVolts?: number;
  vonLatch?: boolean;
  remoteSense?: boolean;
  program?: LoadProgram;
  test?: LoadTest | null;
}
export interface PowerReading
{
  state: "off" | "open" | "waiting" | "armed" | "short" | "cv" | "cc" | "cp" | "cr" | "limited" | "tripped";
  volts: number;
  amperes: number;
  watts: number;
  ohms: number | null;
  trip: null | "ovp" | "ocp" | "opp" | "reverse";
}

export type PowerDevice = "supply" | "load";
export type PowerSettings = SupplySettings | LoadSettings;
export interface Power<T extends PowerSettings = PowerSettings>
{
  settings: T;
  enabled: boolean[];
  readings: PowerReading[];
  applied?: SupplyChannel[];
  timers?: TimerCursor[];
  delayers?: DelayCursor[];
  recorder?: RecorderReport;
  monitors?: MonitorStatus[];
  triggers?: TriggerStatus[];
  program?: ProgramStatus;
  test?: TestStatus;
  short?: boolean;
  waveform?: WaveformPanel;
}
export type PowerControl = "reset" | { clockPaused: boolean } | { advancePs: Tick } |
  { settings: PowerSettings } | { timer: { channel: number; enabled: boolean } } |
  { output: { channel: number; enabled: boolean } } | { all: boolean } | { trigger: TriggerSource } |
  { delayer: { channel: number; enabled: boolean } } | { recorder: RecorderControl } |
  { short: boolean } | { display: WaveformControl };

export function follows(tracking: Tracking | undefined, index: number)
{
  return index < 2 && !!tracking?.channels[1 - index] && !tracking.channels[index];
}

// A recompiled circuit loses its previous simulation clock. Never rearm a
// sequence or energize the follower of an interrupted/tripped output.
export function restoreOutput(panel: Pick<Power, "settings" | "enabled" | "timers" | "delayers" | "short">, i: number)
{
  if (!panel.enabled[i] || panel.timers?.[i].enabled || panel.delayers?.[i].enabled) { return false; }
  if (!("channels" in panel.settings))
  {
    return !panel.short && !panel.settings.dynamic && !panel.settings.program?.list && !panel.settings.test;
  }
  if (i === 2) { return true; }
  const { tracking } = panel.settings;
  if (!tracking?.channels.some(Boolean)) { return true; }
  if (panel.timers?.[1 - i].enabled || panel.delayers?.[1 - i].enabled) { return false; }
  return !tracking.output || (!follows(tracking, i) && panel.enabled[1 - i]);
}
