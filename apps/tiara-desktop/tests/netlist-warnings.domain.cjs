const assert = require("node:assert/strict");
const { test } = require("node:test");
const { NetlistEditorController } = require("../src/netlist-editor/controller.ts");

function initial()
{
  return { session: "editor-1", revision: 1, text: "AΩ😀\r\nZ", fileName: "owned.cir", modified: true, readOnly: false, canUndo: true,
    pasteAvailable: false, optionsRequest: null, helpAvailable: true, warningsVisible: true,
    selection: { start: 0, end: 0 }, selectionMode: "normal", pendingAction: null, openReady: false, generation: 1,
    fileOutcome: null, fileError: null,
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

test("Show Warnings drains typing, toggles acknowledged visibility once and retains the current Unicode source range", async () =>
{
  const typed = deferred(); let info = initial(); const calls = [];
  const controller = new NetlistEditorController(info, async (action) =>
  {
    assert.equal(action.revision, info.revision); calls.push(action.command.type);
    if (action.command.type === "text")
    {
      await typed.promise; info = { ...info, revision: info.revision + 1, text: action.command.text };
    }
    else
    {
      assert.deepEqual(action.command, { type: "toggleWarnings" });
      info = { ...info, revision: info.revision + 1, warningsVisible: !info.warningsVisible };
    }
    return info;
  });
  controller.edit("AΩ😀Z"); controller.select({ start: 1, end: 7 });
  controller.toggleWarnings(); controller.toggleWarnings(); controller.edit("blocked"); await tick();
  assert.deepEqual(calls, ["text"]); assert.equal(controller.getSnapshot().info.warningsVisible, true);
  typed.resolve(); await tick(); assert.deepEqual(calls, ["text", "toggleWarnings"]);
  assert.equal(controller.getSnapshot().info.warningsVisible, false);
  assert.equal(controller.getSnapshot().body, "AΩ😀Z");
  assert.deepEqual(controller.getSnapshot().restoredSelection, { start: 1, end: 7 });
  controller.toggleWarnings(); await tick(); assert.equal(controller.getSnapshot().info.warningsVisible, true);
  assert.equal(controller.getSnapshot().info.fileName, "owned.cir");
  assert.equal(controller.getSnapshot().info.modified, true); assert.equal(controller.getSnapshot().info.canUndo, true);
});

test("Show Warnings allows read-only source and rejects pending questions, Open, Options and closed sessions", async () =>
{
  const info = { ...initial(), readOnly: true }; let calls = 0;
  const controller = new NetlistEditorController(info, async () => { calls++; return { ...info, revision: 2, warningsVisible: false }; });
  controller.toggleWarnings(); await tick(); assert.equal(calls, 1); assert.equal(controller.getSnapshot().info.readOnly, true);
  for (const fields of [{ pendingAction: "close" }, { pendingAction: "new" }, { pendingAction: "open" }, { openReady: true }, { optionsRequest: "lease" }])
  {
    const blocked = new NetlistEditorController({ ...initial(), ...fields }, async () => { throw new Error("unexpected command"); });
    blocked.toggleWarnings(); blocked.command({ type: "toggleWarnings" }); await tick();
    assert.equal(blocked.getSnapshot().error, ""); assert.equal(blocked.getSnapshot().info.warningsVisible, true);
  }
  const closed = new NetlistEditorController(initial(), async () => { calls++; return null; });
  closed.close(); await tick(); closed.toggleWarnings(); await tick(); assert.equal(calls, 2);
});

test("failed edits and rejected visibility commands preserve the draft, range and acknowledged checked state", async () =>
{
  for (const failedEdit of [false, true])
  {
    const calls = []; const controller = new NetlistEditorController(initial(), async (action) =>
    {
      calls.push(action.command.type); throw new Error("request rejected");
    });
    if (failedEdit) { controller.edit("unacknowledged source"); }
    controller.select({ start: 1, end: 3 }); controller.toggleWarnings(); await tick();
    assert.deepEqual(calls, [failedEdit ? "text" : "toggleWarnings"]);
    assert.equal(controller.getSnapshot().info.warningsVisible, true);
    assert.equal(controller.getSnapshot().body, failedEdit ? "unacknowledged source" : initial().text);
    assert.deepEqual(controller.getSnapshot().restoredSelection, { start: 1, end: 3 });
    assert.match(controller.getSnapshot().error, failedEdit ? /could not be applied/ : /request rejected/);
  }
});

test("application exit waits for the visibility acknowledgement and still asks about the unchanged dirty source", async () =>
{
  const pending = deferred(); const info = initial(); const calls = [];
  const controller = new NetlistEditorController(info, async (action) =>
  {
    calls.push(action.command.type);
    if (action.command.type === "toggleWarnings") { await pending.promise; return { ...info, revision: 2, warningsVisible: false }; }
    assert.equal(action.revision, 2); return { ...info, revision: 3, warningsVisible: false, pendingAction: "close" };
  });
  controller.toggleWarnings(); controller.requestExit(); await tick(); assert.deepEqual(calls, ["toggleWarnings"]);
  pending.resolve(); await tick(); assert.deepEqual(calls, ["toggleWarnings", "requestClose"]);
  assert.equal(controller.getSnapshot().info.pendingAction, "close"); assert.equal(controller.getSnapshot().info.modified, true);
  assert.equal(controller.getSnapshot().closed, false);
});
