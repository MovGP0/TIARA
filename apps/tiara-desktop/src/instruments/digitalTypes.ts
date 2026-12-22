import type { Terminal } from "./types";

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

export interface EditableInput { net: number; name: string; terminal: Terminal }
export interface Pattern { settings: PatternSettings; running: boolean }
