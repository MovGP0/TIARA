const assert = require("node:assert/strict");
const { test } = require("node:test");
const { TextMemo } = require("../src/insert-text/memo.ts");
const { TextEntryActions } = require("../src/insert-text/actions.ts");
const { textToolsMenu } = require("../src/insert-text/menu.ts");
function entry(fileDialogsAvailable = true)
{
  const memo = new TextMemo(); const events = [];
  const actions = new TextEntryActions({ session: "entry", at: { x: 0, y: 0 }, fileDialogsAvailable },
    async (...args) => events.push(["submit", ...args]), async () => events.push("help"),
    { busy: (value) => events.push(["busy", value]), error: (value) => events.push(["error", value]), close: (value) => events.push(["close", value]) });
  return { memo, actions, events };
}
const parsed = { lines: [[{ type: "text", value: "loaded" }]], fractionDistance: 0.2, lineHeight: 1,
  exponentSize: 0.7, exponentOverlap: 0.1, indexSize: 0.7, indexOverlap: 0.1, specialOverlap: 0.1 };
const noPreview = async () => assert.fail("Edit mode must not parse or load fonts");
const noShow = () => assert.fail("No preview expected");

test("Open replaces the complete Edit memo as one reversible formatted source edit", async () =>
{
  const { memo, actions, events } = entry();
  memo.input("before selected", { start: 7, end: 15, direction: "backward" }); const before = memo.getSnapshot();
  await actions.openFile(memo, async (session) => { assert.equal(session, "entry"); return "Ω\\s(b)\r\nnext\rlast"; }, noPreview, noShow);
  assert.equal(memo.getSnapshot().body, "Ω\\s(b)\nnext\nlast");
  assert.equal(memo.getSnapshot().textFormat, "Tina"); assert.equal(memo.getSnapshot().mode, "Edit");
  assert.deepEqual(memo.getSnapshot().range, { start: 0, end: 0, direction: "none" });
  memo.undo(); assert.equal(memo.getSnapshot().body, before.body); assert.deepEqual(memo.getSnapshot().range, before.range);
  assert.equal(memo.getSnapshot().textFormat, "Plain"); memo.redo(); assert.equal(memo.getSnapshot().body, "Ω\\s(b)\nnext\nlast");
  assert.equal(events.some((event) => event[0] === "submit" || event[0] === "close"), false);
});

test("cancel is a no-op while a present empty file clears the memo", async () =>
{
  const { memo, actions } = entry(); memo.insertSymbol(); const before = memo.getSnapshot();
  await actions.openFile(memo, async () => null, noPreview, noShow); assert.equal(memo.getSnapshot(), before);
  await actions.openFile(memo, async () => "", noPreview, noShow); assert.equal(memo.getSnapshot().body, "");
  assert.equal(memo.getSnapshot().textFormat, "Tina"); memo.undo(); assert.equal(memo.getSnapshot().body, before.body);
});

test("read failures preserve draft, mode, selection and redo for retry", async () =>
{
  const { memo, actions, events } = entry(); memo.insertSymbol(); memo.undo(); const before = memo.getSnapshot();
  await actions.openFile(memo, async () => { throw new Error("file unreadable"); }, noPreview, noShow);
  assert.equal(memo.getSnapshot(), before); assert.ok(events.some((event) => event[0] === "error" && /file unreadable/.test(event[1])));
  await actions.openFile(memo, async () => "loaded", noPreview, noShow); assert.equal(memo.getSnapshot().body, "loaded");
});

test("View waits for parsed content and fonts before atomically replacing source and preview", async () =>
{
  const { memo, actions } = entry(); memo.input("old", { start: 1, end: 2, direction: "forward" }); memo.changeMode("View");
  const before = memo.getSnapshot(); let finish;
  const pending = actions.openFile(memo, async () => "loaded", async (_, body, format) =>
  {
    assert.equal(body, "loaded"); assert.equal(format, "Tina"); assert.equal(memo.getSnapshot(), before);
    return new Promise((resolve) => { finish = resolve; });
  }, (value) => { assert.equal(value, parsed); assert.equal(memo.getSnapshot().body, "loaded"); });
  await new Promise((resolve) => setImmediate(resolve)); assert.equal(memo.getSnapshot(), before); assert.equal(actions.busy, true);
  finish(parsed); await pending; assert.equal(memo.getSnapshot().mode, "View"); assert.equal(memo.getSnapshot().body, "loaded");
  memo.changeMode("Edit"); memo.undo(); assert.equal(memo.getSnapshot().body, "old"); assert.equal(memo.getSnapshot().textFormat, "Plain");
});

