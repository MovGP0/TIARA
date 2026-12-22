const assert = require("node:assert/strict");
const { test } = require("node:test");
const { TextEntryActions } = require("../src/insert-text/actions.ts");

function entry(available = true)
{
  const events = [];
  const actions = new TextEntryActions({ session: "entry", at: { x: 1, y: 2 }, helpAvailable: true, clipboardAvailable: available },
    async () => events.push("submit"), async () => events.push("help"),
    { busy: (value) => events.push(["busy", value]), error: (value) => events.push(["error", value]), close: () => events.push("close") });
  return { actions, events };
}

test("View Copy selects the entire Unicode and markup memo before writing its source", async () =>
{
  const { actions, events } = entry();
  const body = "  Ω😀\r\n\\f(n,d)\nlast  ";
  await actions.copyAll(body, (range) => events.push(["select", range]), async (session, text) => events.push(["copy", session, text]));
  assert.deepEqual(events, [["select", { start: 0, end: body.length, direction: "forward" }],
    ["busy", true], ["error", ""], ["copy", "entry", body], ["busy", false]]);
  assert.equal(actions.available, true);
});

test("View Copy of an empty memo selects zero without changing clipboard or dialog", async () =>
{
  const { actions, events } = entry();
  await actions.copyAll("", (range) => events.push(["select", range]), async () => assert.fail("No empty clipboard write"));
  assert.deepEqual(events, [["select", { start: 0, end: 0, direction: "forward" }]]);
});

test("View Copy failure retains full selection, draft ownership and retry capability", async () =>
{
  const { actions, events } = entry();
  const selections = [];
  const select = (range) => selections.push(range);
  let attempts = 0;
  const copy = async () => { if (++attempts === 1) { throw new Error("clipboard busy"); } };
  await actions.copyAll("draft", select, copy);
  assert.ok(events.some((event) => Array.isArray(event) && event[0] === "error" && /clipboard busy/.test(event[1])));
  assert.equal(events.includes("submit") || events.includes("close"), false);
  await actions.copyAll("draft", select, copy);
  assert.equal(attempts, 2);
  assert.deepEqual(selections, [0, 1].map(() => ({ start: 0, end: 5, direction: "forward" })));
});

test("unavailable, busy and closed entries refuse View Copy before selecting or writing", async () =>
{
  const refuse = () => assert.fail("No selection or copy");
  const { actions: absent } = entry(false);
  await absent.copyAll("draft", refuse, refuse);
  const { actions, events } = entry();
  let finish;
  const waiting = new Promise((resolve) => { finish = resolve; });
  const pending = actions.copyAll("draft", () => {}, () => waiting);
  await actions.copyAll("other", refuse, refuse);
  await actions.help();
  await actions.send({ type: "cancel" });
  assert.equal(events.includes("help") || events.includes("submit") || events.includes("close"), false);
  finish(); await pending;
  await actions.send({ type: "cancel" });
  await actions.copyAll("draft", refuse, refuse);
});
