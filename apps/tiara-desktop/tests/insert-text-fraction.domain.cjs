const assert = require("node:assert/strict");
const { test } = require("node:test");
const { TextMemo } = require("../src/insert-text/memo.ts");
const { TextEntryActions } = require("../src/insert-text/actions.ts");
const { FRACTION_TEMPLATE } = require("../src/insert-text/domain.ts");
const parsed = { lines: [[{ type: "fraction", numerator: [{ type: "text", value: "n" }], denominator: [{ type: "text", value: "d" }] }]], fractionDistance: 0.2, lineHeight: 1 };

function entry()
{
  const memo = new TextMemo(); const events = [];
  const actions = new TextEntryActions({ session: "entry", at: { x: 1, y: 2 }, helpAvailable: true, clipboardAvailable: true },
    async (session, action) => events.push(["submit", session, action]), async () => events.push("help"),
    { busy: () => {}, error: (value) => events.push(["error", value]), close: (accepted) => events.push(["close", accepted]) });
  return { memo, actions, events };
}

test("Fraction inserts the exact native template at SelStart without deleting a selected range", () =>
{
  const { memo, actions, events } = entry();
  memo.input("A😀selectedZ", { start: 3, end: 11, direction: "backward" });
  const before = memo.getSnapshot();
  assert.equal(FRACTION_TEMPLATE, "\\f(n,d)");
  actions.insertFraction(memo);
  assert.equal(memo.getSnapshot().body, "A😀\\f(n,d)selectedZ");
  assert.deepEqual(memo.getSnapshot().range, { start: 10, end: 10, direction: "none" });
  assert.equal(memo.getSnapshot().textFormat, "Tina");
  assert.deepEqual(events, [["error", ""]]);
  memo.undo(); assert.equal(memo.getSnapshot().body, before.body); assert.equal(memo.getSnapshot().textFormat, "Plain");
  assert.deepEqual(memo.getSnapshot().range, before.range);
  memo.redo(); assert.equal(memo.getSnapshot().textFormat, "Tina");
});

test("repeated Fraction clicks append templates and each click is a separate staged edit", () =>
{
  const { memo, actions } = entry(); actions.insertFraction(memo); actions.insertFraction(memo);
  assert.equal(memo.getSnapshot().body, "\\f(n,d)\\f(n,d)");
  memo.undo(); assert.equal(memo.getSnapshot().body, "\\f(n,d)");
  memo.undo(); assert.equal(memo.getSnapshot().body, ""); assert.equal(memo.getSnapshot().textFormat, "Plain");
});

test("View requests the current format and source before switching mode without accepting the note", async () =>
{
  const { memo, actions, events } = entry(); actions.insertFraction(memo);
  const before = memo.getSnapshot();
  await actions.view(memo, async (session, body, format) =>
  {
    assert.equal(session, "entry"); assert.equal(body, "\\f(n,d)"); assert.equal(format, "Tina");
    assert.equal(memo.getSnapshot(), before); return parsed;
  }, (content) => { assert.equal(memo.getSnapshot().mode, "Edit"); events.push(["preview", content]); });
  assert.equal(memo.getSnapshot().mode, "View");
  assert.equal(memo.getSnapshot().body, before.body);
  assert.equal(events.some((event) => Array.isArray(event) && event[0] === "submit"), false);
  await actions.view(memo, async () => assert.fail("Repeated View is a no-op"), () => {});
  actions.insertFraction(memo); assert.equal(memo.getSnapshot().body, before.body);
});

test("plain View preserves legacy source interpretation and parser failure leaves Edit open for retry", async () =>
{
  const { memo, actions, events } = entry(); memo.input("\\f(n,d)", { start: 7, end: 7, direction: "none" });
  const before = memo.getSnapshot();
  await actions.view(memo, async (_, body, format) => { assert.equal(body, before.body); assert.equal(format, "Plain"); throw new Error("parse unavailable"); }, () => assert.fail("No invalid preview"));
  assert.equal(memo.getSnapshot(), before);
  assert.ok(events.some((event) => Array.isArray(event) && /parse unavailable/.test(event[1])));
  await actions.view(memo, async () => parsed, () => {}); assert.equal(memo.getSnapshot().mode, "View");
});

test("pending View excludes all other actions and stale parsed content cannot change the draft mode", async () =>
{
  const { memo, actions, events } = entry(); actions.insertFraction(memo); let finish;
  const pending = actions.view(memo, () => new Promise((resolve) => { finish = resolve; }), () => assert.fail("No stale preview"));
  actions.insertFraction(memo);
  await actions.view(memo, async () => assert.fail("No repeated View"), () => {});
  await actions.cut(memo, async () => assert.fail("No Cut")); await actions.paste(memo, async () => assert.fail("No Paste"));
  await actions.help(); await actions.send({ type: "acceptEquation", body: "\\f(n,d)" });
  assert.equal(events.includes("help") || events.some((event) => Array.isArray(event) && event[0] === "submit"), false);
  memo.input("changed", { start: 7, end: 7, direction: "none" }); const changed = memo.getSnapshot();
  finish(parsed); await pending; assert.equal(memo.getSnapshot(), changed);
});

test("formatted acceptance validates before dispatch and closes as accepted only after success", async () =>
{
  const { actions, events } = entry();
  await actions.send({ type: "acceptEquation", body: "bad\0text" });
  assert.equal(events.some((event) => Array.isArray(event) && event[0] === "submit"), false);
  await actions.send({ type: "acceptEquation", body: "\\f(n,d)" });
  assert.deepEqual(events.find((event) => Array.isArray(event) && event[0] === "submit"), ["submit", "entry", { type: "acceptEquation", body: "\\f(n,d)" }]);
  assert.deepEqual(events.at(-1), ["close", true]);
});

test("closed entries refuse insertion and View before modifying staged data", async () =>
{
  const { actions, memo } = entry(); await actions.send({ type: "cancel" }); const before = memo.getSnapshot();
  actions.insertFraction(memo); await actions.view(memo, async () => assert.fail("No closed preview"), () => {});
  assert.equal(memo.getSnapshot(), before);
});

test("Fraction refuses excess source, controls and a split Unicode character without changing history", () =>
{
  for (const [body, start] of [["x".repeat(65_530), 0], ["bad\0text", 0], ["😀", 1]])
  {
    const { actions, memo, events } = entry();
    memo.input(body, { start, end: start, direction: "none" });
    const before = memo.getSnapshot();
    actions.insertFraction(memo);
    assert.equal(memo.getSnapshot(), before);
    assert.ok(events.some((event) => Array.isArray(event) && event[0] === "error" && event[1]));
  }
});

test("formatted state survives source replacement and staged history until Undo crosses the Fraction insertion", () =>
{
  const { actions, memo } = entry();
  actions.insertFraction(memo);
  memo.input("", { start: 0, end: 0, direction: "none" });
  assert.equal(memo.getSnapshot().textFormat, "Tina");
  memo.undo();
  assert.equal(memo.getSnapshot().body, "\\f(n,d)");
  assert.equal(memo.getSnapshot().textFormat, "Tina");
  memo.undo();
  assert.equal(memo.getSnapshot().body, "");
  assert.equal(memo.getSnapshot().textFormat, "Plain");
});
