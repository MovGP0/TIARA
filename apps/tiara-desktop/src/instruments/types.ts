import type { Tick } from "./powerClock";
import type { LcrControl, LcrPanel } from "./lcrTypes";
import type { Scope, ScopeControl, ScopeSettings } from "./scopeTypes";
import type { Generator, GeneratorControl, GeneratorSettings } from "./generatorTypes";
import type { Power, PowerControl, PowerDevice, PowerSettings } from "./powerTypes";
import type { EditableInput } from "./digitalTypes";
import type { BenchBinding, BenchControl, BenchDevice, Panels, Snapshot, addCommand } from "./benchTypes";
import type { Controls, ImpedanceSettings, LcrProfile, MultimeterSettings } from "./preferenceTypes";

export interface QuickMeter {
  id: number;
  device: "voltmeter" | "ammeter";
  positive: string | null;
  reference: string | null;
  branch: string | null;
  error: string | null;
}

export type MeterReading =
  | { type: "open" | "waiting" }
  | { type: "frequency"; hertz: number }
  | { type: "value"; volts: number }
  | { type: "value"; amperes: number };

export interface SchematicMeter {
  id: number;
  supportsDc: boolean;
  connected: boolean;
  settings: ImpedanceSettings | null;
}

export type Mode =
  | { type: "dc" | "transient" | "waveform" | "impedance" | "quick" }
  | { type: "digital"; endSeconds: number; ideal: boolean };

export type Terminal =
  | { type: "wire"; value: number }
  | { type: "pin"; value: { part: number; name: string } }
  | { type: "ground" };

export type Port =
  | { type: "voltage"; leads: [Terminal, Terminal] }
  | { type: "current"; meter: number }
  | { type: "schematicVoltmeter"; meter: number; settings: Controls["voltmeter"] }
  | { type: "schematicAmmeter"; meter: number; settings: Controls["ammeter"] }
  | { type: "schematicLcr"; meter: number; profile: LcrProfile }
  | { type: "schematicImpedance"; meter: number; settings: ImpedanceSettings | null }
  | { type: "drive"; leads: [Terminal, Terminal]; element: { unit: "V" | "A" | "Ohm"; value: number } }
  | { type: "logic"; terminal: Terminal }
  | { type: "impedance"; leads: [Terminal | null, Terminal | null]; frequencyHz: number | null };

export interface Channel { number: number; port: Port }
export type StatisticsControl = "pause" | "resume" | "clear";
export type QuickControl = "cycle" | "clear";
export type QuickStatistics = {
  selected: "maximum" | "minimum" | "average" | "present";
  count: number; minimum: number; maximum: number; average: number;
};
export interface BenchMeter {
  secondary?: BenchMeter["reading"] | null;
  schedule?: { armed: boolean; completed: number; lastReadingPs: Tick | null; secondary?: boolean; nextPs: Tick } | null;
  continuity?: { connected: boolean; testVolts: number };
  statistics?: { count: number; minimum: number; maximum: number; average: number; paused: boolean } | null;
  settings: MultimeterSettings;
  held: boolean;
  reading: { type: "open" | "waiting" } | { type: "value"; value: number; unit: "V" | "A" | "Ω" | "F" | "Hz" | "s" };
}
export interface Target { session: string; revision: string }
export interface Device extends Partial<Panels> {
  instance: string;
  scope?: Scope;
  generator?: Generator;
  meter?: BenchMeter;
  quick?: Reading[];
  supply?: Power;
  load?: Power;
  channels: { number: number; kind: Port["type"]; lcr?: LcrPanel; held?: boolean; units: string[]; frequencyHz: number | null }[];
}

export interface Status {
  editableInputs?: EditableInput[];
  owner: string;
  revision: string;
  session: string | null;
  mode: Mode | null;
  ready: boolean;
  lastPs: Tick | null;
  devices: Device[];
  maxFrames: number;
  maxReadings: number;
  ports: Port["type"][];
}

