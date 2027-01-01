import { scope_trigger_inputs, scope_new_bus, scope_new_condition } from "../wasm.ts";
export type Slope = "rising" | "falling" | "either";
export type PatternBit = "ignore" | "high" | "low" | "rising" | "falling";
export type Timing = { test: "less" | "greater" | "inside" | "outside"; lower?: number; upper?: number };
export const rates = {
  ntsc: [30], pal: [25], p480: [60], p576: [50], p720: [60,50,30,25,24], p1080: [60,50,30,25,24], i1080: [60,50],
};
export const lines = { ntsc: 525, pal: 625, p480: 525, p576: 625, p720: 750, p1080: 1125, i1080: 1125 };
export type Input = { channel: number; threshold: number };
export type Bus =
  | { protocol: "parallel"; bits: (Input | null)[]; clock: Input | null; edge: Slope }
  | { protocol: "uart"; input: Input; tx: boolean; inverted: boolean; baud: number; width: number; lsb: boolean; parity: "none"|"odd"|"even"; stop: number }
  | { protocol: "spi"; clock: Input; data: Input; select: Input | null; activeLow: boolean; idle: number; edge: Slope; width: number; lsb: boolean }
  | { protocol: "i2c"; clock: Input; data: Input }
  | { protocol: "can"; input: Input; signal: "high"|"low"|"transceiver"|"differential"; baud: number; position: number };
export type BusMatch = { event: string; address?: number; id?: number; remote?: boolean; extended?: boolean; value?: number; mask?: number };
export interface Decoded {
  startSeconds: number; endSeconds: number; kind: string; value: number | null;
  id: number | null; extended: boolean; bytes: number[]; ack: boolean | null; error: string | null;
}
export type Condition =
  | { kind: "edge" }
  | { kind: "pulse"; timing: Timing }
  | { kind: "slope"; low: number; high: number; timing: Timing }
  | { kind: "pattern"; bits: PatternBit[]; levels: number[]; timing: Timing | null }
  | { kind: "timeout"; seconds: number }
  | { kind: "runt"; low: number; high: number; timing: Timing | null }
  | { kind: "window"; low: number; high: number; event: "enter"|"exit"|"dwell"; seconds: number }
  | { kind: "delay"; other: number; level: number; edge: Slope; timing: Timing }
  | { kind: "setupHold"; data: number; level: number; setup: number | null; hold: number | null }
  | { kind: "nth"; count: number; idle: number }
  | { kind: "video"; standard: keyof typeof rates; rate: number; sync: "all"|"line"|"even"|"odd"; line: number }
  | { kind: "bus"; bus: Bus; on: BusMatch };

export interface Trigger {
  source: number; slope: Slope; levelVolts: number; auto: boolean;
  coupling?: "dc" | "ac" | "lowReject" | "highReject";
  noiseReject?: boolean; holdoffSeconds?: number; condition?: Condition;
}

export const triggerInputs: (trigger: Trigger) => number[] = scope_trigger_inputs;
export const newBus = (protocol: Bus["protocol"]): Bus => JSON.parse(scope_new_bus(protocol));
export const newCondition = (kind: Condition["kind"], source: number, time: number): Condition =>
  JSON.parse(scope_new_condition(kind, source, time));
