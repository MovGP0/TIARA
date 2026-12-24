const assert = require("node:assert/strict");
const { test } = require("node:test");
const { reconcileLiveStates, reconcileLiveText, independentSamples } = require("../src/analysis-results/livePresentation.ts");

const curve = (name, points) => ({ name, points });
const plot = (curves, title = "Live") => ({ title, curves, xLabel: "time", yLabel: "Value", logarithmic: false });
function state(extra = {})
{
  return { visible: new Set([0]), selected: new Set([0]), range: [0, 10, 0, 5], a: null, b: null,
    birthWidth: 2, styles: { 0: { title: "My curve", color: "#abcdef" } }, axes: { x: { scale: "linear" }, y: { scale: "linear" } }, showAxes: true, showGrid: false, ...extra };
}

test("moving history remaps a cursor by sample position and clears an evicted sample", () =>
{
  const previous = [plot([curve("V(2)", [[0, 0], [1, 1], [2, 2], [3, 3]])])];
  const next = [plot([curve("V(2)", [[2, 20], [3, 30], [4, 40], [5, 50]])])];
  const old = state({ a: { curve: 0, sample: 2 }, b: { curve: 0, sample: 1 } });
  const before = structuredClone(old);
  const result = reconcileLiveStates(previous, next, { 0: old });
  assert.deepEqual(result[0].a, { curve: 0, sample: 0 }); assert.equal(result[0].b, null);
  for (const key of ["styles", "range", "axes", "selected", "visible"]) { assert.equal(result[0][key], old[key]); }
  assert.deepEqual(old, before);
});

test("curve reordering remaps selection, visibility and styles by unique curve name", () =>
{
  const previous = [plot([curve("V(1)", [[0, 1]]), curve("V(2)", [[0, 2]])])];
  const next = [plot([curve("V(2)", [[0, 4]]), curve("V(3)", [[0, 3]]), curve("V(1)", [[0, 2]])])];
  const old = state({ a: { curve: 0, sample: 0 } });
  const result = reconcileLiveStates(previous, next, { 0: old });
  assert.deepEqual([...result[0].selected], [2]); assert.deepEqual([...result[0].visible], [1, 2]);
  assert.deepEqual(result[0].styles, { 2: old.styles[0] }); assert.deepEqual(result[0].a, { curve: 2, sample: 0 });
});

test("unchanged positions keep existing state identities while removed diagrams are dropped", () =>
{
  const previous = [plot([curve("V(1)", [[0, 1]])]), plot([curve("V(1)", [[0, 1]])], "Other")];
  const old = state({ a: { curve: 0, sample: 0 } }); const states = { 0: old };
  assert.equal(reconcileLiveStates(previous, previous, states), states);
  assert.deepEqual(reconcileLiveStates(previous, [], states), {});
  const reordered = reconcileLiveStates(previous, [previous[1], previous[0]], states);
  assert.equal(reordered[1], old);
  assert.deepEqual(reconcileLiveStates(previous, [plot(previous[0].curves, "Different")], states), {});
});

test("ambiguous independent samples and invalid log points clear cursors", () =>
{
  const previous = [plot([curve("V(1)", [[0, 1]])])];
  const old = state({ a: { curve: 0, sample: 0 } });
  assert.equal(reconcileLiveStates(previous, [plot([curve("V(1)", [[0, 2], [0, 3]])])], { 0: old })[0].a, null);
  assert.equal(reconcileLiveStates(previous, [plot([curve("V(1)", [[0, 2], [0, 1]])])], { 0: old })[0].a, null);
  const logarithmic = state({ a: { curve: 0, sample: 0 }, axes: { x: { scale: "linear" }, y: { scale: "logarithmic" } } });
  assert.equal(reconcileLiveStates(previous, [plot([curve("V(1)", [[0, -1]])])], { 0: logarithmic })[0].a, null);
});

test("a Nyquist cursor follows frequency when a changed RC response crosses its old real coordinate", () =>
{
  // H = 1 / (1 + jw*tau): old w*tau is 1 and 2; halving tau gives 0.5 and 1.
  const response = (product) => [1 / (1 + product * product), -product / (1 + product * product)];
  const previous = [plot([curve("V(1)", [response(1), response(2)])], "Nyquist")];
  const next = [plot([curve("V(1)", [response(0.5), response(1)])], "Nyquist")];
  const old = state({ a: { curve: 0, sample: 0 }, b: { curve: 0, sample: 1 } });
  const keys = { previous: [10, 20], next: [10, 20] };
  const result = reconcileLiveStates(previous, next, { 0: old }, keys);
  assert.deepEqual(result[0].a, { curve: 0, sample: 0 });
  assert.deepEqual(result[0].b, { curve: 0, sample: 1 });
  assert.equal(keys.next[result[0].a.sample], 10);
  for (const key of ["styles", "selected", "range", "visible", "axes"])
  {
    assert.equal(result[0][key], old[key]);
  }
});

