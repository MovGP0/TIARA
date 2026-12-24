const assert = require("node:assert/strict");
const { test } = require("node:test");
const { defaultAxes, digitalDomain, roundLimits } = require("../src/analysis-results/axes.ts");

test("rounding extends automatic linear bounds and logarithmic decades without overflow", () =>
{
  const axis = defaultAxes({ xLabel: "time", yLabel: "V", logarithmic: false }).x;
  assert.deepEqual(roundLimits(-2.2, 4.6, axis), [-4, 6]);
  assert.deepEqual(roundLimits(0, 10, axis), [0, 10]);
  axis.scale = "logarithmic";
  assert.deepEqual(roundLimits(-1.3, 0.6, axis), [-2, 1]);
  assert.deepEqual(roundLimits(303, 308.1, axis), [303, 308.1]);
  assert.deepEqual(roundLimits(-323.1, -320, axis), [-323.1, -320]);
});

test("digital limits keep manual bounds when automatic rounding is enabled", () =>
{
  const plot = { digital: [{ events: [{time: 1.2}, {time: 3.8}] }] };
  const axis = defaultAxes({ xLabel: "time", yLabel: "V", logarithmic: false }).x;
  assert.deepEqual(digitalDomain(plot, axis), [1.2, 3.8]);
  assert.deepEqual(digitalDomain(plot, axis, true), [1, 4]);
  assert.deepEqual(digitalDomain(plot, { ...axis, manualScale: true, lower: 1.1, upper: 3.9 }, true), [1.1, 3.9]);
});
