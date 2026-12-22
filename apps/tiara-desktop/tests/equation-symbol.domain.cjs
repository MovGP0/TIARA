const assert = require("node:assert/strict");
const { test } = require("node:test");
const { SymbolFontManager } = require("../src/formatted-text/symbol-font.ts");
const { equationProbes, equationFonts } = require("../src/formatted-text/probes.ts");
const { equationStrings, layoutEquation } = require("../src/formatted-text/layout.ts");
const { prepareTextPreview } = require("../src/insert-text/preview.ts");
const { TextMemo } = require("../src/insert-text/memo.ts");
const { TextEntryActions } = require("../src/insert-text/actions.ts");
const text = (value) => ({ type: "text", value });
const symbol = (...content) => ({ type: "symbol", content });
const content = (...nodes) => ({ lines: [nodes], fractionDistance: 0.2, lineHeight: 1, exponentSize: 0.7, exponentOverlap: 0.1, indexSize: 0.7, indexOverlap: 0.1, specialOverlap: 0.1 });
function resource()
{
  return { font: { family: "Test Symbol", firstCharacter: 0xf020,
    glyphs: [0xf020, 0xf04d, 0xf062, 0xf067, 0xf06a, 0xf077, 0xf0ff].map((code, i) => ({ code, glyph: i + 1 })) }, bytes: [1, 2, 3] };
}
function deferred()
{
  let resolve; let reject;
  const promise = new Promise((yes, no) => { resolve = yes; reject = no; });
  return { promise, resolve, reject };
}

test("Symbol uses the complete font mapping, including direct private codes, without a Unicode substitution", async () =>
{
  const received = [];
  const manager = new SymbolFontManager({ read: async () => resource(), load: async (...args) => received.push(args) });
  const face = await manager.load();
  assert.equal(face.encode("bwÿ"), "\uf062\uf077\uf0ff");
  assert.equal(face.encode("\uf062"), "\uf062");
  assert.equal(face.sample, "\uf04d\uf067\uf06a");
  assert.equal(face.cssFamily, '"TIARA Symbol"');
  assert.deepEqual(received, [["TIARA Symbol", new Uint8Array([1, 2, 3])]]);
  assert.ok(Object.isFrozen(face));
  for (const [source, code] of [["a", "0061"], ["β", "03B2"], ["😀", "1F600"], ["\ud800", "D800"]])
  {
    assert.throws(() => face.encode(source), new RegExp(`Test Symbol.*U\\+${code}`));
  }
});

test("font requests coalesce and keep immutable bytes and mapping across an asynchronous load", async () =>
{
  const input = resource(); const wait = deferred(); let reads = 0; let loaded;
  const manager = new SymbolFontManager({ read: async () => { reads++; return input; }, load: async (_, bytes) => { loaded = bytes; await wait.promise; } });
  const first = manager.load(); assert.equal(manager.load(), first);
  await new Promise((resolve) => setImmediate(resolve));
  input.font.firstCharacter = 0; input.font.glyphs.length = 0; input.bytes[0] = 9;
  wait.resolve(); const face = await first;
  assert.equal(face.encode("b"), "\uf062"); assert.deepEqual(loaded, new Uint8Array([1, 2, 3]));
  assert.equal(await manager.load(), face); assert.equal(reads, 1);
});

test("a failed font load can be retried, with no cached Latin fallback", async () =>
{
  let attempts = 0;
  const manager = new SymbolFontManager({ read: async () => resource(), load: async () => { if (++attempts === 1) { throw new Error("font load refused"); } } });
  await assert.rejects(manager.load(), /font load refused/);
  assert.equal((await manager.load()).encode("w"), "\uf077"); assert.equal(attempts, 2);
});

test("malformed font resources fail before the font provider runs", async () =>
{
  for (const change of [
    (r) => { r.font.family = ""; }, (r) => { r.font.firstCharacter = 0xf021; },
    (r) => { r.font.glyphs[1].code = 0xd800; }, (r) => { r.font.glyphs[1].code = r.font.glyphs[0].code; },
    (r) => { r.font.glyphs[1].glyph = 0; }, (r) => { r.font.glyphs[1].glyph = 1.5; },
    (r) => { r.bytes = []; }, (r) => { r.bytes[0] = 256; }, (r) => { r.bytes[0] = NaN; },
  ])
  {
    const input = resource(); change(input);
    const manager = new SymbolFontManager({ read: async () => input, load: async () => assert.fail("Invalid font must not load") });
    await assert.rejects(manager.load(), /resource is invalid/);
  }
});

test("font samples fall back to actual mapped characters when Mgj is unavailable", async () =>
{
  const input = resource(); input.font.glyphs = [input.font.glyphs[0], input.font.glyphs[2]];
  const manager = new SymbolFontManager({ read: async () => input, load: async () => {} });
  assert.equal((await manager.load()).sample, "\uf020\uf062");
});

