const assert = require("node:assert/strict");
const { test } = require("node:test");
const { layoutEquation, equationStrings } = require("../src/formatted-text/layout.ts");
const { TextMemo } = require("../src/insert-text/memo.ts");
const { TextEntryActions } = require("../src/insert-text/actions.ts");
const text = (value) => ({ type: "text", value });
const exponent = (base, power) => ({ type: "exponent", base, exponent: power });
const fraction = (numerator, denominator) => ({ type: "fraction", numerator, denominator });
const content = (...lines) => ({ lines, fractionDistance: 0.2, lineHeight: 1, exponentSize: 0.7, exponentOverlap: 0.1, indexSize: 0.7, indexOverlap: 0.1, specialOverlap: 0.1 });
const measure = (value, scale) => ({ width: [...value].length * 6 * scale, height: 10 * scale });
const near = (actual, expected) => assert.ok(Math.abs(actual - expected) < 1e-9, `${actual} != ${expected}`);

test("Exponent inserts the exact template at SelStart and keeps selection text, source format and history", () =>
{
  const memo = new TextMemo();
  memo.input("Ω😀selected", { start: 3, end: 11, direction: "backward" });
  const before = memo.getSnapshot();
  assert.equal(memo.insertExponent(), true);
  assert.equal(memo.getSnapshot().body, "Ω😀\\e(x,2)selected");
  assert.deepEqual(memo.getSnapshot().range, { start: 10, end: 10, direction: "none" });
  assert.equal(memo.getSnapshot().textFormat, "Tina");
  memo.undo(); assert.equal(memo.getSnapshot().body, before.body); assert.equal(memo.getSnapshot().textFormat, "Plain");
  assert.deepEqual(memo.getSnapshot().range, before.range);
  memo.redo(); assert.equal(memo.getSnapshot().textFormat, "Tina");
  memo.changeMode("View"); const view = memo.getSnapshot(); assert.equal(memo.insertExponent(), false); assert.equal(memo.getSnapshot(), view);
});

test("Exponent has a normal base, a reduced raised script, additive widths and complete bounds", () =>
{
  const result = layoutEquation(content([exponent([text("x")], [text("2")])]), measure);
  near(result.width, 6 + 6 * 0.7);
  near(result.height, 10 + 10 * 0.7 - 10 * 0.1);
  assert.deepEqual(result.runs, [{ x: 0, y: 6, text: "x" }, { x: 6, y: 0, text: "2", scale: 0.7 }]);
  assert.deepEqual(result.bars, []);
});

test("nested exponents measure each real script scale and leave adjacent normal text at the base center", () =>
{
  const calls = [];
  const result = layoutEquation(content([text("A"), exponent([text("x")], [exponent([text("y")], [text("z")])]), text("B")]), (value, scale) =>
  {
    calls.push([value, scale]); return measure(value, scale);
  });
  assert.ok(calls.some(([value, scale]) => value === "z" && Math.abs(scale - 0.7 ** 2) < 1e-9));
  near(result.width, 18 + 6 * 0.7 + 6 * 0.7 ** 2);
  const byText = Object.fromEntries(result.runs.map((run) => [run.text, run]));
  near(byText.A.y, byText.x.y); near(byText.B.y, byText.x.y);
  assert.ok(byText.z.y < byText.y.y && byText.y.y < byText.x.y);
  near(result.height, 10 + (7 + 4.9 - 0.7) - 1);
});

test("fractions inside exponents use the script font gap and retain visible bars within measured bounds", () =>
{
  const result = layoutEquation(content([exponent([text("x")], [fraction([text("n")], [text("d")])])], [text("next")]), measure);
  const numerator = result.runs.find((run) => run.text === "n");
  const denominator = result.runs.find((run) => run.text === "d");
  const bar = result.bars[0];
  assert.equal(numerator.scale, 0.7); assert.equal(denominator.scale, 0.7);
  near(denominator.y - numerator.y, 7 + 0.2 * 7);
  assert.ok(numerator.y + 7 < bar.y && denominator.y > bar.y);
  assert.ok(result.runs.at(-1).y >= denominator.y + 7);
});

test("empty exponent arguments and non-default ratios keep the base and script extents", () =>
{
  const empty = layoutEquation(content([exponent([], [])]), measure);
  near(empty.width, 0); near(empty.height, 16);
  const custom = layoutEquation({ ...content([exponent([text("x")], [text("2")])]), exponentSize: 0.5, exponentOverlap: 0.25 }, measure);
  near(custom.height, 12.5); near(custom.width, 9);
  assert.deepEqual(equationStrings(content([exponent([text("Ω")], [text("😀")])])), ["Ω", "😀"]);
});

test("Exponent refuses invalid style and font measurements instead of estimating script glyphs", () =>
{
  const source = content([exponent([text("x")], [text("2")])]);
  for (const style of [{ exponentSize: 0 }, { exponentSize: NaN }, { exponentSize: Infinity }, { exponentOverlap: -1 }, { exponentOverlap: NaN }])
  {
    assert.throws(() => layoutEquation({ ...source, ...style }, measure), /style/i);
  }
  assert.throws(() => layoutEquation(source, (value, scale) => scale === 1 ? measure(value, scale) : { width: NaN, height: 7 }), /measurement/i);
});

