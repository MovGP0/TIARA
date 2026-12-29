const assert = require("node:assert/strict");
const { test } = require("node:test");
const { detectSymbols } = require("../src/image-import/symbols.ts");

// Independent binary drawing primitives in local coordinates. Swapping the
// axes rotates the test diagram without changing the order of its leads.
function diagram(scale, stroke, horizontal = false) {
  const size = 160 * scale;
  const ink = new Uint8Array(size * size);
  function point(u, v) {
    return horizontal ? { x: v * scale, y: u * scale } : { x: u * scale, y: v * scale };
  }
  function line(u1, v1, u2, v2) {
    const a = point(u1, v1), b = point(u2, v2);
    const shift = Math.floor(stroke / 2);
    for (let y = a.y - shift; y < b.y - shift + stroke; y++) {
      ink.fill(1, y * size + a.x - shift, y * size + b.x - shift + stroke);
    }
  }
  function circle(radius) {
    const r = radius * scale, center = 80 * scale;
    for (let y = 0; y < size; y++) for (let x = 0; x < size; x++) {
      if (Math.abs(Math.hypot(x - center, y - center) - r) <= stroke / 2) ink[y * size + x] = 1;
    }
  }
  function leads(distance) {
    line(80, 8, 80, 80 - distance);
    line(80, 80 + distance, 80, 152);
  }
  function zigzag(peaks) {
    let from = 0;
    const turns = [0, ...peaks, 0];
    for (let i = 1; i < turns.length; i++) {
      const to = from + (i === 1 || i === turns.length - 1 ? 8 : 16) * scale;
      for (let v = from; v <= to; v++) {
        const offset = turns[i - 1] + (turns[i] - turns[i - 1]) * (v - from) / (to - from);
        const u = 80 + Math.round(offset * scale) / scale;
        line(u, 32 + v / scale, u, 32 + v / scale);
      }
      from = to;
    }
  }
  function detect() {
    const original = ink.slice();
    const found = detectSymbols({ width: size, height: size, ink, stroke });
    assert.deepEqual(ink, original);
    return found;
  }
  function expect(kind, a, b) {
    const found = detect();
    assert.deepEqual(found.map(part => part.kind), [kind], JSON.stringify({ scale, stroke, horizontal, kind, found }));
    const item = found[0];
    assert.ok(item.score > 0 && item.score <= 1);
    for (const [actual, target] of [[item.a, a], [item.b, b]]) {
      const expected = point(80, 80 + target);
      assert.ok(Math.abs(actual.x - expected.x) <= 1 && Math.abs(actual.y - expected.y) <= 1,
        JSON.stringify({ scale, stroke, horizontal, actual, expected }));
      assert.ok(actual.x >= item.box.left && actual.x <= item.box.right);
      assert.ok(actual.y >= item.box.top && actual.y <= item.box.bottom);
    }
  }
  return { line, circle, leads, zigzag, detect, expect };
}

const sizes = [[1, 1], [1, 2], [1, 3], [1, 5], [2, 3], [2, 6]];
test("ANSI resistors require a regular zigzag between aligned leads", () => {
  for (const [scale, stroke] of sizes) for (const horizontal of [false, true]) {
    const r = diagram(scale, stroke, horizontal);
    r.leads(48);
    r.zigzag([14, -14, 14, -14, 14, -14]);
    r.expect("R", -48, 48);
    const irregular = diagram(scale, stroke, horizontal);
    irregular.leads(48);
    irregular.zigzag([3, -14, 2, -8, 14, -3]);
    assert.deepEqual(irregular.detect(), []);
  }
});

test("IEC rectangles and parallel capacitor plates with either lead orientation", () => {
  for (const [scale, stroke] of sizes) for (const horizontal of [false, true]) {
    const r = diagram(scale, stroke, horizontal);
    r.leads(48);
    for (const x of [64, 96]) r.line(x, 32, x, 128);
    for (const y of [32, 128]) r.line(64, y, 96, y);
    // Nearby rail and text-like vertical strokes.
    r.line(45, 10, 45, 140);
    r.line(103, 55, 103, 72);
    r.line(110, 55, 110, 72);
    r.expect("R", -48, 48);

    const c = diagram(scale, stroke, horizontal);
    c.leads(6);
    for (const v of [74, 86]) c.line(54, v, 106, v);
    c.expect("C", -6, 6);
  }
});

test("source polarity follows the plus mark in all four orientations", () => {
  for (const [scale, stroke] of sizes) for (const horizontal of [false, true]) for (const side of [-1, 1]) {
    const source = diagram(scale, stroke, horizontal);
    source.circle(34);
    source.leads(34);
    for (const y of [65, 95]) source.line(72, y, 88, y);
    source.line(80, 72 + 15 * side, 80, 88 + 15 * side);
    source.expect("V", 34 * side, -34 * side);
  }
});

test("earth ground is a single contact on the widest bar", () => {
  for (const [scale, stroke] of sizes) {
    const ground = diagram(scale, stroke);
    ground.line(80, 40, 80, 80);
    ground.line(58, 80, 102, 80);
    ground.line(65, 89, 95, 89);
    ground.line(72, 98, 88, 98);
    ground.expect("GND", 0, 0);
  }
});

test("plain wires, open boxes, text and unmarked circles are not components", () => {
  const blank = diagram(1, 2);
  assert.deepEqual(blank.detect(), []);
  const ac = diagram(1, 3);
  ac.circle(34);
  ac.leads(34);
  assert.deepEqual(ac.detect(), []);
  const text = diagram(1, 2);
  for (const y of [10, 90]) text.line(30, y, 60, y);
  for (const x of [30, 60]) text.line(x, 10, x, 90);
  text.line(90, 60, 110, 60);
  text.line(90, 70, 110, 70);
  text.line(100, 19, 100, 40);
  text.line(10, 125, 150, 125);
  text.line(120, 10, 120, 152);
  assert.deepEqual(text.detect(), []);
});
