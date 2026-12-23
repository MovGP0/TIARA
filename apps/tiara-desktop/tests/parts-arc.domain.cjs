const assert = require("node:assert/strict");
const { test } = require("node:test");
const { arcPath } = require("../src/parts/arc.ts");

const TAU = 2 * Math.PI;
const mod = (angle) => ((angle % TAU) + TAU) % TAU;
const mirror = ([x, y]) => [x, 0 - y]; // 0 - y keeps +0 where y is 0
const shift = ([x, y], [dx, dy]) => [x + dx, y + dy];

function parse(path)
{
  const tokens = path.split(" ");
  assert.equal(tokens[0], "M", path);
  const number = (index) =>
  {
    const value = Number(tokens[index]);
    assert.ok(tokens[index] !== undefined && Number.isFinite(value), `bad number at ${index} in ${path}`);
    return value;
  };
  const start = [number(1), number(2)];
  const segments = [];
  let index = 3;
  while (index < tokens.length)
  {
    if (tokens[index] === "A")
    {
      segments.push({
        kind: "A",
        rx: number(index + 1),
        ry: number(index + 2),
        rotation: number(index + 3),
        large: number(index + 4),
        sweep: number(index + 5),
        end: [number(index + 6), number(index + 7)],
      });
      index += 8;
    }
    else if (tokens[index] === "L")
    {
      segments.push({ kind: "L", end: [number(index + 1), number(index + 2)] });
      index += 3;
    }
    else
    {
      assert.fail(`unexpected token ${tokens[index]} in ${path}`);
    }
  }
  return { start, segments };
}

// The SVG endpoint-to-centre conversion (SVG 2, implementation notes) for
// rx = ry and no rotation. This is how a renderer reads the arc back.
function arcGeometry(from, arc)
{
  const hx = (from[0] - arc.end[0]) / 2;
  const hy = (from[1] - arc.end[1]) / 2;
  const h2 = hx * hx + hy * hy;
  let r = arc.rx;
  if (h2 > r * r) { r = Math.sqrt(h2); }
  const root = Math.sqrt(Math.max(0, (r * r - h2) / h2));
  const sign = arc.large === arc.sweep ? -1 : 1;
  const centre = [sign * root * hy + (from[0] + arc.end[0]) / 2, -sign * root * hx + (from[1] + arc.end[1]) / 2];
  const startAngle = Math.atan2(from[1] - centre[1], from[0] - centre[0]);
  const endAngle = Math.atan2(arc.end[1] - centre[1], arc.end[0] - centre[0]);
  const span = arc.sweep === 1 ? mod(endAngle - startAngle) : mod(startAngle - endAngle);
  const travelled = (point) =>
  {
    const angle = Math.atan2(point[1] - centre[1], point[0] - centre[0]);
    return arc.sweep === 1 ? mod(angle - startAngle) : mod(startAngle - angle);
  };
  return { centre, r, span, travelled };
}

function assertSamePoint(actual, expected, message)
{
  assert.ok(actual[0] === expected[0] && actual[1] === expected[1], `${message}: ${actual} != ${expected}`);
}

// Checks the arc a renderer would draw: it starts and ends at the given
// points, and the middle point is on the circle between them.
function assertThreePointArc(start, mid, end)
{
  const path = arcPath(start, mid, end);
  const { start: moved, segments } = parse(path);
  assertSamePoint(moved, start, "start");
  assert.equal(segments.length, 1, path);
  const [arc] = segments;
  assert.equal(arc.kind, "A", path);
  assert.equal(arc.rx, arc.ry, path);
  assert.equal(arc.rotation, 0, path);
  assert.ok(arc.large === 0 || arc.large === 1, path);
  assert.ok(arc.sweep === 0 || arc.sweep === 1, path);
  assertSamePoint(arc.end, end, "end");

  const geometry = arcGeometry(start, arc);
  const scale = Math.max(1, geometry.r, ...[start, mid, end].flat().map(Math.abs));
  const tolerance = 1e-9 * scale;
  const toMid = Math.hypot(mid[0] - geometry.centre[0], mid[1] - geometry.centre[1]);
  assert.ok(Math.abs(toMid - geometry.r) <= tolerance, `mid off circle by ${toMid - geometry.r} in ${path}`);
  const along = geometry.travelled(mid);
  assert.ok(along > 0 && along < geometry.span, `mid not between start and end in ${path}`);
  assert.equal(arc.large, geometry.span > Math.PI ? 1 : 0, `large flag disagrees with span in ${path}`);
  return { path, arc, ...geometry };
}

const quarterMid = [10 * Math.SQRT1_2, 10 * Math.SQRT1_2];

test("small arcs take the short way through the middle point", () =>
{
  const result = assertThreePointArc([10, 0], quarterMid, [0, 10]);
  assert.equal(result.arc.large, 0);
  assert.equal(result.arc.sweep, 1);
  assert.ok(Math.abs(result.arc.rx - 10) <= 1e-12);
  assert.ok(Math.abs(result.span - Math.PI / 2) <= 1e-12);
});

