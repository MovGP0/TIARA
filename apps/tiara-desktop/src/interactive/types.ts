import type { AnalysisStatus } from "../analysis";
import type { NodalVoltageReading } from "../nodal-probe";

export type LiveImpedance = Omit<Extract<NodalVoltageReading, { kind: "impedance" }>, "kind" | "frequency">
  & { id: number; frequency: number };

export type InteractiveMode = "dc" | "ac" | "transient" | "transientSingleShot" | "digital";
export interface InteractiveOwner
{
  owner: string;
  epoch: string;
}
export interface InteractiveStatus extends InteractiveOwner
{
  impedances?: LiveImpedance[];
  page: string | null;
  mode: InteractiveMode;
  running: boolean;
  busy: boolean;
  session: string | null;
  notice: string | null;
  analysis: AnalysisStatus;
}
export type InteractiveOperation = "read" | "start" | "tick" | "stop" | "mode";
export interface InteractiveView
{
  status: InteractiveStatus | null;
  operation: InteractiveOperation | null;
  error: string | null;
}
export interface InteractivePort
{
  read(): Promise<InteractiveStatus>;
  start(owner: InteractiveOwner): Promise<InteractiveStatus>;
  stop(owner: InteractiveOwner): Promise<InteractiveStatus>;
  mode(mode: InteractiveMode, owner: InteractiveOwner): Promise<InteractiveStatus>;
  tick(session: string): Promise<InteractiveStatus>;
}
