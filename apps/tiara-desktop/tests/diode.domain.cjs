const assert = require("node:assert/strict");
const { test } = require("node:test");
const { palette } = require("../src/types.ts");
const { symbols } = require("../../../glyph/symbols/draft.json");
const { draftPlacementReason } = require("../src/draftSymbols.ts");

test("the diode fallback has an ordered anode/cathode body and no invented default model", () =>
{
  const item = palette.find((part) => part.kind === "D");
  assert.ok(item);
  assert.equal(item.value, "");
  assert.deepEqual(symbols.D.pins, [{ name: "A", x: -3, y: 0 }, { name: "K", x: 3, y: 0 }]);
  assert.equal(symbols.D.nativeStock, false);
});

test("native fallback availability follows the shared symbol capability", () =>
{
  assert.equal(draftPlacementReason("D", false), undefined);
  assert.match(draftPlacementReason("D", true), /Native TSC placement/);
  for (const kind of ["R", "C", "L", "V", "I", "GND", "wire", "pan", "select"])
  {
    assert.equal(draftPlacementReason(kind, true), undefined);
  }
});
