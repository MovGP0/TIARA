import type { AcTransferSettings, AnalysisStatus, DcTransferSettings, TransientSettings } from "../analysis";
import type { NoiseSettings } from "../noise-analysis/types";

export const batchAnalyses = {
  transient: "Transient", acTransfer: "AC Transfer", dcTransfer: "DC Transfer", noise: "Noise",
} as const;
export type BatchAnalysis = keyof typeof batchAnalyses;
export interface BatchSettings
{
  transient: TransientSettings;
  acTransfer: AcTransferSettings;
  dcTransfer: DcTransferSettings;
  nestedEnabled: boolean;
  noise: NoiseSettings;
  included: Record<BatchAnalysis, boolean>;
}
export interface BatchDialogInfo { session: string; settings: BatchSettings; sources: string[]; helpAvailable: boolean }
export interface BatchIssue { analysis: BatchAnalysis; message: string }
export interface BatchReport { status: AnalysisStatus; issues: BatchIssue[] }