test("Exponent actions refuse pending and closed entry before staged insertion", async () =>
{
  let finish;
  const memo = new TextMemo();
  const actions = new TextEntryActions({ session: "s", at: { x: 1, y: 2 }, helpAvailable: true }, async () => {},
    () => new Promise((resolve) => { finish = resolve; }), { busy: () => {}, error: () => {}, close: () => {} });
  const pending = actions.help(); const before = memo.getSnapshot();
  actions.insertExponent(memo); assert.equal(memo.getSnapshot(), before);
  finish(); await pending;
  actions.insertExponent(memo); assert.equal(memo.getSnapshot().body, "\\e(x,2)");
  await actions.send({ type: "cancel" }); const closed = memo.getSnapshot();
  actions.insertExponent(memo); assert.equal(memo.getSnapshot(), closed);
});

test("probe plan separates repeated glyphs at each nested script size and includes empty argument font samples", () =>
{
  const { equationProbes } = require("../src/formatted-text/probes.ts");
  const probes = equationProbes(content([text("x"), exponent([text("x")], [exponent([text("x")], [text("x")])]), fraction([], [])]));
  const strings = probes.filter((probe) => probe.text === "x");
  assert.equal(strings.length, 3);
  strings.map((probe) => probe.scale).forEach((scale, index) => near(scale, 0.7 ** index));
  const samples = probes.filter((probe) => probe.text === "");
  assert.equal(samples.length, 3);
  assert.equal(new Set(probes.map((probe) => JSON.stringify(probe))).size, probes.length);
});

test("font sets use measured glyph widths and baselines at each script size without scaling base-font estimates", () =>
{
  const { equationFonts } = require("../src/formatted-text/probes.ts");
  const fonts = equationFonts([{ scale: 1, top: -8, bottom: 2 }, { scale: 0.7, top: -5, bottom: 2 }],
    [{ scale: 1, text: "x", width: 6, top: -7, bottom: 0 }, { scale: 0.7, text: "😀", width: 10.25, top: -6, bottom: 3 }]);
  assert.deepEqual(fonts.measure("x", 1), { width: 6, height: 10 });
  assert.deepEqual(fonts.measure("😀", 0.7), { width: 10.25, height: 9 });
  assert.equal(fonts.baseline(0.7), 6);
  const result = layoutEquation(content([exponent([text("x")], [text("😀")])]), fonts.measure);
  near(result.width, 6 + 10.25); near(result.height, 10 + 9 - 1);
  const script = result.runs[1];
  near(script.y + fonts.baseline(0.7) - 6, 0);
  assert.ok(script.y + fonts.baseline(0.7) + 3 <= result.height);
});

test("missing or invalid script metrics produce named errors and cannot use a different font size", () =>
{
  const { equationFonts } = require("../src/formatted-text/probes.ts");
  assert.throws(() => equationFonts([{ scale: 0, top: -8, bottom: 2 }], []), /measurement/i);
  assert.throws(() => equationFonts([{ scale: 1, top: -8, bottom: 2 }], [{ scale: 0.7, text: "x", width: 3, top: -4, bottom: 1 }]), /measurement/i);
  const fonts = equationFonts([{ scale: 1, top: -8, bottom: 2 }], []);
  assert.throws(() => fonts.measure("x", 0.7), /unavailable/);
  assert.throws(() => fonts.baseline(0.7), /unavailable/);
});

test("large overlap and nested fractions keep every glyph and bar inside complete drawing bounds", () =>
{
  const result = layoutEquation({ ...content([exponent([fraction([text("a")], [fraction([text("b")], [text("c")])])],
    [fraction([text("n")], [text("d")])]), text("after")]), exponentOverlap: 2 }, measure);
  for (const run of result.runs)
  {
    const size = measure(run.text, run.scale ?? 1);
    assert.ok(run.x >= 0 && run.y >= 0);
    assert.ok(run.x + size.width <= result.width + 1e-9);
    assert.ok(run.y + size.height <= result.height + 1e-9);
  }
  for (const bar of result.bars)
  {
    assert.ok(bar.x >= 0 && bar.y >= 0 && bar.y <= result.height);
    assert.ok(bar.x + bar.width <= result.width);
  }
});

test("Exponent size and Unicode refusals leave staged source, format and redo unchanged", () =>
{
  for (const [body, start] of [["x".repeat(65_530), 0], ["😀", 1], ["bad\0text", 0]])
  {
    const memo = new TextMemo();
    memo.input(body, { start, end: start, direction: "none" });
    memo.input("temporary", { start: 0, end: 0, direction: "none" });
    memo.undo();
    const before = memo.getSnapshot();
    assert.throws(() => memo.insertExponent());
    assert.equal(memo.getSnapshot(), before);
  }
});
