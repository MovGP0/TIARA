export interface SteadyStateDraft
{
  values: [string, string, string, string];
  transientControl: "calculateOperatingPoint" | "useInitialConditions" | "zeroInitialValues";
  drawExcitation: boolean;
  integrationMethod: "trapezoidal" | "gear";
  integrationOrder: number;
  method: "transient" | "finiteDifferenceJacobian" | "broydenUpdateJacobian";
  options?: OptionsDraft;
}
export interface OptionsDraft { values: [string, string, string, string, string, string, string] }
export interface SteadyStateInfo
{
  session: string;
  main: SteadyStateDraft;
  options: OptionsDraft | null;
  mainFields: { caption: string; unit: string }[];
  optionFields: { caption: string; unit: string }[];
  orders: number[];
  error: string | null;
}
export type SteadyStateAction =
  | { type: "open" }
  | { type: "openOptions" | "accept" | "cancel"; session: string; main: SteadyStateDraft }
  | { type: "acceptOptions"; session: string; options: OptionsDraft }
  | { type: "cancelOptions"; session: string };
export interface SteadyStateReply { info: SteadyStateInfo | null; request: SteadyStateDraft | null }
