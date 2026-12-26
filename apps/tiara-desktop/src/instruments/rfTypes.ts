export type RFWave = "sine" | "square";
export type RFEvent = "key" | "bus" | { triggerIn: boolean } | { pulseIn: boolean };
export interface RFPoint { frequencyHz: number; levelDbm: number; dwellSeconds: number }
export interface RFProgram
{
  manner: "frequency" | "level" | "both";
  down: boolean;
  triangle: boolean;
  sequence: { type: "step"; points: number; dwellSeconds: number; stopDbm: number; logarithmic: boolean }
    | { type: "list"; rows: RFPoint[] };
}
export interface RFAnalog
{
  waveform: RFWave;
  external: { waveform: RFWave; frequencyHz: number; voltsPp: number; offsetVolts: number; coupling: "ac" | "dc" } | null;
}
export interface RFPulse
{
  external: boolean;
  periodSeconds: number;
  widthSeconds: number;
  trigger: "auto" | "external" | "gate" | "key" | "bus";
  delaySeconds: number;
  inverse: boolean;
  output: boolean;
}
export interface RFPulseStatus { triggerIn: boolean; pulseIn: boolean; gate: boolean; output: boolean | null }

export interface RFSettings
{
  frequencyHz: number;
  levelDbm: number;
  modulation: "am" | "fm" | "pm" | "pulse";
  modulationEnabled: boolean;
  modulationHz: number;
  depthPercent: number;
  deviationHz: number;
  phaseDegrees: number;
  sweep: boolean;
  stopHz: number;
  sweepSeconds: number;
  program?: RFProgram | null;
  analog?: RFAnalog;
  pulse?: RFPulse;
}

export interface RFSource
{
  settings: RFSettings;
  enabled: boolean;
  frequencyHz: number | null;
  levelDbm?: number | null;
  point?: number | null;
  pulse?: RFPulseStatus | null;
}
