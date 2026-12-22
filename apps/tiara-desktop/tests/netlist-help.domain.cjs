const assert = require("node:assert/strict");
const { test } = require("node:test");
const { NetlistEditorController } = require("../src/netlist-editor/controller.ts");

function initial()
{
  return { session: "editor-1", revision: 1, text: "AΩ😀\r\nZ", fileName: "owned.cir", modified: false, readOnly: false, canUndo: false,
    pasteAvailable: false, optionsRequest: null, helpAvailable: true, selection: { start: 0, end: 0 }, selectionMode: "normal", pendingAction: null, openReady: false,
    generation: 1, fileOutcome: null, fileError: null,
    search: { open: false, replaceOpen: false, againEnabled: false, options: { query: "", direction: "forward", caseSensitive: false, wholeWord: false },
      replaceOptions: { query: "", replacement: "", caseSensitive: false, wholeWord: false }, replacementCount: null, outcome: null } };
}
function deferred()
{
  let resolve;
  const promise = new Promise((done) => { resolve = done; });
  return { promise, resolve };
}
const tick = () => new Promise(setImmediate);

test("Help drains queued source, dispatches once and retains client selection instead of an old host caret", async () =>
{
  const typed = deferred(); let info = initial(); const calls = [];
  const controller = new NetlistEditorController(info, async (action) =>
  {
    calls.push(action.command.type); assert.equal(action.revision, info.revision);
    if (action.command.type === "text")
    {
      await typed.promise; info = { ...info, revision: 2, text: action.command.text, modified: true, canUndo: true };
    }
    else { assert.deepEqual(action.command, { type: "help" }); info = { ...info, revision: 3 }; }
    return info;
  });
  controller.edit("AΩ😀Z"); controller.select({ start: 1, end: 7 }); controller.help(); controller.help(); controller.edit("blocked");
  await tick(); assert.deepEqual(calls, ["text"]); assert.equal(controller.canHelp, false);
  typed.resolve(); await tick(); assert.deepEqual(calls, ["text", "help"]);
  assert.equal(controller.getSnapshot().body, "AΩ😀Z"); assert.equal(controller.getSnapshot().info.modified, true);
  assert.equal(controller.getSnapshot().info.fileName, info.fileName); assert.equal(controller.getSnapshot().info.canUndo, true);
  assert.deepEqual(controller.getSnapshot().restoredSelection, { start: 1, end: 7 });
});

test("Help supports read-only source but does not dispatch for unavailable help or pending source controls", async () =>
{
  const info = { ...initial(), readOnly: true }; let calls = 0;
  const controller = new NetlistEditorController(info, async () => { calls++; return { ...info, revision: 2 }; });
  assert.equal(controller.canHelp, true); controller.help(); await tick(); assert.equal(calls, 1);
  assert.equal(controller.getSnapshot().body, info.text); assert.equal(controller.getSnapshot().info.readOnly, true);
  for (const fields of [{ helpAvailable: false }, { pendingAction: "close" }, { pendingAction: "new" }, { pendingAction: "open" }, { openReady: true }, { optionsRequest: "lease" }])
  {
    let attempts = 0;
    const blocked = new NetlistEditorController({ ...initial(), ...fields }, async () => { attempts++; throw new Error("unexpected"); });
    blocked.help(); blocked.command({ type: "help" }); await tick(); assert.equal(attempts, 0); assert.equal(blocked.canHelp, false);
  }
  const closed = new NetlistEditorController(initial(), async () => { calls++; return null; });
  closed.command({ type: "requestClose" }); await tick(); closed.help(); await tick(); assert.equal(calls, 2);
});

test("failed queued edits prevent Help without replacing the unacknowledged draft", async () =>
{
  const calls = [];
  const controller = new NetlistEditorController(initial(), async (action) => { calls.push(action.command.type); throw new Error("edit failed"); });
  controller.edit("unapplied Ω draft"); controller.select({ start: 0, end: 9 }); controller.help(); await tick();
  assert.deepEqual(calls, ["text"]); assert.equal(controller.getSnapshot().body, "unapplied Ω draft");
  assert.match(controller.getSnapshot().error, /could not be applied/);
  assert.deepEqual(controller.getSnapshot().restoredSelection, { start: 0, end: 9 });
});

test("viewer errors retain source/file/history/selection, cancel exit and allow the current-revision retry", async () =>
{
  const pending = deferred(); const info = { ...initial(), modified: true, canUndo: true }; let calls = 0;
  const controller = new NetlistEditorController(info, async (action) =>
  {
    calls++; assert.equal(action.revision, info.revision);
    if (calls === 1) { await pending.promise; throw new Error("Viewer failed"); }
    return { ...info, revision: 2 };
  });
  controller.select({ start: 1, end: 7 }); controller.help(); controller.requestExit(); await tick(); pending.resolve(); await tick();
  assert.equal(controller.getSnapshot().exitRequested, false); assert.equal(controller.getSnapshot().body, info.text);
  assert.equal(controller.getSnapshot().info.fileName, info.fileName); assert.equal(controller.getSnapshot().info.canUndo, true);
  assert.deepEqual(controller.getSnapshot().restoredSelection, { start: 1, end: 7 }); assert.match(controller.getSnapshot().error, /Viewer failed/);
  controller.help(); await tick(); assert.equal(calls, 2); assert.equal(controller.getSnapshot().error, "");
});

test("exit waits for Help dispatch then follows the unchanged saved checkpoint", async () =>
{
  for (const modified of [false, true])
  {
    const pending = deferred(); const calls = []; const info = { ...initial(), modified, canUndo: modified };
    const controller = new NetlistEditorController(info, async (action) =>
    {
      calls.push(action.command.type);
      if (action.command.type === "help") { await pending.promise; return { ...info, revision: 2 }; }
      assert.equal(action.revision, 2);
      return modified ? { ...info, revision: 3, pendingAction: "close" } : null;
    });
    controller.help(); controller.requestExit(); await tick(); assert.deepEqual(calls, ["help"]);
    pending.resolve(); await tick(); assert.deepEqual(calls, ["help", "requestClose"]);
    assert.equal(controller.getSnapshot().closed, !modified);
    if (modified) { assert.equal(controller.getSnapshot().info.pendingAction, "close"); }
  }
});
