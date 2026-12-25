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

export function triggerInputs(trigger: Trigger)
{
  const c = trigger.condition;
  const source = [trigger.source];
  if (c?.kind === "pattern") { return c.bits.flatMap((bit, i) => bit === "ignore" ? [] : [i]); }
  if (c?.kind === "delay") { return [...source, c.other]; }
  if (c?.kind === "setupHold") { return [...source, c.data]; }
  if (c?.kind !== "bus") { return source; }
  const b = c.bus;
  const inputs = b.protocol === "parallel" ? [...b.bits, b.clock] :
    "input" in b ? [b.input] : [b.clock, b.data, b.protocol === "spi" ? b.select : null];
  return [...(c.on.event === "observe" ? source : []), ...inputs.flatMap(i => i ? [i.channel] : [])];
}

const input = (channel: number): Input => ({ channel, threshold: 1.65 });
export function newBus(protocol: Bus["protocol"]): Bus
{
  switch (protocol) {
    case "parallel": return { protocol, clock: null, edge: "rising", bits: [input(0),input(1),null,null] };
    case "uart": return { protocol, input: input(0), tx: false, inverted: false, baud: 9600, width: 8, lsb: true, parity: "none", stop: 1 };
    case "i2c": return { protocol, clock: input(0), data: input(1) };
    case "spi": return { protocol, clock: input(0), data: input(1), select: input(2), activeLow: true, idle: 0.001, edge: "rising", width: 8, lsb: false };
    case "can": return { protocol, input: input(0), signal:"transceiver", baud: 50000, position: 0.75 };
  }
}

export function newCondition(kind: Condition["kind"], source: number, time: number): Condition
{
  const timing: Timing = { test: "less", upper: time };
  const band = { low: 0.3, high: 2.7 };
  switch (kind) {
    case "edge": return { kind };
    case "pulse": return { kind, timing };
    case "slope": return { kind, ...band, timing };
    case "pattern": return { kind, bits: ["high","ignore","ignore","ignore"], levels: [1.65,1.65,1.65,1.65], timing: null };
    case "timeout": return { kind, seconds: time };
    case "runt": return { kind, ...band, timing: null };
    case "window": return { kind, ...band, event: "enter", seconds: time };
    case "delay": return { kind, other: (source+1)%4, level: 0, edge: "rising", timing };
    case "setupHold": return { kind, data: (source+1)%4, level: 0, setup: time, hold: time };
    case "nth": return { kind, idle: time, count: 2 };
    case "video": return { kind, standard: "ntsc", rate: 30, sync: "all", line: 1 };
    case "bus": return { kind, bus: newBus("parallel"), on: { event: "observe" } };
  }
}
