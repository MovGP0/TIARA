import type { Capture } from "./scopeTypes";

export interface Screen
{
  zoom: number;
  anchor: "Center" | "Trigger" | "Left" | "Right";
  pan: number;
  main: boolean;
  sideXY: boolean;
  mathPane: boolean;
  table: boolean;
  height: number;
  grid: "Full" | "Axes" | "None";
  dots: boolean;
  intensity: number;
  scales: boolean;
  persistence: number;
  grade: boolean;
}

export const standardScreen: Screen = {
  zoom: 1, anchor: "Center", pan: 0, main: true, sideXY: false, mathPane: false,
  table: false, height: 180, grid: "Full", dots: false, intensity: 1, scales: true, persistence: 0, grade: true,
};

export function zoomRange(capture: Capture | null | undefined, screen: Screen): [number, number] | undefined
{
  if (!capture || screen.zoom <= 1 || capture.timesSeconds) { return; }
  const last = (capture.channels.find(Boolean)?.volts.length ?? 0) - 1;
  if (last < 2) { return; }
  const width = Math.max(1, Math.round(last / screen.zoom));
  const trigger = capture.triggerSeconds === null ? last / 2 :
    (capture.triggerSeconds - capture.startSeconds) / capture.stepSeconds;
  const center = { Trigger: trigger, Center: last / 2, Left: width / 2, Right: last - width / 2 }[screen.anchor];
  const start = Math.min(last - width, Math.max(0, Math.round(center - width / 2 + last * screen.pan / 100)));
  return [start, start + width];
}
