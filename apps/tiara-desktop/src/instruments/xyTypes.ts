export interface XYSettings
{
  axis: "signal" | "time";
  mode: "momentary" | "average" | "rms";
  window: number;
  sampleRateHz: number;
  xPerDiv: number;
  yPerDiv: number;
  xOffset: number;
  yOffset: number;
  cursors: { enabled: boolean; xDiv: number[]; yDiv: number[] };
}

export interface XYPoint { atPs: number; x: number; y: number }
export interface XY { settings: XYSettings; paused: boolean; points: XYPoint[] }
