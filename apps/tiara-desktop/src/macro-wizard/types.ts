import type { ModelPreview } from "../types";
export interface MacroChoice { name: string; terminals: string[]; optionalTerminals: [string, string][]; defaults: string; line: number; endLine: number }
export interface MacroSource { token: string; file: string; text: string; choices: MacroChoice[]; canEmbed: boolean; schematic: boolean }
export interface MacroShape { device: string; pins: string[] }
export interface MacroPin { name: string; terminal: number }
export interface MacroSpec { token: string; choice: number; name: string; embed: boolean; device: string | null; pins: MacroPin[] }
export interface WizardProps {
  onBrowse: () => Promise<MacroSource | null>;
  onShapes: (token: string, choice: number) => Promise<MacroShape[]>;
  onPreview: (spec: MacroSpec) => Promise<ModelPreview>;
  onFinish: (spec: MacroSpec) => Promise<boolean>;
  onCancel: () => void;
}
