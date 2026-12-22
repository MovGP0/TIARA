const assert = require("node:assert/strict");
const { test } = require("node:test");
const { angleArc, initialPhasor, vectorLabels, vectorStyle } = require("../src/analysis-results/phasorGeometry.ts");

const origin = [0, 0];
const right = [50, 0];
const down = [50, 50];
const arc = { target: 1, sweep: "smaller", radius: 30 };

test("angle arcs follow the outward rays at connected tails and tips", () =>
{
  assert.equal(angleArc([origin, right], [right, down], 1, arc).degrees, 90);
  assert.equal(angleArc([origin, right], [origin, down], 1, arc).degrees, 45);
  assert.equal(angleArc([origin, right], [origin, down], 1, { ...arc, sweep: "bigger" }).degrees, 315);
  assert.equal(angleArc([origin, right], [down, right], 1, arc).degrees, 90);

  const beyondScreenTolerance = [[2.1, 0], [52.1, 50]];
  assert.ok(angleArc([origin, right], beyondScreenTolerance, 1, arc));
  assert.equal(angleArc([origin, right], beyondScreenTolerance, 2, arc), null);
});

test("angle arcs handle opposite, coincident, and zero-length directions", () =>
{
  assert.equal(angleArc([origin, right], [origin, [-50, 0]], 1, arc).degrees, 180);
  assert.equal(angleArc([origin, right], [origin, right], 1, arc).degrees, 0);
  const circle = angleArc([origin, right], [origin, right], 1, { ...arc, sweep: "bigger" });
  assert.equal(circle.degrees, 360);
  assert.equal(circle.path.split(" A").length, 3);
  assert.equal(angleArc([origin, origin], [origin, right], 1, arc), null);
});

test("generated labels use engineering units and cache their accepted format", () =>
{
  const voltage = { name: "Vout", unit: "V", real: 0.0004, imaginary: -0.0003, amplitude: 0.0005, phase: -36.87 };
  const style = { ...vectorStyle(voltage, 0), name: "Output" };
  const diagram = { ...initialPhasor, styles: { 0: style } };
  const labelled = vectorLabels(diagram, [voltage], [0], 1);
  assert.equal(labelled.labels[0], "Output = 500µV");
  assert.equal(vectorLabels(labelled, [voltage], [0], 3).labels[0], "Output = 500µV");
  assert.equal(vectorLabels(diagram, [voltage], [0], 3).labels[0], `Output = 500µV ∠ ${new Intl.NumberFormat().format(-36.87)}°`);
  assert.deepEqual(diagram.labels, {});
});
