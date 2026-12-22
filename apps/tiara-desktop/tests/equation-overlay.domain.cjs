const assert = require("node:assert/strict");
const { test } = require("node:test");
const { layoutEquation, equationStrings } = require("../src/formatted-text/layout.ts");
const { equationProbes, equationFonts } = require("../src/formatted-text/probes.ts");
const { TextMemo } = require("../src/insert-text/memo.ts");
const { TextEntryActions } = require("../src/insert-text/actions.ts");
const text = (value) => ({ type: "text", value });
const overlay = (base, accent) => ({ type: "overlay", base, accent });
const exponent = (base, power) => ({ type: "exponent", base, exponent: power });
const index = (base, subscript) => ({ type: "index", base, index: subscript });
const fraction = (numerator, denominator) => ({ type: "fraction", numerator, denominator });
const content = (...lines) => ({ lines, fractionDistance: 0.2, lineHeight: 1, exponentSize: 0.7, exponentOverlap: 0.1, indexSize: 0.7, indexOverlap: 0.1, specialOverlap: 0.1 });
const measure = (value, scale) => ({ width: [...value].length * 6 * scale, height: 10 * scale });
const near = (actual, expected) => assert.ok(Math.abs(actual - expected) < 1e-9, `${actual} != ${expected}`);

test("Special character inserts exact overlay source without replacing the selected text or composing Unicode", () =>
{
  const memo = new TextMemo(); memo.input("Ω😀selected", { start: 3, end: 11, direction: "backward" });
  const before = memo.getSnapshot(); memo.insertSpecialCharacter();
  assert.equal(memo.getSnapshot().body, "Ω😀\\o(U,^)selected");
  assert.deepEqual(memo.getSnapshot().range, { start: 10, end: 10, direction: "none" });
  assert.equal(memo.getSnapshot().textFormat, "Tina");
  memo.undo(); assert.equal(memo.getSnapshot().body, before.body); assert.equal(memo.getSnapshot().textFormat, "Plain");
  assert.deepEqual(memo.getSnapshot().range, before.range);
  memo.redo(); memo.insertSpecialCharacter(); assert.equal(memo.getSnapshot().body, "Ω😀\\o(U,^)\\o(U,^)selected");
  memo.undo(); assert.equal(memo.getSnapshot().body, "Ω😀\\o(U,^)selected");
});

test("overlay uses the wider base and centers the raised accent independently", () =>
{
  const result = layoutEquation(content([overlay([text("UU")], [text("^")])]), measure);
  assert.equal(result.width, 12); assert.equal(result.height, 19);
  assert.deepEqual(result.runs, [{ x: 0, y: 9, text: "UU" }, { x: 3, y: 0, text: "^" }]);
  assert.deepEqual(result.bars, []);
});

test("a wider accent centers the narrower base without adding their widths", () =>
{
  const result = layoutEquation(content([overlay([text("U")], [text("^^^")])]), measure);
  assert.equal(result.width, 18); assert.deepEqual(result.runs, [{ x: 6, y: 9, text: "U" }, { x: 0, y: 0, text: "^^^" }]);
  near(result.runs[0].x + 6 / 2, result.runs[1].x + 18 / 2);
});

test("adjacent normal text shares the base center and multiline layout retains complete overlay height", () =>
{
  const result = layoutEquation(content([text("A"), overlay([text("U")], [text("^")]), text("B")], [], [text("last")]), measure);
  assert.deepEqual(result.runs.slice(0, 4).map((run) => [run.text, run.y]), [["A", 9], ["U", 9], ["^", 0], ["B", 9]]);
  near(result.runs.at(-1).y, 29); near(result.height, 39);
});

test("overlays keep the enclosing script scale for both arguments while nested scripts retain their own ratios", () =>
{
  const source = content([exponent([overlay([text("U")], [text("^")])], [index([overlay([text("V")], [text("~")])], [overlay([text("W")], [text("-")])])])]);
  const probes = equationProbes(source).filter((probe) => probe.text);
  const expected = { U: 1, "^": 1, V: 0.7, "~": 0.7, W: 0.49, "-": 0.49 };
  for (const probe of probes)
  {
    near(probe.scale, expected[probe.text]);
  }
  const result = layoutEquation(source, measure);
  for (const run of result.runs)
  {
    near(run.scale ?? 1, expected[run.text]);
  }
  assert.deepEqual(equationStrings(source), ["U", "^", "V", "~", "W", "-"]);
});