test("frequency keys remap retained rows and clear evicted, ambiguous or unaligned samples", () =>
{
  const previous = [plot([curve("V(1)", [[1, 1], [2, 2]])])];
  const next = [plot([curve("V(1)", [[3, 3], [1, 1]])])];
  const old = state({ a: { curve: 0, sample: 0 }, b: { curve: 0, sample: 1 } });
  const remapped = reconcileLiveStates(previous, next, { 0: old }, { previous: [10, 20], next: [20, 30] });
  assert.equal(remapped[0].a, null); assert.deepEqual(remapped[0].b, { curve: 0, sample: 0 });
  for (const keys of [
    { previous: [10, 20], next: [10, 20, 30] },
    { previous: [10, 10], next: [10, 20] },
    { previous: [10, 20], next: [10, 10] },
    { previous: null, next: [10, 20] },
    { previous: [10, 20], next: null },
    { previous: [NaN, 20], next: [10, 20] },
  ])
  {
    assert.equal(reconcileLiveStates(previous, next, { 0: old }, keys)[0].a, null);
  }
});

test("the result adapter supplies frequency keys only for the verified AC table convention", () =>
{
  const run = { domain: "frequency", table: { columns: ["frequency", "V(1)", "P(1)"], rows: [[10, 1, 0], [20, 2, 0]] } };
  assert.deepEqual(independentSamples(run, { ...run, table: { ...run.table, columns: ["Frequency", "V(1)", "P(1)"] } }), { previous: [10, 20], next: [10, 20] });
  assert.deepEqual(independentSamples(run, { ...run, table: { ...run.table, columns: ["time", "V(1)", "P(1)"] } }), { previous: [10, 20], next: null });
  assert.equal(independentSamples({ ...run, domain: "time" }, { ...run, domain: "time" }), undefined);
});

test("a live pointer follows the unique Nyquist sample across plot and curve reordering", () =>
{
  const label = { id: 1, position: [1, 0], pointTo: [0.2, -0.4], anchor: 0, sample: 1, curvePosition: true };
  const old = plot([curve("A", [[1, 0], [0.2, -0.4]])], "Nyquist");
  const next = plot([curve("B", []), curve("A", [[0.5, -0.5], [0.2, -0.4]])], "Nyquist");
  const samples = { previous: [1, 2], next: [2, 4] };
  const result = reconcileLiveText([old], [plot([]), next], { 0: [label] }, { 1: state() }, samples, [[0], [1]]);
  assert.deepEqual(result[1], [{ ...label, row: 1, anchor: 1, sample: 0, pointTo: [0.5, -0.5] }]);
  assert.deepEqual(label.pointTo, [0.2, -0.4]);
});

test("a missing or ambiguous live target cannot silently attach to another trace", () =>
{
  const label = { id: 1, pointTo: [0, 1], anchor: 0, sample: 0, curvePosition: true };
  const old = plot([curve("A", [[0, 1]])]);
  for (const curves of [[curve("B", [[0, 3]])], [curve("A", [[0, 1]]), curve("A", [[0, 2]])]])
  {
    const result = reconcileLiveText([old], [plot(curves)], { 0: [label] }, { 0: state() });
    assert.equal(result[0][0].needsAnchor, true);
    assert.equal(result[0][0].anchor, undefined);
    assert.equal(result[0][0].pointTo, undefined);
  }
  const evicted = reconcileLiveText([old], [plot([curve("A", [[1, 2]])])], { 0: [label] }, { 0: state() });
  assert.equal(evicted[0][0].anchor, 0);
  assert.equal(evicted[0][0].pointTo, undefined);
});

test("pointer samples track untouched default plots and retain displaced text for reattachment", () =>
{
  const label = { id: 1, body: "Peak", pointTo: [0, 1], anchor: 0, sample: 0, curvePosition: true };
  const old = plot([curve("A", [[0, 1]])]);
  const result = reconcileLiveText([old], [plot([curve("A", [[0, 3]])])], { 0: [label] }, {});
  assert.deepEqual(result[0][0].pointTo, [0, 3]);
  const displaced = reconcileLiveText([old], [plot([], "Other")], { 0: [label] }, {});
  assert.equal(displaced[0][0].body, "Peak");
  assert.equal(displaced[0][0].needsAnchor, true);
  assert.equal(displaced[0][0].curvePosition, false);
});

test("live drawings follow a unique trace and detach at their last pixel positions when it disappears", () =>
{
  const a = curve("A", [[1, 5]]); const b = curve("B", [[1, 8]]);
  const line = { kind: "line", anchor: 0, points: [[1, 5], [2, 6]], pixels: [[220, 100], [440, 300]] };
  const circle = { kind: "circle", first: [0, 0], second: [1, 1] };
  const initial = { 0: state({ drawings: [line, circle] }) };
  const reordered = reconcileLiveStates([plot([a, b])], [plot([b, a])], initial);
  assert.deepEqual(reordered[0].drawings, [{ ...line, anchor: 1 }, circle]);
  const removed = reconcileLiveStates([plot([b, a])], [plot([b])], reordered);
  assert.deepEqual(removed[0].drawings, [{ ...line, anchor: undefined, points: [[0.25, 0.25], [0.5, 0.75]] }, circle]);
  assert.equal(line.anchor, 0);
});
