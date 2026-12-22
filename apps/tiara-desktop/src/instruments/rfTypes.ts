export interface RFSettings
{
  frequencyHz: number;
  levelDbm: number;
  modulation: "am" | "fm" | "pm" | "pulse";
  modulationEnabled: boolean;
  modulationHz: number;
  depthPercent: number;
  deviationHz: number;
  phaseDegrees: number;
  sweep: boolean;
  stopHz: number;
  sweepSeconds: number;
}

export interface RFSource { settings: RFSettings; enabled: boolean; frequencyHz: number | null }
