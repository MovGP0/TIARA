const assert = require("node:assert/strict");
const { test } = require("node:test");
const { TextMemo } = require("../src/insert-text/memo.ts");
const { TextEntryActions } = require("../src/insert-text/actions.ts");
const { textToolsMenu } = require("../src/insert-text/menu.ts");
function entry(fileDialogsAvailable = true)
{
  const memo = new TextMemo(); const events = [];
  const actions = new TextEntryActions({ session: "entry", at: { x: 0, y: 0 }, fileDialogsAvailable },
    async () => events.push("submit"), async () => events.push("help"),
    { busy: (value) => events.push(["busy", value]), error: (value) => events.push(["error", value]), close: () => events.push("close") });
  return { memo, actions, events };
}

test("Save As writes the complete live source in Edit and View without accepting or changing it", async () =>
{
  for (const mode of ["Edit", "View"])
  {
    const { memo, actions, events } = entry(); const source = "Ω\\q(unknown)\n\\s(😀)";
    memo.input(source, { start: 1, end: source.length, direction: "backward" }); memo.changeMode(mode); const before = memo.getSnapshot();
    const calls = [];
    await actions.saveAs(memo, async (session, body) => { calls.push(["choose", session, body]); return "save-handle"; },
      async (...args) => calls.push(["write", ...args]));
    assert.deepEqual(calls, [["choose", "entry", source], ["write", "entry", "save-handle"]]);
    assert.equal(memo.getSnapshot(), before); assert.equal(events.includes("submit") || events.includes("close"), false);
  }
});

test("cancel writes nothing and every invocation asks for a destination again", async () =>
{
  const { memo, actions } = entry(); const before = memo.getSnapshot(); let choices = 0; const writes = [];
  const choose = async () => ++choices === 1 ? null : `handle-${choices}`;
  await actions.saveAs(memo, choose, async () => assert.fail("Canceled"));
  await actions.saveAs(memo, choose, async (_, token) => writes.push(token));
  await actions.saveAs(memo, choose, async (_, token) => writes.push(token));
  assert.equal(choices, 3); assert.deepEqual(writes, ["handle-2", "handle-3"]); assert.equal(memo.getSnapshot(), before);
});

test("a changed draft, mode, format or selection is rejected after choosing and before writing", async () =>
{
  for (const change of [(memo) => memo.insertSymbol(), (memo) => memo.changeMode("View"),
    (memo) => memo.select({ start: 0, end: 0, direction: "forward" })])
  {
    const { memo, actions, events } = entry(); let finish;
    const pending = actions.saveAs(memo, () => new Promise((resolve) => { finish = resolve; }), async () => assert.fail("Stale memo must not write"));
    change(memo); const changed = memo.getSnapshot(); finish("handle"); await pending;
    assert.equal(memo.getSnapshot(), changed); assert.ok(events.some((event) => event[0] === "error" && /changed/.test(event[1])));
  }
});

test("selection and write errors retain staged source and redo and allow retry", async () =>
{
  const { memo, actions, events } = entry(); memo.insertSymbol(); memo.undo(); const before = memo.getSnapshot();
  await actions.saveAs(memo, async () => { throw new Error("picker failed"); }, async () => assert.fail("No destination"));
  await actions.saveAs(memo, async () => "handle", async () => { throw new Error("write failed"); });
  assert.equal(memo.getSnapshot(), before); assert.equal(memo.getSnapshot().canRedo, true);
  assert.ok(events.some((event) => event[0] === "error" && /picker failed/.test(event[1])));
  assert.ok(events.some((event) => event[0] === "error" && /write failed/.test(event[1])));
  let saved = false; await actions.saveAs(memo, async () => "retry", async () => { saved = true; }); assert.equal(saved, true);
});

test("pending Save As excludes other actions through the completed write", async () =>
{
  const { memo, actions, events } = entry(); let finish;
  const pending = actions.saveAs(memo, async () => "handle", () => new Promise((resolve) => { finish = resolve; }));
  await new Promise((resolve) => setImmediate(resolve)); assert.equal(actions.busy, true);
  await actions.saveAs(memo, async () => assert.fail("No second picker"), async () => {});
  actions.insertSymbol(memo); await actions.send({ type: "cancel" }); await actions.help();
  assert.equal(memo.getSnapshot().body, ""); assert.equal(events.includes("submit") || events.includes("close"), false);
  finish(); await pending; assert.equal(actions.busy, false);
});

test("invalid Unicode, controls or oversized source is refused before selecting a destination", async () =>
{
  for (const source of ["\ud800", "a\0b", "x".repeat(65_537)])
  {
    const { memo, actions, events } = entry(); memo.input(source, { start: 0, end: 0, direction: "none" }); const before = memo.getSnapshot();
    await actions.saveAs(memo, async () => assert.fail("Invalid source"), async () => assert.fail("No write"));
    assert.equal(memo.getSnapshot(), before); assert.ok(events.some((event) => event[0] === "error" && event[1]));
  }
  const missing = entry(false); await missing.actions.saveAs(missing.memo, async () => assert.fail("No file service"), async () => {});
});

test("a Save As binding does not enable an absent Save binding and honors current availability", () =>
{
  let available = true; let calls = 0;
  const menu = () => textToolsMenu({ available: () => available, selectAll: () => {}, saveAs: { available: () => available, run: () => { calls++; } } });
  const item = menu().items.find((entry) => entry.id === "SaveAsMnu"); assert.equal(item.disabled, false); item.run(); assert.equal(calls, 1);
  available = false; item.run(); assert.equal(calls, 1); assert.equal(menu().items.find((entry) => entry.id === "SaveAsMnu").disabled, true);
  assert.equal(menu().items.find((entry) => entry.id === "SaveMnu").disabled, true);
});
