import { cursorAxis } from "./xyCursors";
import type { XYSettings } from "./xyTypes";

/** Y frequency : X frequency. Only the Y sine has a starting phase. */
export const frequencyRatios = ["1:1", "2:1", "3:1", "3:2", "4:3", "5:3"] as const;
export type FrequencyRatio = typeof frequencyRatios[number];

export function lissajous(ratio: FrequencyRatio, degrees: number)
{
  const [y, x] = ratio.split(":").map(Number);
  const phase = degrees * Math.PI / 180;
  const steps = 64 * Math.max(x, y);
  return Array.from({ length: steps + 1 }, (_, index) =>
  {
    const t = 2 * Math.PI * index / steps;
    return { x: Math.sin(x * t), y: Math.sin(y * t + phase) };
  });
}

/** The user supplies the ratio, zero-centered intercept and peak amplitudes.
 * The trace alone cannot distinguish which channel leads. */
export function interceptPhase(settings: XYSettings, ratio: FrequencyRatio)
{
  if (settings.axis !== "signal" || !settings.cursors.enabled) { return "inactive"; }
  if (ratio !== "1:1") { return "unequal"; }
  const [x, xPeak] = cursorAxis(settings, "xDiv").values;
  const [intercept, yPeak] = cursorAxis(settings, "yDiv").values;
  if (x !== 0) { return "center"; }
  if (!xPeak || !yPeak) { return "zero"; }
  const fraction = Math.abs(intercept / yPeak);
  if (fraction > 1) { return "range"; }
  const rising = Math.asin(fraction) * 180 / Math.PI;
  return { fraction, rising, falling: 180 - rising };
}
