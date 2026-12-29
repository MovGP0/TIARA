import type { ModelPreview } from "../types";
export const hdlNames = { vhdl: "VHDL", verilog: "Verilog" } as const;
export interface MacroChoice { name: string; terminals: string[]; optionalTerminals: [string, string][]; defaults: string; line: number; endLine: number }
export interface MacroSource {
  token: string;
  file: string;
  text: string;
  /** One flag per scalar port in declaration order, for the selected HDL only. */
  vhdlInputs?: boolean[];
  verilogInputs?: boolean[];
  choices: MacroChoice[];
  canEmbed: boolean;
  mustEmbed: boolean;
  schematic: boolean;
  current: boolean;
  members: string[];
  member: number | null;
}
export type MacroRequest =
  | { kind: "file" | "current" }
  | { kind: "web"; url: string }
  | { kind: "member"; token: string; index: number };
export interface MacroShape { device: string; pins: string[]; library?: string | null; functions?: string[] }
export interface MacroPropertiesSpec {
  token: string;
  name: string;
  label: string;
  parameters: string;
  vhdl?: string;
  verilog?: string;
  embed: boolean;
  /** null keeps the current symbol, an empty string requests an automatic symbol. */
  device: string | null;
  library?: string | null;
}
export interface MacroPropertiesDraft extends Omit<MacroPropertiesSpec, "embed" | "device"> {
  spice?: string;
  defaults: string;
  source: string;
  storage: "linked" | "embedded" | "unresolved" | "schematic" | "block" | keyof typeof hdlNames;
  shape: string;
  shapes: MacroShape[];
  preview: ModelPreview;
}
export interface MacroPin { name: string; terminal: number }
export interface MacroSpec { token: string; member?: number; choice: number; name: string; embed: boolean; device: string | null; library?: string | null; pins: MacroPin[] }
export interface WizardProps {
  onSource: (request: MacroRequest) => Promise<MacroSource | null>;
  onShapes: (token: string, choice: number) => Promise<MacroShape[]>;
  onPreview: (spec: MacroSpec) => Promise<ModelPreview>;
  onFinish: (spec: MacroSpec) => Promise<boolean>;
  onCancel: () => void;
}
