export type Mode = "single" | "temperatureStepping" | "parameterStepping" | "worstCase" | "monteCarlo";
export interface ModeSettings
{
  mode: Mode;
  temperatureStart: string; temperatureEnd: string; temperatureCases: string;
  temperatureSeparateViews: boolean; sweepType: "linear" | "logarithmic" | "list";
  stepping: "combinational" | "parallel"; parameterSeparateViews: boolean;
  worstCaseCases: string; worstCaseDrawNominal: boolean; worstCaseMethod: "stochastic" | "analytic";
  monteCarloPopulation: string; monteCarloCases: string; monteCarloDrawNominal: boolean;
}
export interface AnalysisModeInfo
{
  session: string; revision: number; settings: ModeSettings; list: string[] | null;
  helpAvailable: boolean; runtimeNotice: string;
}
export type ListCommand = "add" | "remove" | "clear" | "accept" | "cancel";
export type AnalysisModeAction = { type: "open" }
  | { type: "accept" | "listOpen"; session: string; revision: number; settings: ModeSettings }
  | { type: "cancel"; session: string; revision: number }
  | { type: "list"; session: string; revision: number; command: ListCommand; edits: string[] };
