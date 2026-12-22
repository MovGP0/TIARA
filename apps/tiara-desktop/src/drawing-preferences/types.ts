export type DrawingType = "linearLinear" | "logarithmicLinear" | "bode" | "amplitudeAndPhase" | "fourier";
export interface DrawingControls
{
  drawingType: DrawingType;
  parameterUnit: string;
  resultUnit: string;
  parameterName: string;
  resultName: string;
  leftLimit: string;
  rightLimit: string;
  subdivisions: string;
}
export interface DrawingPreferencesInfo
{
  session: string;
  controls: DrawingControls;
  choices: { value: DrawingType; label: string }[];
  limitsEnabled: boolean;
}
export type DrawingPreferencesAction =
  | { type: "mode"; value: DrawingType }
  | { type: "defaults" }
  | { type: "accept"; controls: DrawingControls }
  | { type: "cancel" };
export interface DrawingPreferencesReply { info: DrawingPreferencesInfo | null; error: string | null }
