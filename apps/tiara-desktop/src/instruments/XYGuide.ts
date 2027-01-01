import { frequencyRatios, interceptPhase, lissajous, type FrequencyRatio } from "./xyLissajous";
import type { XYSettings } from "./xyTypes";

export type { FrequencyRatio };

export function legend(ratio: FrequencyRatio) {
  return [0, 45, 90, 135, 180, 225, 270, 315].map(angle =>
    lissajous(ratio, angle).map(({ x, y }) => (x * 42).toFixed(2) + "," + (-y * 42).toFixed(2)).join(" "));
}

export function guideModel(settings: XYSettings, ratio: FrequencyRatio, legend: string[]) {
  const result = interceptPhase(settings, ratio);
  return { ratio, ratios: frequencyRatios, legend, hint: typeof result === "string" ? result : null,
    answer: typeof result === "string" ? null : "|Y A / Y B| = " + Number(result.fraction.toPrecision(5)) + " · " +
      (result.rising === 90 ? "±90°" : "Rising tilt " + Number(result.rising.toFixed(2)) +
        "° · Falling tilt " + Number(result.falling.toFixed(2)) + "°"),
  };
}
