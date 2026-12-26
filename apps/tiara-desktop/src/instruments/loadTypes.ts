import type { Tick } from "./powerClock";

export type TriggerSource = "manual" | "bus" | "digital";
export type Step = { value: number; dwellSeconds: number; slewAmperesPerSecond: number | null };
export type StepList = { steps: Step[]; cycles: number | null; end: "off" | "hold" };
export interface LoadProgram
{
  kind: "continuous" | "pulsed" | "toggled";
  fallAmperesPerSecond: number | null;
  trigger: TriggerSource;
  list: StepList | null;
}
export interface ProgramStatus
{
  state: "idle" | "armed" | "running" | "holding";
  step: number | null;
  cycle: number | null;
  level: "a" | "b" | null;
  value: number | null;
}
export type LoadTest =
  | { kind: "factory"; mode: "cc" | "cv"; value: number; minimum: number; maximum: number;
      passTip: boolean; failTip: boolean; passSound: boolean; failSound: boolean }
  | { kind: "ocp" | "opp"; delaySeconds: number; start: number; step: number; stepSeconds: number;
      tripVolts: number; minimum: number; maximum: number; timeoutSeconds: number }
  | { kind: "battery"; amperes: number; stopVolts: number | null; stopSeconds: number | null; stopMah: number | null }
  | { kind: "charger"; amperes: number; volts: number };
export interface TestStatus
{
  phase: "idle" | "waiting" | "delay" | "running" | "cc" | "cv" | "stopped";
  reason: "pass" | "below" | "above" | "timeout" | "voltage" | "time" | "capacity" | "interrupted" | "protection" | null;
  elapsedSeconds: number;
  elapsedPs?: Tick;
  mah: number;
  target: number | null;
  measured: number | null;
}
