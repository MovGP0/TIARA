const assert = require("node:assert/strict");
const { test } = require("node:test");
const { equationFont, equationStrings, layoutEquation } = require("../src/formatted-text/layout.ts");
const text = (value) => ({ type: "text", value });
const fraction = (numerator, denominator) => ({ type: "fraction", numerator, denominator });
const content = (...lines) => ({ lines, fractionDistance: 0.2, lineHeight: 1, exponentSize: 0.7, exponentOverlap: 0.1, indexSize: 0.7, indexOverlap: 0.1, specialOverlap: 0.1 });
const measure = (value) => ({ width: [...value].length * 6, height: 10 });

test("fraction uses the wider argument and centers both arguments over the same bar", () =>
{
  const result = layoutEquation(content([fraction([text("n")], [text("dddd")])]), measure);
  assert.equal(result.width, 24); assert.equal(result.height, 22);
  assert.deepEqual(result.bars, [{ x: 0, y: 11, width: 24 }]);
  assert.deepEqual(result.runs, [{ x: 9, y: 0, text: "n" }, { x: 0, y: 12, text: "dddd" }]);
  assert.equal(result.runs[0].x + measure("n").width / 2, 12);
  assert.equal(result.runs[1].x + measure("dddd").width / 2, 12);
});

test("ordinary runs align to the fraction center and keep measured whitespace and Unicode widths", () =>
{
  const source = content([text("Ω "), fraction([text("n")], [text("d")]), text("😀")]);
  const result = layoutEquation(source, measure);
  assert.equal(result.width, 24);
  assert.deepEqual(result.runs, [{ x: 0, y: 6, text: "Ω " }, { x: 12, y: 0, text: "n" },
    { x: 12, y: 12, text: "d" }, { x: 18, y: 6, text: "😀" }]);
  assert.deepEqual(result.bars, [{ x: 12, y: 11, width: 6 }]);
});

test("nested fractions retain separate bars and complete vertical extents", () =>
{
  const result = layoutEquation(content([fraction([fraction([text("a")], [text("b")])], [text("c")])]), measure);
  assert.equal(result.width, 6); assert.equal(result.height, 34);
  assert.deepEqual(result.bars, [{ x: 0, y: 11, width: 6 }, { x: 0, y: 23, width: 6 }]);
  assert.deepEqual(result.runs.map((run) => [run.text, run.y]), [["a", 0], ["b", 12], ["c", 24]]);
});

test("multiple fractions share a line center and blank lines advance by the font height", () =>
{
  const result = layoutEquation(content([fraction([text("n")], [text("d")]), text(" "), fraction([text("x")], [text("y")])], [], [text("last")]), measure);
  assert.equal(result.width, 24); assert.equal(result.height, 42);
  assert.deepEqual(result.bars.map((bar) => bar.y), [11, 11]);
  assert.equal(result.runs.at(-1).y, 32);
  const gap = layoutEquation({ ...content([fraction([text("n")], [text("d")])]), fractionDistance: 0.4 }, measure);
  assert.equal(gap.height, 24); assert.equal(gap.bars[0].y, 12); assert.equal(gap.runs[1].y, 14);
});

test("empty equations and empty fraction arguments preserve their distinct layout", () =>
{
  assert.deepEqual(layoutEquation(content(), measure), { width: 0, height: 0, runs: [], bars: [], links: [] });
  const empty = layoutEquation(content([fraction([], [])]), measure);
  assert.equal(empty.height, 22); assert.equal(empty.width, 0);
  assert.deepEqual(empty.bars, [{ x: 0, y: 11, width: 0 }]);
  assert.deepEqual(empty.runs, []);
});

test("probe strings retain exact content, deduplicate repeated leaves and never interpret text as HTML", () =>
{
  const source = content([text("<svg> & Ω"), fraction([text("same")], [text("same")])]);
  assert.deepEqual(equationStrings(source), ["<svg> & Ω", "same"]);
  assert.equal(layoutEquation(source, measure).runs[0].text, "<svg> & Ω");
});

test("an anchor measures and underlines its caption without measuring the destination", () =>
{
  const destination = "http:\\\\example.com";
  const source = content([text("See "), { type: "anchor", caption: [text("Ω "), fraction([text("1")], [text("2")])], destination }, text(" now")]);
  assert.deepEqual(equationStrings(source), ["See ", "Ω ", "1", "2", " now"]);
  const result = layoutEquation(source, measure);
  assert.deepEqual(result.links, [{ x: 24, y: 0, width: 18, height: 22, label: "Ω 12", destination }]);
  assert.deepEqual(result.runs.filter((run) => run.underlined).map((run) => run.text), ["Ω ", "1", "2"]);
});

test("invalid font measurements and style ratios fail instead of producing invalid SVG coordinates", () =>
{
  const source = content([text("x")]);
  for (const metric of [{ width: NaN, height: 10 }, { width: -1, height: 10 }, { width: 1, height: 0 }, { width: 1, height: Infinity }])
  {
    assert.throws(() => layoutEquation(source, () => metric), /measurement/i);
  }
  for (const style of [{ fractionDistance: -1 }, { fractionDistance: NaN }, { lineHeight: 0 }, { lineHeight: Infinity }])
  {
    assert.throws(() => layoutEquation({ ...source, ...style }, measure), /style/i);
  }
});

test("font measurement includes tall Unicode glyphs and descenders before placing fraction baselines", () =>
{
  const font = equationFont({ top: -8, bottom: 2 }, [{ text: "😀", width: 18, top: -10, bottom: 3 }, { text: "n", width: 6, top: -7, bottom: 1 }]);
  assert.equal(font.baseline, 10);
  assert.deepEqual(font.measure("😀"), { width: 18, height: 13 });
  const result = layoutEquation(content([fraction([text("😀")], [text("n")])]), font.measure);
  const numerator = result.runs[0]; const denominator = result.runs[1]; const bar = result.bars[0];
  assert.equal(numerator.y + font.baseline - 10, 0, "tall numerator starts at the allocated top");
  assert.ok(numerator.y + font.baseline + 3 < bar.y, "descenders must stay above the bar");
  assert.ok(denominator.y + font.baseline - 7 > bar.y, "denominator ink must stay below the bar");
  assert.equal(denominator.x + 6 / 2, bar.width / 2);
});

test("missing or invalid probes cannot be replaced with an estimated glyph width", () =>
{
  assert.throws(() => equationFont({ top: 0, bottom: 0 }, []), /not ready/);
  assert.throws(() => equationFont({ top: -8, bottom: 2 }, [{ text: "x", width: NaN, top: -7, bottom: 1 }]), /invalid/);
  const font = equationFont({ top: -8, bottom: 2 }, []);
  assert.throws(() => font.measure("unmeasured"), /unavailable/);
});
