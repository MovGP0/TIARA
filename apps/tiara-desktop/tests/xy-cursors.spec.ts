import { expect, test } from "@playwright/test";
import { crossings, cursorAxis, polarCrossings } from "../src/instruments/xyCursors";
import { interceptPhase, lissajous } from "../src/instruments/xyLissajous";
import type { XYSettings } from "../src/instruments/xyTypes";

const settings: XYSettings = {
  axis: "signal", mode: "momentary", sampleRateHz: 1e6, window: 16,
  xPerDiv: 2, yPerDiv: 4, xOffset: 1, yOffset: -2,
  cursors: { enabled: true, xDiv: [2, -1], yDiv: [0.5, -1.5] },
};

test("XY motion preserves signed separation at either edge, even for reversed and coincident cursors", () =>
{
  const x = cursorAxis(settings, "xDiv");
  expect(x.move(0, x.min, true)).toEqual([-2, -5]);
  expect(x.move(1, x.max, true)).toEqual([5, 2]);
  expect(x.move(1, x.max, false)).toEqual([2, 5]);
  const y = cursorAxis(settings, "yDiv");
  expect(y.move(0, y.min, true)).toEqual([-2, -4]);
  expect(y.move(1, y.max, true)).toEqual([4, 2]);
  for (const pair of [[-5, 5], [1, 1], [-1.125, 3.25], [2, -1]])
  {
    const axis = cursorAxis({ ...settings, cursors: { ...settings.cursors, xDiv: pair } }, "xDiv");
    for (const index of [0, 1])
    {
      for (const requested of [axis.min, -0.42, axis.max])
      {
        const [a, b] = axis.move(index, requested, true);
        expect(Math.max(Math.abs(a), Math.abs(b))).toBeLessThanOrEqual(5);
        expect(b - a).toBeCloseTo(pair[1] - pair[0], 12);
      }
    }
  }
});

test("XY polar readings use the physical origin and signed quadrants, with no phase at zero", () =>
{
  const results = polarCrossings(settings, crossings);
  expect(results.map(point => point.name)).toEqual(crossings);
  const angle = Math.atan(4 / 3) * 180 / Math.PI;
  results.forEach(({ radius, degrees }, i) =>
  {
    expect(radius).toBe(5);
    expect(degrees).toBeCloseTo([angle, -angle, 180 - angle, angle - 180][i], 12);
  });
  const axes = { ...settings, cursors: { enabled: true, xDiv: [0.5, -1], yDiv: [-0.5, 1] } };
  expect(polarCrossings(axes, ["AA", "AB", "BA"]).map(p => p.degrees)).toEqual([null, 90, 180]);
  expect(polarCrossings({ ...axes, axis: "time" }, crossings)).toEqual([]);
  expect(polarCrossings({ ...axes, cursors: { ...axes.cursors, enabled: false } }, crossings)).toEqual([]);
});

test("Lissajous legend draws in-phase, quadrature and inverted signals and the requested Y:X ratio", () =>
{
  for (const degrees of [0, 90, 180])
  {
    const points = lissajous("1:1", degrees);
    const errors = points.map(({ x, y }) => degrees === 90 ? x * x + y * y - 1 : degrees === 0 ? x - y : x + y);
    expect(Math.max(...errors.map(Math.abs))).toBeLessThan(1e-12);
  }
  const points = lissajous("2:1", 90);
  expect(Math.max(...points.map(({ x, y }) => Math.abs(y - (1 - 2 * x * x))))).toBeLessThan(1e-12);
});

test("manual Lissajous intercept offers both tilts and rejects invalid amplitude and frequency assumptions", () =>
{
  const measure = (a: number, b: number, xPeak = 2) => interceptPhase({
    ...settings, cursors: { enabled: true, xDiv: [0.5, xPeak], yDiv: [a, b] },
  }, "1:1");
  expect(measure(-0.5, 0.5)).toEqual({ fraction: 0, rising: 0, falling: 180 });
  expect(measure(-1.5, 0.5)).toEqual({ fraction: 1, rising: 90, falling: 90 });
  const result = measure(-1, 0.5);
  if (typeof result === "string") { throw new Error(result); }
  expect(result.rising).toBeCloseTo(30);
  expect(result.falling).toBeCloseTo(150);
  expect(measure(1, -0.5)).toBe("zero");
  expect(measure(1, 1, 0.5)).toBe("zero");
  expect(measure(2, 1)).toBe("range");
  expect(interceptPhase(settings, "1:1")).toBe("center");
  expect(interceptPhase(settings, "3:2")).toBe("unequal");
  expect(interceptPhase({ ...settings, axis: "time" }, "1:1")).toBe("inactive");
});