test("nested Symbol scopes retain family and script scale then restore normal siblings", () =>
{
  const source = content(text("b"), symbol({ type: "exponent", base: [text("b")], exponent: [symbol(text("w"))] }), text("w"));
  assert.deepEqual(equationProbes(source).filter((p) => p.text), [
    { text: "b", scale: 1 }, { text: "b", scale: 1, font: "Symbol" },
    { text: "w", scale: 0.7, font: "Symbol" }, { text: "w", scale: 1 },
  ]);
  assert.deepEqual(equationStrings(source), ["b", "w"]);
  const result = layoutEquation(source, (value, scale, font) => ({ width: value.length * (font === "Symbol" ? 13 : 5) * scale, height: 10 * scale }));
  assert.deepEqual(result.runs.map((r) => [r.text, r.font, r.scale]), [["b", undefined, undefined], ["b", "Symbol", undefined], ["w", "Symbol", 0.7], ["w", undefined, undefined]]);
  assert.equal(result.width, 5 + 13 + 13 * 0.7 + 5);
});

test("each family and size has independent measured widths and baseline envelopes", () =>
{
  const fonts = equationFonts([{ scale: 1, top: -8, bottom: 2 }, { scale: 1, font: "Symbol", top: -12, bottom: 3 }, { scale: 0.7, font: "Symbol", top: -9, bottom: 2 }],
    [{ scale: 1, text: "b", width: 5, top: -7, bottom: 0 }, { scale: 1, font: "Symbol", text: "b", width: 13, top: -11, bottom: 4 },
      { scale: 0.7, font: "Symbol", text: "b", width: 9.25, top: -8, bottom: 1 }]);
  assert.deepEqual(fonts.measure("b", 1), { width: 5, height: 10 });
  assert.deepEqual(fonts.measure("b", 1, "Symbol"), { width: 13, height: 16 });
  assert.deepEqual(fonts.measure("b", 0.7, "Symbol"), { width: 9.25, height: 11 });
  assert.equal(fonts.baseline(1), 8); assert.equal(fonts.baseline(1, "Symbol"), 12);
  assert.throws(() => fonts.measure("b", 0.7, "Text"), /unavailable/);
});

test("all nested two-argument formats inherit Symbol, including empty scopes", () =>
{
  const source = content(symbol({ type: "fraction", numerator: [{ type: "index", base: [text("b")], index: [text("w")] }],
    denominator: [{ type: "overlay", base: [text("M")], accent: [text("j")] }] }), symbol());
  assert.ok(equationProbes(source).filter((p) => p.text).every((p) => p.font === "Symbol"));
  assert.ok(layoutEquation(source, (_, scale) => ({ width: 6 * scale, height: 10 * scale })).runs.every((r) => r.font === "Symbol"));
  assert.ok(equationProbes(content(symbol())).some((p) => p.font === "Symbol" && p.text === ""));
});

test("Symbol inserts the exact native template, preserves selected text and has one reversible staged edit", () =>
{
  const memo = new TextMemo(); memo.input("A😀selected", { start: 3, end: 11, direction: "backward" }); const before = memo.getSnapshot();
  memo.insertSymbol(); assert.equal(memo.getSnapshot().body, "A😀\\s(b)selected");
  assert.deepEqual(memo.getSnapshot().range, { start: 8, end: 8, direction: "none" }); assert.equal(memo.getSnapshot().textFormat, "Tina");
  memo.undo(); assert.equal(memo.getSnapshot().body, before.body); assert.deepEqual(memo.getSnapshot().range, before.range); assert.equal(memo.getSnapshot().textFormat, "Plain");
  memo.redo(); memo.changeMode("View"); assert.equal(memo.insertSymbol(), false);
});

test("preview waits for fonts and rechecks the source before the View mode changes", async () =>
{
  const memo = new TextMemo(); const errors = []; let closes = 0;
  const actions = new TextEntryActions({ session: "entry", at: { x: 0, y: 0 } }, async () => { closes++; }, async () => {},
    { busy: () => {}, error: (e) => errors.push(e), close: () => { closes++; } });
  actions.insertSymbol(memo); const wait = deferred(); let reads = 0;
  const parsed = content(symbol(text("b")));
  const preview = () => prepareTextPreview(async () => { reads++; return parsed; }, async () => wait.promise);
  const pending = actions.view(memo, preview, (value) => assert.equal(value, parsed));
  await new Promise((resolve) => setImmediate(resolve));
  assert.equal(reads, 1); assert.equal(memo.getSnapshot().mode, "Edit"); assert.equal(actions.busy, true);
  actions.insertSymbol(memo); await actions.send({ type: "cancel" }); assert.equal(closes, 0);
  wait.resolve(); await pending; assert.equal(reads, 2); assert.equal(memo.getSnapshot().mode, "View");
  assert.ok(errors.every((e) => e === ""));
});

test("font failure or stale post-load entry leaves Edit unchanged for retry", async () =>
{
  const parsed = content(symbol(text("b")));
  await assert.rejects(prepareTextPreview(async () => parsed, async () => { throw new Error("font unavailable"); }), /font unavailable/);
  let reads = 0;
  await assert.rejects(prepareTextPreview(async () => { if (++reads === 2) { throw new Error("scope changed"); } return parsed; }, async () => {}), /scope changed/);
  reads = 0;
  await assert.rejects(prepareTextPreview(async () => ++reads === 1 ? parsed : content(symbol(text("w"))), async () => {}), /source changed/);
  let ordinary = 0;
  const plain = content(text("\\s(b)"));
  assert.equal(await prepareTextPreview(async () => { ordinary++; return plain; }, async () => assert.fail("Plain text requires no Symbol font")), plain);
  assert.equal(ordinary, 1);
});
