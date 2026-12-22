const assert = require("node:assert/strict");
const { test } = require("node:test");
const { palette } = require("../src/types.ts");
const { symbols } = require("../../../glyph/symbols/draft.json");

test("the fallback palette exposes a current source with a real shared body and ordered terminals", () =>
{
  const item = palette.find((part) => part.kind === "I");
  assert.ok(item);
  assert.equal(item.value, "1m");
  const body = symbols.I;
  assert.deepEqual(body.pins, [{ name: "1", x: 0, y: 3 }, { name: "2", x: 0, y: -3 }]);
  assert.equal(body.elements.some((element) => element.type === "circle" && element.r === 20), true);
  assert.equal(body.elements.some((element) => element.type === "path" && element.d.includes("M0 12V-12")), true);
});
