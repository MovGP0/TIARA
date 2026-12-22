const assert = require("node:assert/strict");
const { test } = require("node:test");
const { TextMemo } = require("../src/insert-text/memo.ts");
const { TextEntryActions } = require("../src/insert-text/actions.ts");
const { textToolsMenu } = require("../src/insert-text/menu.ts");
function entry()
{
  const memo = new TextMemo(); const errors = [];
  const actions = new TextEntryActions({ session: "entry", at: { x: 0, y: 0 }, fileDialogsAvailable: true },
    async () => assert.fail("File Save must not accept or cancel Text"), async () => {},
    { busy: () => {}, error: (value) => errors.push(value), close: () => assert.fail("File Save keeps Text open") });
  return { memo, actions, errors };
}

test("Save delegates to a fresh selection using the current memo after a prior Save As", async () =>
{
  const { memo, actions } = entry(); const choices = []; const writes = [];
  const choose = async (session, body) => { choices.push([session, body]); return choices.length === 3 ? null : `handle-${choices.length}`; };
  const write = async (session, handle) => writes.push([session, handle]);
  memo.input("first", { start: 0, end: 5, direction: "backward" });
  await actions.saveAs(memo, choose, write);
  const source = "Ω\\q(editable)\n"; memo.input(source, { start: 1, end: source.length, direction: "forward" }); memo.changeMode("View");
  const before = memo.getSnapshot(); await actions.save(memo, choose, write); await actions.save(memo, choose, write);
  assert.deepEqual(choices, [["entry", "first"], ["entry", source], ["entry", source]]);
  assert.deepEqual(writes, [["entry", "handle-1"], ["entry", "handle-2"]]); assert.equal(memo.getSnapshot(), before);
});

test("Save uses the same pending-action and changed-draft guards before file output", async () =>
{
  const { memo, actions, errors } = entry(); let finish;
  const pending = actions.save(memo, () => new Promise((resolve) => { finish = resolve; }), async () => assert.fail("Changed draft cannot write"));
  assert.equal(actions.busy, true);
  await actions.save(memo, async () => assert.fail("No second dialog"), async () => {});
  await actions.saveAs(memo, async () => assert.fail("No concurrent Save As"), async () => {});
  memo.insertSymbol(); const changed = memo.getSnapshot(); finish("handle"); await pending;
  assert.equal(memo.getSnapshot(), changed); assert.ok(errors.some((error) => /changed/.test(error)));
});

test("both Save menu leaves dispatch their own binding and recheck current availability", () =>
{
  let available = true; const calls = [];
  const bindings = { available: () => available, selectAll: () => {},
    save: { available: () => available, run: () => calls.push("SaveMnu") },
    saveAs: { available: () => available, run: () => calls.push("SaveAsMnu") } };
  const menu = textToolsMenu(bindings); const save = menu.items.find((item) => item.id === "SaveMnu");
  const saveAs = menu.items.find((item) => item.id === "SaveAsMnu");
  assert.equal(save.disabled, false); assert.equal(saveAs.disabled, false); save.run(); saveAs.run();
  assert.deepEqual(calls, ["SaveMnu", "SaveAsMnu"]); available = false; save.run(); saveAs.run();
  assert.deepEqual(calls, ["SaveMnu", "SaveAsMnu"]);
  assert.equal(textToolsMenu(bindings).items.find((item) => item.id === "SaveMnu").disabled, true);
});
