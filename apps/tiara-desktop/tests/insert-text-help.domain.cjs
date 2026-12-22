const assert = require("node:assert/strict");
const { test } = require("node:test");
const { TextEntryActions } = require("../src/insert-text/actions.ts");
const tick = () => new Promise(setImmediate);

function setup(available, help = async () => {})
{
  const events = [];
  const actions = new TextEntryActions({ session: "text-1", at: { x: 4, y: 5 }, helpAvailable: available },
    async (session, action) => { events.push(["action", session, action]); },
    async (session) => { events.push(["help", session]); await help(); },
    { busy: (value) => events.push(["busy", value]), error: (value) => events.push(["error", value]), close: (value) => events.push(["close", value]) });
  return { actions, events };
}

test("Text Help dispatches only its session and leaves the draft open for later acceptance", async () =>
{
  const { actions, events } = setup(true);
  const draft = "Unsubmitted Ω\nsecond line";
  await actions.help();
  assert.deepEqual(events, [["busy", true], ["error", ""], ["help", "text-1"], ["busy", false]]);
  await actions.send({ type: "accept", body: draft });
  assert.deepEqual(events.find((event) => event[0] === "action"), ["action", "text-1", { type: "accept", body: draft }]);
  assert.deepEqual(events.filter((event) => event[0] === "close"), [["close", true]]);
});

test("failed Text Help preserves the entry and permits retry without accepting or cancelling", async () =>
{
  let calls = 0;
  const { actions, events } = setup(true, async () =>
  {
    if (++calls === 1) { throw new Error("viewer unavailable"); }
  });
  await actions.help();
  assert.ok(events.some((event) => event[0] === "error" && /viewer unavailable/.test(event[1])));
  assert.equal(actions.busy, false);
  await actions.help();
  assert.equal(calls, 2);
  assert.equal(events.some((event) => event[0] === "close" || event[0] === "action"), false);
});

test("a running Help request excludes repeat Help and both closing actions", async () =>
{
  let done;
  const waiting = new Promise((resolve) => { done = resolve; });
  const { actions, events } = setup(true, () => waiting);
  const pending = actions.help();
  await tick();
  await actions.help();
  await actions.send({ type: "accept", body: "keep draft" });
  await actions.send({ type: "cancel" });
  assert.equal(events.filter((event) => event[0] === "help").length, 1);
  assert.equal(events.some((event) => event[0] === "action" || event[0] === "close"), false);
  done(); await pending;
  await actions.send({ type: "cancel" });
  assert.deepEqual(events.filter((event) => event[0] === "close"), [["close", false]]);
});

test("missing help capability never invokes the provider or changes entry state", async () =>
{
  for (const available of [false, undefined])
  {
    const { actions, events } = setup(available);
    await actions.help();
    assert.deepEqual(events, []);
  }
});

test("validation still precedes submission and Help cannot close a completed entry", async () =>
{
  const { actions, events } = setup(true);
  await actions.send({ type: "accept", body: "bad\0text" });
  assert.equal(events.some((event) => event[0] === "action"), false);
  await actions.send({ type: "accept", body: "valid" });
  await actions.help();
  await actions.send({ type: "cancel" });
  assert.equal(events.filter((event) => event[0] === "close").length, 1);
  assert.equal(events.some((event) => event[0] === "help"), false);
});

test("submission failure retains the entry and a running submission excludes Help", async () =>
{
  let fail;
  const waiting = new Promise((_, reject) => { fail = reject; });
  const events = [];
  let attempts = 0;
  const actions = new TextEntryActions({ session: "text-1", at: { x: 1, y: 2 }, helpAvailable: true },
    async (_, action) =>
    {
      events.push(action);
      if (++attempts === 1) { await waiting; }
    }, async () => { events.push("help"); },
    { busy: () => {}, error: (value) => events.push(value), close: (value) => events.push(["close", value]) });
  const first = actions.send({ type: "accept", body: "keep draft" });
  await actions.help();
  await actions.send({ type: "cancel" });
  assert.equal(attempts, 1);
  assert.equal(events.includes("help"), false);
  fail(new Error("source changed")); await first;
  assert.equal(actions.busy, false);
  assert.equal(events.some((event) => Array.isArray(event)), false);
  await actions.send({ type: "accept", body: "keep draft" });
  assert.equal(attempts, 2);
  assert.deepEqual(events.at(-1), ["close", true]);
});

test("Cancel keeps the existing close behavior even if its source session expired", async () =>
{
  const events = [];
  const actions = new TextEntryActions({ session: "expired", at: { x: 1, y: 2 }, helpAvailable: true },
    async () => { throw new Error("session expired"); }, async () => { events.push("help"); },
    { busy: (value) => events.push(["busy", value]), error: () => {}, close: (value) => events.push(["close", value]) });
  await actions.send({ type: "cancel" });
  await actions.help();
  assert.deepEqual(events, [["busy", true], ["close", false], ["busy", false]]);
});
