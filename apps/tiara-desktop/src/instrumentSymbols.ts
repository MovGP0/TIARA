import catalogue from "../../../glyph/symbols/instruments.json" with { type: "json" };
import type { Device } from "./instruments/preferenceTypes";

type BenchKind = keyof typeof catalogue.symbols;
type MeterKind = "Voltmeter" | "Ammeter" | "Ohmmeter" | "ImpedanceMeter";
export type InstrumentKind = MeterKind | BenchKind;

export const instrumentDevices = {
  Voltmeter: "voltmeter",
  Ammeter: "ammeter",
  Ohmmeter: "impedance",
  ImpedanceMeter: "impedance",
  LcrMeter: "lcr",
  Multimeter: "multimeter",
  Oscilloscope: "oscilloscope",
  XYRecorder: "xy",
  FunctionGenerator: "generator",
  PowerSupply: "supply",
  ElectronicLoad: "load",
  LogicAnalyzer: "analyzer",
  PatternGenerator: "pattern",
  RFGenerator: "rf",
  SignalAnalyzer: "signal",
  SpectrumAnalyzer: "spectrum",
  NetworkAnalyzer: "network",
} as const satisfies Record<InstrumentKind, Device>;

export function instrumentDevice(kind: string): Device | undefined
{
  return Object.hasOwn(instrumentDevices, kind) ? instrumentDevices[kind as InstrumentKind] : undefined;
}

export const benchPalette = (Object.keys(catalogue.symbols) as BenchKind[]).map(kind =>
{
  const { name, summary } = (kind === "Multimeter" || kind === "ElectronicLoad" || kind === "PowerSupply" || kind === "RFGenerator" || kind === "FunctionGenerator" ? catalogue.placements[kind] : catalogue.symbols[kind]).instrument;
  return { kind, name, measurement: summary, value: kind === "LcrMeter" ? "1k" : "" };
});