test("large arcs set the large-arc flag", () =>
{
  assert.equal(arcPath([10, 0], [-10, 0], [0, -10]), "M 10 0 A 10 10 0 1 1 0 -10");
  const result = assertThreePointArc([10, 0], [-10, 0], [0, -10]);
  assert.ok(Math.abs(result.span - 1.5 * Math.PI) <= 1e-12);
});

test("mirroring in Y reverses only the sweep", () =>
{
  assert.equal(arcPath(mirror([10, 0]), mirror([-10, 0]), mirror([0, -10])), "M 10 0 A 10 10 0 1 0 0 10");

  const small = assertThreePointArc(mirror([10, 0]), mirror(quarterMid), mirror([0, 10]));
  assert.equal(small.arc.large, 0);
  assert.equal(small.arc.sweep, 0);

  const large = assertThreePointArc(mirror([10, 0]), mirror([-10, 0]), mirror([0, -10]));
  assert.equal(large.arc.large, 1);
  assert.equal(large.arc.sweep, 0);
});

test("swapping start and end reverses only the sweep", () =>
{
  const forward = assertThreePointArc([10, 0], [-10, 0], [0, -10]);
  const backward = assertThreePointArc([0, -10], [-10, 0], [10, 0]);
  assert.equal(backward.arc.large, forward.arc.large);
  assert.equal(backward.arc.sweep, 1 - forward.arc.sweep);
});

test("half circles pass through the middle point", () =>
{
  assert.equal(arcPath([-5, 0], [0, -5], [5, 0]), "M -5 0 A 5 5 0 0 1 5 0");
  assertThreePointArc([-5, 0], [0, -5], [5, 0]);
  assertThreePointArc([-5, 0], [0, 5], [5, 0]);
});

test("signed coordinates far from the origin give the same arc", () =>
{
  const offset = [-1e6, 2.5e5];
  assert.equal(
    arcPath(shift([10, 0], offset), shift([-10, 0], offset), shift([0, -10], offset)),
    "M -999990 250000 A 10 10 0 1 1 -1000000 249990",
  );

  const fractional = [-123456.789, 98765.4321];
  const result = assertThreePointArc(shift([10, 0], fractional), shift(quarterMid, fractional), shift([0, 10], fractional));
  assert.equal(result.arc.large, 0);
  assert.equal(result.arc.sweep, 1);
  assert.ok(Math.abs(result.arc.rx - 10) <= 1e-6, `radius ${result.arc.rx}`);

  const negative = assertThreePointArc([-30, -40], [-50, -60], [-70, -40]);
  assert.ok(Math.abs(negative.arc.rx - 20) <= 1e-12);
});

test("shallow arcs of large radius stay arcs", () =>
{
  const result = assertThreePointArc([0, 0], [50, 1], [100, 0]);
  const expectedRadius = (1 + 50 * 50) / 2;
  assert.ok(Math.abs(result.arc.rx - expectedRadius) <= 1e-9 * expectedRadius);
  assert.equal(result.arc.large, 0);
  assert.equal(result.arc.sweep, 0);
});

test("collinear or repeated points draw a line from start to end", () =>
{
  assert.equal(arcPath([0, 0], [5, 5], [10, 10]), "M 0 0 L 10 10");
  assert.equal(arcPath([0, 0], [20, 0], [10, 0]), "M 0 0 L 10 0");
  assert.equal(arcPath([1, 2], [1, 2], [7, -3]), "M 1 2 L 7 -3");
  assert.equal(arcPath([1, 2], [7, -3], [7, -3]), "M 1 2 L 7 -3");
  assert.equal(arcPath([-0, 0], [1, -0], [2, -0]), "M 0 0 L 2 0");
});

test("a closed arc draws the whole circle through the middle point", () =>
{
  const path = arcPath([0, 0], [10, 0], [0, 0]);
  assert.equal(path, "M 0 0 A 5 5 0 0 1 10 0 A 5 5 0 0 1 0 0");
  const { start, segments } = parse(path);
  assert.equal(segments.length, 2);
  const first = arcGeometry(start, segments[0]);
  const second = arcGeometry(segments[0].end, segments[1]);
  assert.ok(Math.abs(first.span - Math.PI) <= 1e-12);
  assert.ok(Math.abs(second.span - Math.PI) <= 1e-12);
  assertSamePoint(first.centre, [5, 0], "first centre");
  assertSamePoint(second.centre, [5, 0], "second centre");
});

test("three equal points give a bare move", () =>
{
  assert.equal(arcPath([3, 4], [3, 4], [3, 4]), "M 3 4");
});

test("non-finite points are refused", () =>
{
  assert.throws(() => arcPath([Number.NaN, 0], [1, 1], [2, 0]), RangeError);
  assert.throws(() => arcPath([0, 0], [Number.POSITIVE_INFINITY, 1], [2, 0]), RangeError);
  assert.throws(() => arcPath([0, 0], [1, 1], [2, Number.NEGATIVE_INFINITY]), RangeError);
});
