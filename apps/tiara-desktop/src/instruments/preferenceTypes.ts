/** Matches the device-owned settings accepted by instrument_preferences. */
export type ImpedanceSettings = { mode: "resistance" } | { mode: "impedance"; frequencyHz: number };
export type MeterSettings = { mode: "dc" | "acRms" | "frequency" | "totalRms" };
export type MeterTrigger = { speed: "slow" | "middle" | "fast"; intervalMs: number; count?: number };
export type MultimeterSettings = {
  mode: "dcVolts" | "acVolts" | "dcAmperes" | "acAmperes" | "resistance" | "continuity" | "kelvin" | "capacitance"
    | "frequency" | "period" | "diode";
  secondary?: MultimeterSettings["mode"];
  acFilter?: boolean;
  trigger?: MeterTrigger;
  continuityOhms?: number;
  readingHold?: "0.01%" | "0.1%" | "1%" | "10%";
  ideal?: boolean;
  dcHighRange?: "200mV" | "2V" | "20V" | "200V" | "1000V";
};

export interface LcrProfile
{
  preferredLimit?: { type: "factory" | "user"; value: number };
  defaults?: Record<"impedance" | "inductance" | "capacitance" | "resistance", Pick<LcrProfile["settings"], "model" | "secondary">>;
  settings: {
    function: "auto" | "impedance" | "inductance" | "capacitance" | "resistance" | "esr" | "dcr";
    frequency: "hz100" | "hz120" | "khz1" | "khz10" | "khz100";
    model: "series" | "parallel";
    secondary: "dissipation" | "quality" | "phase";
  };
  representation: "component" | "rectangular" | "polar";
  angle: "deg" | "rad" | "gon";
  threshold: number;
  limits: readonly { low: number; high: number }[];
}

export interface Controls
{
  voltmeter: { mode: Exclude<MeterSettings["mode"], "totalRms">; ideal?: boolean };
  ammeter: MeterSettings;
  impedance: ImpedanceSettings;
  lcr: LcrProfile;
  oscilloscope: import("./scopeTypes").ScopeSettings;
  generator: import("./generatorTypes").GeneratorSettings;
  pattern: import("./digitalTypes").PatternSettings;
  analyzer: import("./digitalTypes").LogicSettings;
  rf: import("./rfTypes").RFSettings;
  spectrum: import("./spectrumTypes").SpectrumSettings;
  xy: import("./xyTypes").XYSettings;
  signal: import("./signalTypes").SignalSettings;
  network: import("./networkTypes").NetworkSettings;
  supply: import("./powerTypes").SupplySettings;
  load: import("./powerTypes").LoadSettings;
  multimeter: MultimeterSettings;
}

export type Device = keyof Controls;
export type PreferenceKey<D extends Device> = { device: D; slot: number };
export type Profile<D extends Device> = { device: D; settings: Controls[D] };
export type PreferenceRecord<D extends Device> = { version: 1; slot: number; revision: number; profile: Profile<D> };
export type PreferenceAction<D extends Device> =
  | { type: "read"; key: PreferenceKey<D> }
  | { type: "save"; key: PreferenceKey<D>; revision: number; profile: Profile<D> }
  | { type: "reset"; key: PreferenceKey<D>; revision: number };

export type PreferencesPort = <D extends Device>(action: PreferenceAction<D>) => Promise<PreferenceRecord<D>>;
