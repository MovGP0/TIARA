const assert = require("node:assert/strict");
const { test } = require("node:test");
const { archiveDrawing, geometry, localEdit, translate } = require("../src/analysis-results/curveDrawing.ts");

const logAxes = (x, y) => [10 ** ((x - 78) / 370), (340 - y) / 31];
const screen = [[78, 340], [448, 185], [818, 30]];
const pen = { color: "#123456", lineStyle: "dash", lineWidth: 3 };

test("moving a logarithmic drawing keeps its screen width and multiplies each abscissa", () =>
{
  const { points, pixels } = geometry(translate(screen, [37, -31]), 0, logAxes);
  assert.deepEqual(pixels, [[115, 309], [485, 154], [855, -1]]);
  points.forEach(([x, y], i) =>
  {
    assert.ok(Math.abs(x / 10 ** i - 10 ** 0.1) < 1e-14);
    assert.equal(y, 1 + 5 * i);
  });
});

test("resizing one corner preserves the opposite corner without an axis round trip", () =>
{
  const drawing = { kind: "circle", pen, anchor: 0, points: [[1.00001, 0], [10, 5]], pixels: screen.slice(0, 2) };
  const initial = localEdit([], { type: "insert", drawing });
  const shifted = translate(drawing.pixels, [370, 31], 1);
  const moved = localEdit(initial, { type: "move", index: 0, ...geometry(shifted, 0, logAxes, initial[0], 1) });
  assert.deepEqual(archiveDrawing(moved[0]), { ...drawing, points: [[1.00001, 0], [100, 4]], pixels: [[78, 340], [818, 216]] });
  assert.deepEqual(archiveDrawing(initial[0]), drawing);
});

test("free drawings store page fractions and reject moves outside the page or unrepresentable coordinates", () =>
{
  const source = [[220.2, 100], [660, 300]];
  const data = geometry(source, undefined, () => assert.fail("free drawings have no axes"));
  assert.deepEqual(data.points, [[220.2 / 880, 0.25], [0.75, 0.75]]);
  assert.deepEqual(data.pixels, [[220, 100], [660, 300]]);
  assert.throws(() => geometry(translate(source, [-221, 0]), undefined, logAxes), /on the page/);
  assert.throws(() => geometry(translate(source, [200000, 0]), 0, logAxes), /axis range/);
  assert.throws(() => geometry(translate(source, [0, 2 ** 31]), 0, logAxes), /axis range/);
});
