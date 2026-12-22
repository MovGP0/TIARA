const assert = require("node:assert/strict");
const { test } = require("node:test");
const { layoutEquation, equationStrings } = require("../src/formatted-text/layout.ts");
const { equationProbes, equationFonts } = require("../src/formatted-text/probes.ts");
const { TextMemo } = require("../src/insert-text/memo.ts");
const { TextEntryActions } = require("../src/insert-text/actions.ts");
const text = (value) => ({ type: "text", value });
const index = (base, subscript) => ({ type: "index", base, index: subscript });
const exponent = (base, power) => ({ type: "exponent", base, exponent: power });
const fraction = (numerator, denominator) => ({ type: "fraction", numerator, denominator });
const content = (...lines) => ({ lines, fractionDistance: 0.2, lineHeight: 1, exponentSize: 0.7, exponentOverlap: 0.1, indexSize: 0.7, indexOverlap: 0.1, specialOverlap: 0.1 });
const measure = (value, scale) => ({ width: [...value].length * 6 * scale, height: 10 * scale });
const near = (actual, expected) => assert.ok(Math.abs(actual - expected) < 1e-9, `${actual} != ${expected}`);

test("Index inserts the exact template at selection start, keeps selected text and restores format and range on Undo", () =>
{
  const memo = new TextMemo();
  memo.input("Ω😀selected", { start: 3, end: 11, direction: "backward" });
  const before = memo.getSnapshot();
  assert.equal(memo.insertIndex(), true);
  assert.equal(memo.getSnapshot().body, "Ω😀\\i(a,i)selected");
  assert.deepEqual(memo.getSnapshot().range, { start: 10, end: 10, direction: "none" });
  assert.equal(memo.getSnapshot().textFormat, "Tina");
  memo.undo(); assert.equal(memo.getSnapshot().body, before.body); assert.equal(memo.getSnapshot().textFormat, "Plain");
  assert.deepEqual(memo.getSnapshot().range, before.range);
  memo.redo(); assert.equal(memo.getSnapshot().textFormat, "Tina");
});

test("repeated and mixed template insertions keep one staged undo step per click", () =>
{
  const memo = new TextMemo();
  memo.insertFraction(); memo.insertExponent(); memo.insertIndex(); memo.insertIndex();
  assert.equal(memo.getSnapshot().body, "\\f(n,d)\\e(x,2)\\i(a,i)\\i(a,i)");
  memo.undo(); memo.undo(); assert.equal(memo.getSnapshot().body, "\\f(n,d)\\e(x,2)");
  assert.equal(memo.getSnapshot().textFormat, "Tina");
  memo.undo(); memo.undo(); assert.equal(memo.getSnapshot().body, ""); assert.equal(memo.getSnapshot().textFormat, "Plain");
});

test("Index draws a normal base and smaller lower subscript with additive widths and complete height", () =>
{
  const result = layoutEquation(content([text("A"), index([text("a")], [text("i")]), text("B")]), measure);
  near(result.width, 18 + 6 * 0.7); near(result.height, 10 * (1 - 0.1) + 10 * 0.7);
  assert.deepEqual(result.runs, [{ x: 0, y: 0, text: "A" }, { x: 6, y: 0, text: "a" },
    { x: 12, y: 9, text: "i", scale: 0.7 }, { x: 16.2, y: 0, text: "B" }]);
});

test("nested mixed scripts use their independent size ratios in both layout and probe plan", () =>
{
  const source = { ...content([index([text("a")], [exponent([text("b")], [index([text("c")], [text("d")])])])]), indexSize: 0.5, exponentSize: 0.8 };
  const probes = equationProbes(source).filter((probe) => probe.text);
  assert.deepEqual(probes.map((probe) => probe.text), ["a", "b", "c", "d"]);
  [1, 0.5, 0.4, 0.2].forEach((scale, at) => near(probes[at].scale, scale));
  const result = layoutEquation(source, measure);
  for (const probe of probes)
  {
    const run = result.runs.find((run) => run.text === probe.text);
    near(run.scale ?? 1, probe.scale);
  }
});

test("adjacent exponent and index bases share their normal center with upper and lower extents retained", () =>
{
  const result = layoutEquation(content([exponent([text("x")], [text("2")]), index([text("a")], [text("i")])]), measure);
  const byText = Object.fromEntries(result.runs.map((run) => [run.text, run]));
  near(byText.x.y, byText.a.y); assert.ok(byText["2"].y < byText.x.y && byText.i.y > byText.a.y);
  near(result.height, 7 - 1 + 10 + 7 - 1);
});