/** Compact schematic impedance bindings report freshness and stability together. */
type Settlement = { sample?: number; settled?: boolean };
export type Reading = { instance: string; channel: number } & (
  | { type: "voltage"; volts: number }
  | { type: "current"; amperes: number }
  | { type: "voltmeter" | "ammeter"; held: boolean; reading: MeterReading; statistics?: QuickStatistics }
  | { type: "drive"; volts: number; amperes: number }
  | { type: "logic"; level: "low" | "high" | "dontCare" | "highImpedance" }
  | { type: "lcr"; panel: LcrPanel }
  | ({ type: "open" | "short" } & Settlement)
  | ({ type: "finite"; impedance: Quantity; admittance: Quantity } & Settlement)
);
interface Quantity { real: number; imaginary: number; magnitude: number; phase: number }
export interface Frame { atPs: Tick; readings: Reading[] }

export type Action =
  | { type: "status"; owner: string }
  | { type: "start"; owner: string; revision: string; mode: Mode }
  | { type: "stop" | "measure"; target: Target }
  | { type: "add"; target: Target; channels: Channel[] }
  | { type: "addScope"; target: Target; channels: Channel[]; settings: ScopeSettings }
  | { type: "scope"; target: Target; instance: string; control: ScopeControl }
  | { type: "addGenerator"; target: Target; channels: Channel[]; settings: GeneratorSettings }
  | { type: "addMeter"; target: Target; channels: Channel[]; settings: MultimeterSettings }
  | { type: "meter"; target: Target; instance: string; channels: Channel[]; settings: MultimeterSettings }
  | { type: "generator"; target: Target; instance: string; control: GeneratorControl }
  | { type: typeof addCommand[BenchDevice]; target: Target; channels: Channel[]; settings: Snapshot["settings"] }
  | { type: BenchDevice; target: Target; instance: string; control: BenchControl }
  | { type: "addSupply" | "addLoad"; target: Target; channels: Channel[]; settings: PowerSettings }
  | { type: PowerDevice; target: Target; instance: string; control: PowerControl }
  | { type: "advancePower"; target: Target; instance: string; deltaPs: Tick }
  | { type: "acquire"; target: Target; instance: string }
  | { type: "update"; target: Target; instance: string; channels: Channel[] }
  | { type: "lcr"; target: Target; instance: string; channel: number; control: LcrControl }
  | { type: "meterTrigger"; target: Target; instance: string; arm: boolean }
  | { type: "meterStatistics"; target: Target; instance: string; control: StatisticsControl }
  | { type: "quickStatistics"; target: Target; instance: string; channel: number; control: QuickControl }
  | { type: "hold"; target: Target; instance: string; channel: number; hold: boolean }
  | { type: "remove"; target: Target; instance: string }
  | { type: "read"; target: Target; ticks: Tick[] };

export type Reply =
  | { type: "status"; status: Status; added: string | null }
  | { type: "frames"; target: Target; frames: Frame[] }
  | { type: "measurements"; target: Target; readings: Reading[] };

export type InstrumentPort = (action: Action) => Promise<Reply>;

export interface Settings {
  mode: Mode;
  scope?: { initial: ScopeSettings; circuit: string };
  generator?: { initial: GeneratorSettings; circuit: string };
  meter?: { initial: MultimeterSettings; circuit: string };
  power?: { device: PowerDevice; initial: PowerSettings; circuit: string };
  bench?: BenchBinding;
  channels: Channel[];
  paused?: boolean;
  /** Requested maximum spacing between waveform samples. */
  stepPs: number;
  frames: number;
}

export type View =
  | { state: "connecting" | "disconnected" | "paused" | "ended" }
  | { state: "error"; message: string }
  | { state: "live"; device: Device; lastPs?: Tick | null; clockPaused?: boolean; frames: Frame[]; measurements: Reading[]; ended: boolean; editableInputs?: EditableInput[] };
