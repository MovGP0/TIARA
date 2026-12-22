const assert = require("node:assert/strict");
const { test } = require("node:test");
const { TextEntryActions } = require("../src/insert-text/actions.ts");
const { selectedMemoText } = require("../src/insert-text/copy.ts");
const { textToolsMenu, isTextCopy } = require("../src/insert-text/menu.ts");

function entry(available = true, help = async () => {})
{
  const events = [];
  const actions = new TextEntryActions({ session: "entry", at: { x: 1, y: 2 }, helpAvailable: true, clipboardAvailable: available },
    async (session, action) => events.push(["submit", session, action]), help,
    { busy: (value) => events.push(["busy", value]), error: (value) => events.push(["error", value]), close: (value) => events.push(["close", value]) });
  return { actions, events };
}
const selected = { start: 1, end: 6, direction: "backward" };

test("Copy captures only the selected Unicode memo source without accepting or closing", async () =>
{
  const { actions, events } = entry();
  const body = "aΩ😀\nZrest";
  const copy = async (session, text) => events.push(["copy", session, text]);
  await actions.copy(body, selected, copy);
  assert.deepEqual(events, [["busy", true], ["error", ""], ["copy", "entry", "Ω😀\nZ"], ["busy", false]]);
  assert.equal(actions.available, true);
  await actions.send({ type: "accept", body });
  assert.deepEqual(events.find((event) => event[0] === "submit"), ["submit", "entry", { type: "accept", body }]);
});

test("Copy failure keeps the entry and allows the same captured text to be retried", async () =>
{
  const { actions, events } = entry();
  const copied = [];
  const copy = async (session, text) =>
  {
    copied.push([session, text]);
    if (copied.length === 1) { throw new Error("clipboard busy"); }
  };
  await actions.copy("aΩ😀\nZrest", selected, copy);
  assert.ok(events.some((event) => event[0] === "error" && /clipboard busy/.test(event[1])));
  assert.equal(events.some((event) => event[0] === "close" || event[0] === "submit"), false);
  await actions.copy("aΩ😀\nZrest", selected, copy);
  assert.deepEqual(copied, [["entry", "Ω😀\nZ"], ["entry", "Ω😀\nZ"]]);
});

test("running Copy excludes every other text action and completed entries refuse new clipboard writes", async () =>
{
  let finish;
  const waiting = new Promise((resolve) => { finish = resolve; });
  const { actions, events } = entry(true, async () => assert.fail("No Help while copying"));
  const copy = async () => { await waiting; };
  const pending = actions.copy("aΩ😀\nZrest", selected, copy);
  assert.equal(actions.canCopy, false);
  await actions.copy("other", { start: 0, end: 5, direction: "forward" }, async () => assert.fail("No repeat Copy"));
  await actions.help();
  await actions.send({ type: "accept", body: "draft" });
  await actions.send({ type: "cancel" });
  actions.selectAll("draft", () => assert.fail("No selection change while copying"));
  assert.equal(events.some((event) => event[0] === "submit" || event[0] === "close"), false);
  finish(); await pending;
  await actions.send({ type: "cancel" });
  await actions.copy("draft", { start: 0, end: 5, direction: "forward" }, async () => assert.fail("No Copy after close"));
});

test("empty selection, unavailable service and busy Help never write clipboard text", async () =>
{
  for (const available of [true, false])
  {
    const { actions, events } = entry(available);
    await actions.copy("abc", { start: 1, end: available ? 1 : 3, direction: "none" }, async () => assert.fail("No copy"));
    assert.deepEqual(events, []);
  }
  let finish;
  const waiting = new Promise((resolve) => { finish = resolve; });
  const { actions } = entry(true, () => waiting);
  const pending = actions.help();
  await actions.copy("abc", { start: 0, end: 3, direction: "forward" }, async () => assert.fail("No Copy during Help"));
  finish(); await pending;
});

test("memo selection preserves literal markup and line endings and refuses invalid Unicode boundaries", () =>
{
  const text = "  \\f(n,d)\r\nΩ😀\rtrail\n";
  assert.equal(selectedMemoText(text, { start: 0, end: text.length, direction: "forward" }), text);
  for (const range of [{ start: -1, end: 2 }, { start: 3, end: 1 }, { start: 0, end: 100 }, { start: 0.5, end: 2 }, { start: 0, end: NaN },
    { start: 0, end: 2 }, { start: 2, end: 3 }])
  {
    assert.throws(() => selectedMemoText("a😀z", { ...range, direction: "none" }), /selection|Unicode/i);
  }
  assert.throws(() => selectedMemoText("\uD800", { start: 0, end: 1, direction: "none" }), /Unicode/i);
});

test("Copy menu and Ctrl or Meta C use the separate live clipboard capability", () =>
{
  let available = true; let copied = 0;
  const bindings = { available: () => true, selectAll: () => {}, copy: { available: () => available, run: () => copied++ } };
  const item = textToolsMenu(bindings).items.find((item) => item.id === "CopyMnu");
  assert.equal(item.disabled, false); assert.equal(item.shortcut, "Ctrl+C");
  item.run(); assert.equal(copied, 1);
  available = false; item.run(); assert.equal(copied, 1);
  assert.equal(textToolsMenu(bindings).items.find((item) => item.id === "CopyMnu").disabled, true);
  const base = { key: "c", ctrlKey: true, metaKey: false, altKey: false, shiftKey: false };
  assert.equal(isTextCopy(base), true);
  assert.equal(isTextCopy({ ...base, key: "C", ctrlKey: false, metaKey: true }), true);
  for (const fields of [{ key: "a" }, { ctrlKey: false }, { altKey: true }, { shiftKey: true }])
  {
    assert.equal(isTextCopy({ ...base, ...fields }), false);
  }
});
