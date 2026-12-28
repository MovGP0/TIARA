const assert = require("node:assert/strict");
const { test } = require("node:test");
const { markerGeometry } = require("../src/analysis-results/markerGeometry.ts");

const box = [0, 0, 100, 100];
const options = { marker: 1, count: 3, size: 8 };
const plot = (segments, edit = {}) => markerGeometry(segments, { ...options, ...edit }, box).points;

test("all six shapes use horizontal screen intervals and interpolation between unequal samples", () =>
{
  // (100 - 8 - 2) / 3 gives one crossing every 30 projected pixels.
  const source = [[[0, 0], [10, 20], [50, 60], [100, 10]]];
  for (let marker = 1; marker <= 6; marker++)
  {
    assert.deepEqual(plot(source, { marker }), [[30, 40], [60, 50], [90, 20]]);
  }
  assert.deepEqual(plot([[[0.5, 0], [100.5, 5]]]), [[30, 2], [60, 3], [90, 4]]);
});

test("truncate the spacing after clipping the span but anchor at the original curve start", () =>
{
  // Visible width is 97, not 100 or 120. floor((97 - 10) / 3) = 29.
  assert.deepEqual(plot([[[-23, 8], [97, 8]]]), [[6, 8], [35, 8], [64, 8], [93, 8]]);
  assert.deepEqual(plot([[[97, 8], [-23, 8]]]), [[68, 8], [39, 8], [10, 8]]);
  assert.deepEqual(plot([[[-1e9, 50], [1e9, 50]]]), [[20, 50], [50, 50], [80, 50]]);
  assert.deepEqual(plot([[[0, -1e9], [100, 1e9]]]), []);
  assert.deepEqual(plot([[[0, -60], [100, 140]]]), [[30, 0], [60, 60]]);
});

test("reversals revisit crossings and vertical edges advance only the Y interpolation origin", () =>
{
  assert.deepEqual(plot([[[0, 0], [0, 30], [100, 30], [0, 100]]]),
    [[30, 30], [60, 30], [90, 30], [90, 37], [60, 58], [30, 79], [0, 100]]);
  assert.deepEqual(plot([[[0, 0], [40, 0]], [[50, 10], [100, 10]]]), [[30, 0], [80, 10]]);
  assert.deepEqual(plot([[[0, 0], [40, 0], [NaN, 0], [50, 10], [100, 10]]]), [[30, 0], [80, 10]]);
});

test("the native clip accepts one axial pixel of overhang but excludes diagonal corners", () =>
{
  assert.deepEqual(plot([[[-31, 0], [100, 0]]]), [[-1, 0], [29, 0], [59, 0], [89, 0]]);
  assert.deepEqual(plot([[[-31, -1], [100, -1]]]), [[29, -1], [59, -1], [89, -1]]);
  assert.deepEqual(plot([[[-31, -2], [100, -2]]]), []);
});

test("the larger plot scale determines marker radius after pixel rounding", () =>
{
  const radius = (width, height, size) => markerGeometry([[[0, 0], [width, 0]]],
    { ...options, size }, [0, 0, width, height]).radius;
  assert.equal(radius(400, 250, 7), 3);
  assert.equal(radius(800, 250, 7), 7);
  assert.equal(radius(400, 500, 7), 7);
  assert.equal(radius(100, 100, 1), 1);
});

test("skip degenerate spans, invalid inputs and zero steps, and bound pathological XY retracing", () =>
{
  for (const segment of [[], [[0, 0]], [[1, 0], [1, 100]], [[0, 5], [12, 0]], [[101, 0], [201, 0]]])
  {
    assert.deepEqual(plot([segment]), []);
  }
  for (const edit of [{ marker: 0 }, { marker: 7 }, { size: 0 }, { count: 0 }, { size: Infinity }, { count: 2 ** 31 - 1 }])
  {
    assert.deepEqual(plot([[[0, 0], [100, 100]]], edit), []);
  }
  const retraced = Array.from({ length: 100 }, (_, index) => [index % 2 ? 1e9 : -1e9, 50]);
  assert.equal(plot([retraced], { count: 90 }).length, 4096);
});