test("a loaded invalid View source remains available in Edit after an owner check", async () =>
{
  const { memo, actions, events } = entry(); memo.input("old", { start: 0, end: 0, direction: "none" }); memo.changeMode("View"); const calls = [];
  await actions.openFile(memo, async () => "\\f(n", async (_, body, format) =>
  {
    calls.push([body, format]); if (format === "Tina") { throw new Error("Fraction is missing its closing parenthesis"); } return parsed;
  }, noShow);
  assert.deepEqual(calls, [["\\f(n", "Tina"], ["\\f(n", "Plain"]]);
  assert.equal(memo.getSnapshot().body, "\\f(n"); assert.equal(memo.getSnapshot().mode, "Edit");
  assert.ok(events.some((event) => event[0] === "error" && /Fraction/.test(event[1])));
  memo.undo(); assert.equal(memo.getSnapshot().body, "old");
});

test("a stale post-font owner check cannot replace the existing View memo", async () =>
{
  const { memo, actions, events } = entry(); memo.insertSymbol(); memo.changeMode("View"); const before = memo.getSnapshot();
  await actions.openFile(memo, async () => "loaded", async () => { throw new Error("scope changed"); }, noShow);
  assert.equal(memo.getSnapshot(), before); assert.ok(events.some((event) => event[0] === "error" && /scope changed/.test(event[1])));
});

test("a late View refresh cannot replace a changed draft mode or selection", async () =>
{
  for (const mutate of [(memo) => memo.changeMode("Edit"), (memo) => memo.select({ start: 0, end: 0, direction: "forward" })])
  {
    const { memo, actions, events } = entry(); memo.changeMode("View"); let finish;
    const pending = actions.openFile(memo, async () => "loaded", () => new Promise((resolve) => { finish = resolve; }), noShow);
    await new Promise((resolve) => setImmediate(resolve)); mutate(memo); const changed = memo.getSnapshot();
    finish(parsed); await pending; assert.equal(memo.getSnapshot(), changed);
    assert.ok(events.some((event) => event[0] === "error" && /changed/.test(event[1])));
  }
});

test("pending Open excludes other text actions and rejects a changed memo or mode", async () =>
{
  const { memo, actions, events } = entry(); let finish;
  const pending = actions.openFile(memo, () => new Promise((resolve) => { finish = resolve; }), noPreview, noShow);
  actions.insertSymbol(memo); await actions.openFile(memo, async () => assert.fail("No repeated dialog"), noPreview, noShow);
  await actions.send({ type: "cancel" }); await actions.help(); assert.equal(memo.getSnapshot().body, "");
  assert.equal(events.some((event) => event[0] === "submit" || event[0] === "close"), false);
  memo.input("new edit", { start: 8, end: 8, direction: "none" }); const changed = memo.getSnapshot();
  finish("loaded"); await pending; assert.equal(memo.getSnapshot(), changed);
});

test("invalid source, unavailable service and closed entry never alter the memo", async () =>
{
  const { memo, actions } = entry(); memo.insertSymbol(); const before = memo.getSnapshot();
  for (const source of ["a\0b", "\ud800", "x".repeat(65_537)])
  {
    await actions.openFile(memo, async () => source, noPreview, noShow); assert.equal(memo.getSnapshot(), before);
  }
  const absent = entry(false); await absent.actions.openFile(absent.memo, async () => assert.fail("Unavailable dialog"), noPreview, noShow);
  await actions.send({ type: "cancel" }); await actions.openFile(memo, async () => assert.fail("Closed entry"), noPreview, noShow);
});

test("Open menu dispatch uses the current entry availability and remains separate from Save", () =>
{
  let available = true; let calls = 0;
  const menu = () => textToolsMenu({ available: () => available, selectAll: () => {}, open: { available: () => available, run: () => { calls++; } } });
  const open = menu().items.find((item) => item.id === "OpenMnu"); assert.equal(open.disabled, false); open.run(); assert.equal(calls, 1);
  available = false; open.run(); assert.equal(calls, 1); assert.equal(menu().items.find((item) => item.id === "OpenMnu").disabled, true);
  assert.equal(menu().items.find((item) => item.id === "SaveMnu").disabled, true);
});
