export interface SupplyChannel
{
  volts: number;
  currentLimit: number;
  ovpVolts: number | null;
  ocpAmperes: number | null;
}
export interface SupplySettings { channels: SupplyChannel[] }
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
}
export interface PowerReading
{
  state: "off" | "open" | "waiting" | "cv" | "cc" | "cp" | "cr" | "limited" | "tripped";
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
}
export type PowerControl = "reset" | { settings: PowerSettings } |
  { output: { channel: number; enabled: boolean } } | { all: boolean };
