import type { TransientSettings } from "../analysis";

export type CoefficientFormat = "cosinePhase" | "complexPhase" | "sineCosine" | "rmsPhase" | "effectiveComponents";
export interface SeriesSettings
{
  startTime: string; baseFrequency: string; samples: string; harmonics: string;
  format: CoefficientFormat; output: string; startingPoint: TransientSettings["startingPoint"];
}
export interface SeriesSource { pageId: string; curve: number }
export interface SeriesDialogInfo { id: string; settings: SeriesSettings; outputs: string[]; sourceName: string | null }
export interface SeriesCalculation { id: string; columns: [string, string]; rows: { harmonic: number; frequency: number; values: [number | null, number | null] }[]; thdPercent: number | null }
export const sampleCounts = ["128", "256", "512", "1024", "2048", "4096", "8192", "16384", "32768", "65536"];
export const formats: [CoefficientFormat, string][] = [["cosinePhase", "D * cos(kwt + fi)"], ["complexPhase", "C * exp(j * (kwt + fi))"], ["sineCosine", "A * cos(kwt) + B * sin(kwt)"], ["rmsPhase", "RMS, fi"], ["effectiveComponents", "Aeff, Beff"]];
