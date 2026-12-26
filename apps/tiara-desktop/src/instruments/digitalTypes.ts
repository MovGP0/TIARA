import type { Terminal } from "./types";
import type { SerialEvent, SerialSettings } from "./serialTypes";

export interface Lane
{
  enabled: boolean;
  kind: "data" | "clock" | "counter" | "low" | "high" | "alternating" | "prbs8" | "prbs16" | "prbs32";
  bits: string;
}

export type PatternProtocol =
  | { kind: "lanes" }
  | { kind: "rs232"; tx: number; dataBits: number; parity: "none" | "odd" | "even" | "fixed0" | "fixed1"; stopHalves: number }
  | { kind: "spi"; clock: number; data: number; cs: number; cpol: boolean; cpha: boolean; csHigh: boolean; lsbFirst: boolean; frameBytes: number }
  | { kind: "i2c"; clock: number; data: number; address: number | null; read: boolean }
  | { kind: "parallel"; clock: number; phase: number; msbFirst: boolean; mask: number | null; triState: number };
export interface PatternMemory { words: Record<number, number>; offset: number; count: number }
export interface Pod
{
  bank: "digital" | "analog";
  digitalOn: boolean;
  analogOn: boolean;
  digitalV: number;
  analogV: number;
  rs232V: number;
}

export const defaultPod: Pod = {
  bank: "digital", digitalOn: true, analogOn: true, digitalV: 3.3, analogV: 3.3, rs232V: 3.3,
};
export type PatternSchedule = { kind: "auto"; intervalSeconds: number } | { kind: "burst"; source: "internal" | "external" | "manual" };

export interface PatternSettings
{
  clockHz: number;
  length: number;
  repeats: number;
  lanes: Lane[];
  memory?: PatternMemory;
  protocol?: PatternProtocol;
  schedule?: PatternSchedule;
  pod?: Pod;
}

export function activeOutput(settings: PatternSettings, i: number)
{
  const protocol = settings.protocol;
  switch (protocol?.kind)
  {
    case "parallel": return i === 16 + protocol.clock || settings.lanes[i]?.enabled;
    case "rs232": return i === protocol.tx;
    case "spi": return i === protocol.cs || i === protocol.clock || i === protocol.data;
    case "i2c": return i === protocol.clock || i === protocol.data;
    default: return settings.lanes[i]?.enabled;
  }
}

export interface LogicChannel
{
  enabled: boolean;
  label: string;
  group: number;
  thresholdVolts: number;
}

export interface LogicTiming
{
  falling: boolean;
  second: number;
  secondFalling: boolean;
  comparison: "less" | "greater" | "inside" | "outside";
  lowerPs: number;
  upperPs: number;
  count: number;
}

export interface LogicSettings
{
  serial?: SerialSettings;
  channels: LogicChannel[];
  secondsPerDiv: number;
  positionDiv: number;
  trigger: {
    kind: "auto" | "rising" | "falling" | "pattern" | "patternEdge" | "pulse" | "duration"
      | "timeout" | "nthEdge" | "delay" | "setup" | "hold" | "setupHold";
    source: number; pattern: string; timing?: LogicTiming;
  };
  cursors: { enabled: boolean; timeDiv: number[] };
}

export interface Transition
{
  atPs: number;
  level: "low" | "high" | "dontCare" | "highImpedance";
}

export interface LogicCapture
{
  events?: SerialEvent[];
  startPs: number;
  endPs: number;
  triggerPs: number | null;
  channels: Transition[][];
  buses: { group: number; words: { atPs: number; bits: string }[] }[];
}

export interface EditableInput { net: number; name: string; terminal: Terminal }
export interface Pattern { settings: PatternSettings; running: boolean; events?: number[] }
export interface Analyzer { settings: LogicSettings; mode: "run" | "stop" | "single"; capture: LogicCapture | null }