test("empty overlay arguments and custom overlap retain separate font envelopes", () =>
{
  const empty = layoutEquation(content([overlay([], [])]), measure);
  assert.equal(empty.width, 0); assert.equal(empty.height, 19);
  const custom = layoutEquation({ ...content([overlay([text("U")], [text("^")])]), specialOverlap: 0.4 }, measure);
  assert.equal(custom.height, 16); assert.equal(custom.runs[0].y, 6); assert.equal(custom.runs[1].y, 0);
});

test("Unicode overlay width and baseline use exact measured glyphs rather than a precomposed replacement", () =>
{
  const fonts = equationFonts([{ scale: 1, top: -8, bottom: 2 }],
    [{ scale: 1, text: "U", width: 6, top: -7, bottom: 0 }, { scale: 1, text: "😀", width: 18.125, top: -10, bottom: 3 }]);
  const result = layoutEquation(content([overlay([text("U")], [text("😀")])]), fonts.measure);
  near(result.width, 18.125); near(result.height, 13 * (2 - 0.1));
  near(result.runs[0].x, (18.125 - 6) / 2);
  near(result.runs[1].y + fonts.baseline(1) - 10, 0);
  assert.equal(result.runs[0].text, "U"); assert.equal(result.runs[1].text, "😀");
});

test("invalid overlap and missing accent metrics give named errors", () =>
{
  const source = content([overlay([text("U")], [text("^")])]);
  for (const specialOverlap of [-1, NaN, Infinity])
  {
    assert.throws(() => layoutEquation({ ...source, specialOverlap }, measure), /style/i);
  }
  const fonts = equationFonts([{ scale: 1, top: -8, bottom: 2 }], [{ scale: 1, text: "U", width: 6, top: -7, bottom: 0 }]);
  assert.throws(() => layoutEquation(source, fonts.measure), /measurement.*unavailable/i);
});

test("Special character refuses pending, View and closed entry before staged mutation", async () =>
{
  let finish; const memo = new TextMemo();
  const actions = new TextEntryActions({ session: "s", at: { x: 1, y: 2 }, helpAvailable: true }, async () => {},
    () => new Promise((resolve) => { finish = resolve; }), { busy: () => {}, error: () => {}, close: () => {} });
  const pending = actions.help(); const before = memo.getSnapshot(); actions.insertSpecialCharacter(memo); assert.equal(memo.getSnapshot(), before);
  finish(); await pending; actions.insertSpecialCharacter(memo); assert.equal(memo.getSnapshot().body, "\\o(U,^)");
  memo.changeMode("View"); const view = memo.getSnapshot(); actions.insertSpecialCharacter(memo); assert.equal(memo.getSnapshot(), view);
  await actions.send({ type: "cancel" }); memo.changeMode("Edit"); const closed = memo.getSnapshot();
  actions.insertSpecialCharacter(memo); assert.equal(memo.getSnapshot(), closed);
});

test("Special character size, control and Unicode errors preserve staged source, format and redo", () =>
{
  for (const [body, start, reason] of [["x".repeat(65_530), 0, /65,536 UTF-8 bytes/], ["😀", 1, /incomplete Unicode/], ["bad\0text", 0, /unsupported control/]])
  {
    const memo = new TextMemo(); memo.input(body, { start, end: start, direction: "none" });
    memo.input("temporary", { start: 0, end: 0, direction: "none" }); memo.undo();
    const before = memo.getSnapshot(); assert.throws(() => memo.insertSpecialCharacter(), reason); assert.equal(memo.getSnapshot(), before);
  }
});

test("fractional overlay arguments and large overlap retain all bars and glyphs inside the drawing", () =>
{
  const source = { ...content([overlay([fraction([text("U")], [text("V")])], [index([text("n")], [text("i")])]), text("after")]), specialOverlap: 2 };
  const result = layoutEquation(source, measure);
  for (const run of result.runs)
  {
    const size = measure(run.text, run.scale ?? 1);
    assert.ok(run.x >= 0 && run.y >= 0 && run.x + size.width <= result.width + 1e-9 && run.y + size.height <= result.height + 1e-9);
  }
  for (const bar of result.bars)
  {
    assert.ok(bar.x >= 0 && bar.y >= 0 && bar.y <= result.height && bar.x + bar.width <= result.width);
  }
});
