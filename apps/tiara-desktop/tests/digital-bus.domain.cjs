const assert = require("node:assert/strict");
const { test } = require("node:test");
const { busNumber, digitalBus, memberNames } = require("../src/analysis-results/digitalBus.ts");

const members = ["D3", "D2", "D1", "D0"];
const time = 0.000000000123456789012345;
const lane = { name: "Bus", members, events: [
  { time, value: "0110" }, { time, value: "0X1Z" }, { time: 1, value: "1?00" },
], bus: { numbers: 0, checked: [true, false, false, true] } };

test("bus formatting filters in display order, never mutates or coalesces provider events", () =>
{
  const original = structuredClone(lane);
  const state = { styles: { 1: { bus: { numbers: 2, checked: [false, true, true, false] } } } };
  const display = digitalBus(lane, state, 1);
  assert.deepEqual(memberNames(lane, state, 1), ["D2", "D1"]);
  assert.deepEqual(display.columns, ["Decimal", "D2", "D1"]);
  assert.equal(display.readout("0110"), "3 (D2 = 1, D1 = 1)");
  assert.deepEqual(lane.events.map(event => [event.time, ...display.cells(event.value)]), [
    [time, "3", "1", "1"], [time, "?", "X", "1"], [1, "?", "?", "0"],
  ]);
  assert.equal(display.value("X01Z"), "1");
  assert.deepEqual(memberNames(lane, state, 0), ["D3", "D0"]);
  assert.equal(digitalBus(lane, undefined, 0).readout("0X1Z"), "D3 = 0, D0 = Z");
  assert.deepEqual(lane, original);
});

test("cleared member selection keeps all bits without modifying the checklist", () =>
{
  for (const toggle of [false, true])
  {
    const checked = members.map(() => toggle);
    const display = digitalBus({ ...lane, bus: { numbers: 0, checked } }, undefined, 0);
    assert.deepEqual(display.columns, members);
    assert.equal(display.value("XZ?\\"), "XZ?\\");
    assert.deepEqual(display.cells("XZ?\\"), ["X", "Z", "?", "\\"]);
    assert.deepEqual(checked, members.map(() => toggle));
  }
  const one = digitalBus({ ...lane, bus: { numbers: 2, checked: [false, true, false, false] } }, undefined, 0);
  assert.deepEqual(one.columns, ["Decimal", "D2"]);
  assert.equal(one.readout("0100"), "1 (D2 = 1)");
});

test("binary buses without settings and scalar logic lanes retain the original table layout", () =>
{
  const raw = digitalBus({ members }, undefined, 0);
  assert.deepEqual(raw.columns, members);
  assert.deepEqual(raw.cells("01XZ"), ["0", "1", "X", "Z"]);
  const scalar = digitalBus({ members: [] }, undefined, 0);
  assert.deepEqual(scalar.columns, []);
  assert.equal(scalar.readout("Z"), "Z");
  assert.deepEqual(scalar.cells("1"), ["1"]);
});

test("octal and hexadecimal group from the right, retaining high zeros and local unknowns", () =>
{
  assert.equal(busNumber("0010100", 1), "024");
  assert.equal(busNumber("1Z0001", 1), "?1");
  assert.equal(busNumber("010101011", 3), "0ABh");
  assert.equal(busNumber("0010X010", 3), "2?h");
  assert.equal(busNumber("11?11", 3), "1?h");
});

test("decimal accepts the largest signed positive native value and refuses overflow or nonbinary data", () =>
{
  assert.equal(busNumber("0".repeat(100), 2), "0");
  assert.equal(busNumber("0".repeat(69) + "1".repeat(31), 2), "2147483647");
  assert.equal(busNumber("1" + "0".repeat(31), 2), "?");
  assert.equal(busNumber("1" + "0".repeat(32) + "1", 2), "?");
  for (const state of ["X", "Z", "?", "\\"]) { assert.equal(busNumber("10" + state + "1", 2), "?"); }
});