test("fractions in a lower script retain measured script-font gaps and bars", () =>
{
  const result = layoutEquation(content([index([text("a")], [fraction([text("n")], [text("d")])])], [text("next")]), measure);
  const n = result.runs.find((run) => run.text === "n"); const d = result.runs.find((run) => run.text === "d");
  assert.equal(n.scale, 0.7); assert.equal(d.scale, 0.7);
  near(d.y - n.y, 7 + 0.2 * 7);
  assert.ok(n.y + 7 < result.bars[0].y && d.y > result.bars[0].y);
  assert.ok(result.runs.at(-1).y >= d.y + 7);
});

test("empty Index arguments and custom overlap keep separate base and script envelopes", () =>
{
  const empty = layoutEquation(content([index([], [])]), measure);
  near(empty.width, 0); near(empty.height, 16);
  const custom = layoutEquation({ ...content([index([text("a")], [text("i")])]), indexSize: 0.5, indexOverlap: 0.25 }, measure);
  near(custom.width, 9); near(custom.height, 12.5); near(custom.runs[1].y, 7.5);
  assert.deepEqual(equationStrings(content([index([text("Ω")], [text("😀")])])), ["Ω", "😀"]);
});

test("lowered Unicode glyphs use actual script measurements and baseline instead of normal-font estimates", () =>
{
  const fonts = equationFonts([{ scale: 1, top: -8, bottom: 2 }, { scale: 0.7, top: -5, bottom: 2 }],
    [{ scale: 1, text: "a", width: 6, top: -7, bottom: 0 }, { scale: 0.7, text: "😀", width: 10.25, top: -6, bottom: 3 }]);
  const result = layoutEquation(content([index([text("a")], [text("😀")])]), fonts.measure);
  near(result.width, 16.25); near(result.height, 18);
  const script = result.runs[1];
  near(script.y + fonts.baseline(0.7) - 6, 9);
  near(script.y + fonts.baseline(0.7) + 3, result.height);
});

test("invalid Index styles and missing script metrics fail by name", () =>
{
  const source = content([index([text("a")], [text("i")])]);
  for (const style of [{ indexSize: 0 }, { indexSize: NaN }, { indexSize: Infinity }, { indexOverlap: -1 }, { indexOverlap: NaN }])
  {
    assert.throws(() => layoutEquation({ ...source, ...style }, measure), /style/i);
  }
  const fonts = equationFonts([{ scale: 1, top: -8, bottom: 2 }], [{ scale: 1, text: "a", width: 6, top: -7, bottom: 0 }]);
  assert.throws(() => layoutEquation(source, fonts.measure), /measurement.*unavailable/i);
});

test("pending, View and closed entry refuse Index before staged mutation", async () =>
{
  let finish;
  const memo = new TextMemo();
  const actions = new TextEntryActions({ session: "s", at: { x: 1, y: 2 }, helpAvailable: true }, async () => {},
    () => new Promise((resolve) => { finish = resolve; }), { busy: () => {}, error: () => {}, close: () => {} });
  const pending = actions.help(); const before = memo.getSnapshot(); actions.insertIndex(memo); assert.equal(memo.getSnapshot(), before);
  finish(); await pending; actions.insertIndex(memo); assert.equal(memo.getSnapshot().body, "\\i(a,i)");
  memo.changeMode("View"); const view = memo.getSnapshot(); actions.insertIndex(memo); assert.equal(memo.getSnapshot(), view);
  await actions.send({ type: "cancel" }); memo.changeMode("Edit"); const closed = memo.getSnapshot();
  actions.insertIndex(memo); assert.equal(memo.getSnapshot(), closed);
});

test("Index refuses excess source and invalid Unicode without changing staged format or redo", () =>
{
  for (const [body, start, reason] of [["x".repeat(65_530), 0, /65,536 UTF-8 bytes/], ["😀", 1, /incomplete Unicode/], ["bad\0text", 0, /unsupported control/]])
  {
    const memo = new TextMemo(); memo.input(body, { start, end: start, direction: "none" });
    memo.input("temporary", { start: 0, end: 0, direction: "none" }); memo.undo();
    const before = memo.getSnapshot(); assert.throws(() => memo.insertIndex(), reason); assert.equal(memo.getSnapshot(), before);
  }
});

test("large overlap, fractional bases and mixed scripts retain all glyphs and bars inside drawing bounds", () =>
{
  const source = { ...content([index([fraction([text("a")], [text("b")])], [exponent([text("c")], [text("d")])]), text("after")]), indexOverlap: 2 };
  const result = layoutEquation(source, measure);
  for (const run of result.runs)
  {
    const size = measure(run.text, run.scale ?? 1);
    assert.ok(run.x >= 0 && run.y >= 0);
    assert.ok(run.x + size.width <= result.width + 1e-9 && run.y + size.height <= result.height + 1e-9);
  }
  for (const bar of result.bars)
  {
    assert.ok(bar.x >= 0 && bar.y >= 0 && bar.y <= result.height && bar.x + bar.width <= result.width);
  }
});
