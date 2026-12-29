const { test } = require("node:test");
const assert = require("node:assert/strict");
const { detectWires } = require("../src/image-import/wires.ts");

function crossing(stroke, dot, tee = false) {
  const size = 121, ink = new Uint8Array(size * size);
  for (let y = -60; y <= 60; y++) {
    for (let x = -60; x <= 60; x++) {
      if (Math.abs(y) < stroke / 2 || (Math.abs(x) < stroke / 2 && (!tee || y > 0))
        || (dot && Math.hypot(x, y) <= Math.max(2, 1.65 * stroke))) {
        ink[(y + 60) * size + x + 60] = 1;
      }
    }
  }
  return detectWires({ width: size, height: size, ink, stroke }, []);
}

for (const stroke of [1, 3, 5]) {
  test(`crossing geometry at stroke ${stroke} preserves the difference between a junction and an overpass`, () => {
    for (const [dot, tee, n] of [[false, false, 0], [false, true, 3], [true, false, 4], [true, true, 3]]) {
      const wires = crossing(stroke, dot, tee);
      assert.equal(wires.length, n || 2);
      const atCenter = wires.flatMap(w => [w.a, w.b]).filter(p => p.x === 60 && p.y === 60);
      assert.equal(atCenter.length, n);
    }
  });
}

test("a masked component body cannot short the two terminals", () => {
  const width = 140, height = 60;
  const ink = new Uint8Array(width * height);
  ink.fill(1, width * 30, width * 31);
  const a = { x: 45, y: 30 }, b = { x: 95, y: 30 };
  const box = { left: 44, right: 96, top: 20, bottom: 40 };
  assert.deepEqual(detectWires({ width, height, ink, stroke: 1 }, [{ a, b, box }]),
    [{ a: { x: 0, y: 30 }, b: a }, { a: b, b: { x: 139, y: 30 } }]);
});
