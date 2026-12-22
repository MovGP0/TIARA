export interface SupplyChannel
{
  volts: number;
  currentLimit: number;
  ovpVolts: number | null;
  ocpAmperes: number | null;
}
export interface SupplySettings { channels: SupplyChannel[] }
export interface PowerReading
{
  state: "off" | "open" | "waiting" | "cv" | "cc" | "tripped";
  volts: number;
  amperes: number;
  watts: number;
  ohms: number | null;
  trip: null | "ovp" | "ocp" | "reverse";
}

export type PowerDevice = "supply";
export type PowerSettings = SupplySettings;
export interface Power<T extends PowerSettings = PowerSettings>
{
  settings: T;
  enabled: boolean[];
  readings: PowerReading[];
}
export type PowerControl = "reset" | { settings: PowerSettings } |
  { output: { channel: number; enabled: boolean } } | { all: boolean };
