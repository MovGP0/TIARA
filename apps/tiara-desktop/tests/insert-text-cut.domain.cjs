const assert = require("node:assert/strict");
const { test } = require("node:test");
const { TextMemo } = require("../src/insert-text/memo.ts");
const { TextEntryActions } = require("../src/insert-text/actions.ts");
const { textToolsMenu, isTextCut, textHistoryShortcut } = require("../src/insert-text/menu.ts");

function entry(available = true)
{
  const events = []; const memo = new TextMemo();
  memo.input("aΩ😀\nZtail", { start: 1, end: 6, direction: "backward" });
  const actions = new TextEntryActions({ session: "entry", at: { x: 1, y: 2 }, helpAvailable: true, clipboardAvailable: available },
    async (_, action) => events.push(["submit", action]), async () => events.push("help"),
    { busy: () => {}, error: (value) => events.push(["error", value]), close: () => events.push("close") });
  return { actions, memo, events };
}

test("Cut writes captured Unicode selection before one staged deletion and supports undo and redo", async () =>
{
  const { actions, memo, events } = entry(); const before = memo.getSnapshot();
  await actions.cut(memo, async (session, text) =>
  {
    assert.equal(memo.getSnapshot(), before);
    assert.equal(session, "entry"); assert.equal(text, "Ω😀\nZ");
  });
  assert.equal(memo.getSnapshot().body, "atail");
  assert.deepEqual(memo.getSnapshot().range, { start: 1, end: 1, direction: "none" });
  assert.equal(events.some((event) => event === "close" || Array.isArray(event) && event[0] === "submit"), false);
  memo.undo(); assert.equal(memo.getSnapshot().body, before.body); assert.deepEqual(memo.getSnapshot().range, before.range);
  memo.redo(); assert.equal(memo.getSnapshot().body, "atail");
});

test("failed Cut keeps complete staged content, selection and history, then allows retry", async () =>
{
  const { actions, memo, events } = entry(); const before = memo.getSnapshot();
  await actions.cut(memo, async () => { throw new Error("clipboard busy"); });
  assert.equal(memo.getSnapshot(), before);
  assert.ok(events.some((event) => Array.isArray(event) && /clipboard busy/.test(event[1])));
  await actions.cut(memo, async () => {});
  assert.equal(memo.getSnapshot().body, "atail");
  await actions.send({ type: "cancel" }); assert.ok(events.includes("close"));
  assert.equal(events.some((event) => Array.isArray(event) && event[0] === "submit" && event[1].type === "accept"), false);
});

test("Cut refuses View mode, empty range, unavailable service and closed entry before output", async () =>
{
  for (const setup of [(memo) => memo.changeMode("View"), (memo) => memo.select({ start: 1, end: 1, direction: "none" })])
  {
    const { actions, memo } = entry(); setup(memo); const before = memo.getSnapshot();
    await actions.cut(memo, async () => assert.fail("No clipboard write")); assert.equal(memo.getSnapshot(), before);
  }
  const { actions, memo } = entry(false);
  await actions.cut(memo, async () => assert.fail("No unavailable clipboard"));
  await actions.send({ type: "cancel" });
  await actions.cut(memo, async () => assert.fail("No closed entry"));
});

test("Cut refuses half a Unicode character before copying or changing staged history", async () =>
{
  const { actions, memo, events } = entry();
  memo.select({ start: 2, end: 3, direction: "forward" });
  const before = memo.getSnapshot();
  await actions.cut(memo, async () => assert.fail("No incomplete Unicode clipboard text"));
  assert.equal(memo.getSnapshot(), before);
  assert.ok(events.some((event) => Array.isArray(event) && /Unicode/.test(event[1])));
});

test("pending Cut excludes competing actions and refuses a changed draft before deletion", async () =>
{
  for (const change of [(memo) => memo.input("changed", { start: 7, end: 7, direction: "none" }), (memo) => memo.changeMode("View")])
  {
    const { actions, memo, events } = entry(); let finish;
    const pending = actions.cut(memo, () => new Promise((resolve) => { finish = resolve; }));
    await actions.cut(memo, async () => assert.fail("No repeated cut"));
    await actions.copyAll("draft", () => assert.fail("No selection"), async () => assert.fail("No copy"));
    await actions.help(); await actions.send({ type: "cancel" });
    assert.equal(events.includes("help") || events.includes("close"), false);
    change(memo); const changed = memo.getSnapshot(); finish(); await pending;
    assert.equal(memo.getSnapshot(), changed);
    assert.ok(events.some((event) => Array.isArray(event) && /changed/i.test(event[1])));
  }
});

test("Cut menu and shortcut recheck both edit and system clipboard capabilities", () =>
{
  let available = true; let cuts = 0;
  const bindings = { available: () => true, selectAll: () => {}, cut: { available: () => available, run: () => cuts++ } };
  const item = textToolsMenu(bindings).items.find((item) => item.id === "CutMnu");
  assert.equal(item.disabled, false); assert.equal(item.shortcut, "Ctrl+X"); item.run(); assert.equal(cuts, 1);
  available = false; item.run(); assert.equal(cuts, 1);
  assert.equal(textToolsMenu(bindings).items.find((item) => item.id === "CutMnu").disabled, true);
  const base = { key: "x", ctrlKey: true, metaKey: false, altKey: false, shiftKey: false };
  assert.equal(isTextCut(base), true); assert.equal(isTextCut({ ...base, ctrlKey: false, metaKey: true }), true);
  assert.equal(isTextCut({ ...base, shiftKey: true }), false); assert.equal(isTextCut({ ...base, altKey: true }), false);
  assert.equal(textHistoryShortcut({ ...base, key: "z" }), "undo");
  assert.equal(textHistoryShortcut({ ...base, key: "y" }), "redo");
  assert.equal(textHistoryShortcut({ ...base, key: "Z", shiftKey: true }), "redo");
  assert.equal(textHistoryShortcut({ ...base, key: "z", altKey: true }), undefined);
});
