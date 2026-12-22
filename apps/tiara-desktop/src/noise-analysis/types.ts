export type NoiseDiagram = "output" | "input" | "total" | "signalToNoise";
export interface NoiseSettings
{
  startFrequency: string;
  endFrequency: string;
  points: string;
  signalAmplitude: string;
  diagrams: NoiseDiagram[];
}
export interface NoiseDialogInfo { session: string; settings: NoiseSettings; helpAvailable: boolean }
