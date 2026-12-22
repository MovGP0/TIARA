const assert = require("node:assert/strict");
const { test } = require("node:test");
const { TextMemo } = require("../src/insert-text/memo.ts");
const { TextEntryActions } = require("../src/insert-text/actions.ts");
const { textToolsMenu, isTextPaste } = require("../src/insert-text/menu.ts");
const { prepareMemoPaste } = require("../src/insert-text/paste.ts");

function entry(available = true, body = "aΩ😀Ztail")
{
  const memo = new TextMemo(); const events = [];
  memo.input(body, { start: 1, end: 4, direction: "backward" });
  const actions = new TextEntryActions({ session: "entry", at: { x: 1, y: 2 }, helpAvailable: true, clipboardAvailable: available },
    async (_, action) => events.push(["submit", action]), async () => events.push("help"),
    { busy: () => {}, error: (value) => events.push(["error", value]), close: () => events.push("close") });
  return { memo, actions, events };
}

test("Paste replaces only the captured selection, normalizes line endings and records one staged edit", async () =>
{
  const { memo, actions, events } = entry(); const before = memo.getSnapshot();
  const pasted = "\tΩ😀\r\n\\f(n,d)\rlast"; const normalized = pasted.replace(/\r\n?/g, "\n");
  await actions.paste(memo, async (session) => { assert.equal(session, "entry"); assert.equal(memo.getSnapshot(), before); return pasted; });
  assert.equal(memo.getSnapshot().body, "a" + normalized + "Ztail");
  assert.deepEqual(memo.getSnapshot().range, { start: 1 + normalized.length, end: 1 + normalized.length, direction: "none" });
  memo.undo(); assert.equal(memo.getSnapshot().body, before.body); assert.deepEqual(memo.getSnapshot().range, before.range);
  memo.redo(); assert.equal(memo.getSnapshot().body, "a" + normalized + "Ztail");
  assert.equal(events.includes("close") || events.some((event) => Array.isArray(event) && event[0] === "submit"), false);
});

test("unavailable text is a no-op while present empty text replaces the current selection", async () =>
{
  const { memo, actions } = entry(); const before = memo.getSnapshot();
  await actions.paste(memo, async () => null); assert.equal(memo.getSnapshot(), before);
  await actions.paste(memo, async () => ""); assert.equal(memo.getSnapshot().body, "aZtail");
  memo.undo(); assert.equal(memo.getSnapshot().body, before.body);
  memo.select({ start: 1, end: 1, direction: "none" });
  await actions.paste(memo, async () => "insert"); assert.equal(memo.getSnapshot().body, "ainsertΩ😀Ztail");
});

test("Paste validation and provider errors retain complete draft/history/range and allow retry", async () =>
{
  const { memo, actions, events } = entry(); const before = memo.getSnapshot();
  for (const read of [async () => { throw new Error("clipboard busy"); }, async () => "bad\0text", async () => "😀".repeat(16_385), async () => "\uD800"])
  {
    await actions.paste(memo, read); assert.equal(memo.getSnapshot(), before);
  }
  assert.ok(events.some((event) => Array.isArray(event) && /clipboard busy/.test(event[1])));
  await actions.paste(memo, async () => "valid"); assert.equal(memo.getSnapshot().body, "avalidZtail");
});

test("pending Paste excludes every other action and refuses stale draft completions", async () =>
{
  for (const change of [(memo) => memo.input("changed", { start: 7, end: 7, direction: "none" }), (memo) => memo.changeMode("View"),
    (memo) => memo.select({ start: 0, end: 1, direction: "forward" }),
    (memo) => { memo.input("changed", { start: 7, end: 7, direction: "none" }); memo.undo(); }])
  {
    const { memo, actions, events } = entry(); let finish;
    const pending = actions.paste(memo, () => new Promise((resolve) => { finish = resolve; }));
    assert.equal(actions.canPaste, false);
    await actions.paste(memo, async () => assert.fail("No repeat read"));
    await actions.cut(memo, async () => assert.fail("No Cut"));
    await actions.copyAll("draft", () => assert.fail("No selection"), async () => assert.fail("No Copy"));
    await actions.help(); await actions.send({ type: "accept", body: "draft" });
    assert.equal(events.includes("close") || events.includes("help") || events.some((event) => Array.isArray(event) && event[0] === "submit"), false);
    change(memo); const changed = memo.getSnapshot(); finish("late"); await pending;
    assert.equal(memo.getSnapshot(), changed);
  }
});

test("Paste refuses View, missing capability and closed sessions without reading clipboard data", async () =>
{
  const refused = async () => assert.fail("No clipboard read");
  const { memo, actions } = entry(); memo.changeMode("View"); await actions.paste(memo, refused);
  memo.changeMode("Edit"); await actions.send({ type: "cancel" }); await actions.paste(memo, refused);
  const missing = entry(false); await missing.actions.paste(missing.memo, refused);
  assert.equal(missing.actions.canPaste, false);
});

test("Paste checks final UTF-8 size and Unicode boundaries without interpreting literal source", () =>
{
  const { memo } = entry(); const captured = memo.getSnapshot();
  assert.equal(prepareMemoPaste(captured, "\\a(Link,http://x)"), "\\a(Link,http://x)");
  memo.input("Ω".repeat(32_768), { start: 0, end: 1, direction: "forward" });
  assert.throws(() => prepareMemoPaste(memo.getSnapshot(), "😀"), /65,536/);
  memo.input("a😀z", { start: 2, end: 2, direction: "none" });
  assert.throws(() => prepareMemoPaste(memo.getSnapshot(), "x"), /Unicode/);
});

test("Paste menu and shortcut keep their separate live editable and clipboard guards", () =>
{
  let available = true; let calls = 0;
  const bindings = { available: () => true, selectAll: () => {}, paste: { available: () => available, run: () => calls++ } };
  const item = textToolsMenu(bindings).items.find((item) => item.id === "PasteMnu");
  assert.equal(item.disabled, false); assert.equal(item.shortcut, "Ctrl+V"); item.run(); assert.equal(calls, 1);
  available = false; item.run(); assert.equal(calls, 1);
  assert.equal(textToolsMenu(bindings).items.find((item) => item.id === "PasteMnu").disabled, true);
  const base = { key: "v", ctrlKey: true, metaKey: false, altKey: false, shiftKey: false };
  assert.equal(isTextPaste(base), true); assert.equal(isTextPaste({ ...base, key: "V", ctrlKey: false, metaKey: true }), true);
  assert.equal(isTextPaste({ ...base, shiftKey: true }), false); assert.equal(isTextPaste({ ...base, altKey: true }), false);
});
