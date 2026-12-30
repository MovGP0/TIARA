import type { Snapshot } from "../types";

export type OptionsPage = "analogSimulation" | "digitalSimulation" | "diagram" | "miscellaneous" | "erc";
export type IntegrationMethod = "trapezoidal" | "gear";
export type DelayMode = "default" | "always" | "ideal";
export type NonlinearSolver = "newtonRaphson" | "newtonRaphsonPwl" | "pwlModelsAndSolver" | "pwlSearch";
export interface Choice<T> { value: T; label: string }
export interface ErcFlags { applyRules: boolean; warnUnconnectedPins: boolean; checkUnconnectedWires: boolean }
export interface AdvancedInfo
{
  tools: [string, string];
  manager: { session: string; paths: string[]; selected: number | null; output: string[]; error: string | null } | null;
  session: string;
  options: { rollbackEnabled: boolean; rollbackSubdivision: number; librarySearchList: string; arduinoPath: string; atmelStudioPath: string };
  subdivision: string;
  subdivisionEnabled: boolean;
  error: string | null;
}
export interface AnalysisOptionsInfo
{
  session: string;
  options: { numericPrecision: number; performance: { acceleration: boolean; maximumThreads?: number; matrixCompilation?: boolean };
    digital: { glitchControlEnabled: boolean; generateSynthesizableCode?: boolean; oldDigitalEngine?: boolean }; erc: ErcFlags };
  page: OptionsPage;
  pages: Choice<OptionsPage>[];
  integrationMethod: IntegrationMethod;
  integrationMethods: Choice<IntegrationMethod>[];
  integrationOrders: number[];
  integrationOrder: number | null;
  delayModes: Choice<DelayMode>[];
  delayMode: DelayMode | null;
  nonlinearSolvers: Choice<NonlinearSolver>[];
  nonlinearSolver: NonlinearSolver | null;
  glitchControlText: string;
  glitchEditorEnabled: boolean;
  glitchToggleEnabled: boolean;
  nonlinearPwlEnabled: boolean;
  accelerationControlsEnabled: boolean;
  threadChoices?: Choice<number>[];
  ercGrid: string[][];
  ercColumns: string[];
  ercRows: string[];
  helpAvailable: boolean;
  error: string | null;
  advanced: AdvancedInfo | null;
  runtimeNotice: string;
}
export type OptionsMessage =
  | { type: "pageChanged"; value: OptionsPage }
  | { type: "glitchControlToggled" | "accelerationToggled" | "matrixCompilationToggled" | "synthesisToggled" | "oldDigitalEngineToggled"; value: boolean }
  | { type: "delayModeChanged"; value: DelayMode }
  | { type: "nonlinearSolverChanged"; value: NonlinearSolver }
  | { type: "integrationMethodChanged"; value: IntegrationMethod }
  | { type: "integrationOrderChanged" | "maximumThreadsChanged"; value: number }
  | { type: "ercCellDoubleClicked"; value: { row: number; column: number } }
  | { type: "ercKeyPressed"; value: { row: number; column: number; key: string } }
  | { type: "ercOptionsChanged"; value: ErcFlags }
  | { type: "resetErcDefaults" };
export type AdvancedMessage = { type: "rollbackToggled"; value: boolean };
export type Folder = "atmel" | "arduino" | "library";
export type LibraryAction = { type: "select"; index: number } | { type: "remove" | "rebuild" | "accept" | "cancel" };
export type AnalysisOptionsAction =
  | { type: "open" }
  | { type: "change"; session: string; message: OptionsMessage }
  | { type: "accept"; session: string; glitch: string; precision: number }
  | { type: "cancel" | "advancedOpen" | "advancedCancel"; session: string }
  | { type: "advancedChange"; session: string; message: AdvancedMessage }
  | { type: "manageLibraries"; session: string; libraries: string }
  | { type: "library"; session: string; action: LibraryAction }
  | { type: "advancedAccept"; session: string; libraries: string; subdivision: string };
export interface AnalysisOptionsReply { info: AnalysisOptionsInfo | null; committed: boolean; document: Snapshot | null }
