import type { Terminal } from "./types";
import type { SerialEvent, SerialSettings } from "./serialTypes";

export interface Lane
{
  enabled: boolean;
  kind: "data" | "clock" | "counter" | "low" | "high";
  bits: string;
}

export interface PatternSettings
{
  clockHz: number;
  length: number;
  repeats: number;
  lanes: Lane[];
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
export interface Pattern { settings: PatternSettings; running: boolean }
export interface Analyzer { settings: LogicSettings; mode: "run" | "stop" | "single"; capture: LogicCapture | null }
