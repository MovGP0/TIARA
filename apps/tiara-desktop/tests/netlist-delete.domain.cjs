const assert = require("node:assert/strict");
const { test } = require("node:test");
const { NetlistEditorController } = require("../src/netlist-editor/controller.ts");

function initial()
{
  return { session: "editor-1", revision: 1, text: "AΩ😀\r\nZ", fileName: "owned.cir", modified: false, readOnly: false, canUndo: false,
    search: { open: false, replaceOpen: false, againEnabled: false, options: { query: "", direction: "forward", caseSensitive: false, wholeWord: false },
      replaceOptions: { query: "", replacement: "", caseSensitive: false, wholeWord: false }, replacementCount: null, outcome: null },
    pasteAvailable: false, selection: { start: 0, end: 0 }, selectionMode: "normal", pendingAction: null, openReady: false,
    generation: 1, fileOutcome: null, fileError: null };
}
function deferred()
{
  let resolve;
  const promise = new Promise((done) => { resolve = done; });
  return { promise, resolve };
}
const tick = () => new Promise(setImmediate);

test("Delete sends its captured byte selection and restores the accepted caret with shared Undo", async () =>
{
  const info = initial(); const calls = [];
  const controller = new NetlistEditorController(info, async (action) =>
  {
    calls.push(action.command.type);
    if (action.command.type === "undo") { return { ...info, revision: 3, selection: { start: 1, end: 9 } }; }
    assert.deepEqual(action.command, { type: "delete", source: { text: info.text, generation: 1, selection: { start: 1, end: 9 } } });
    return { ...info, revision: 2, text: "AZ", modified: true, canUndo: true, selection: { start: 1, end: 1 } };
  });
  controller.select({ start: 1, end: 9 }); assert.equal(controller.canDelete, true);
  controller.deleteSelection(); await tick();
  assert.equal(controller.getSnapshot().body, "AZ");
  assert.deepEqual(controller.getSnapshot().restoredSelection, { start: 1, end: 1 });
  assert.equal(controller.getSnapshot().info.fileName, info.fileName);
  controller.command({ type: "undo" }); await tick();
  assert.equal(controller.getSnapshot().body, info.text);
  assert.deepEqual(controller.getSnapshot().restoredSelection, { start: 1, end: 9 });
  assert.equal(controller.getSnapshot().info.modified, false);
  assert.deepEqual(calls, ["delete", "undo"]);
});

test("Delete drains queued typing, ignores repeat requests and uses the current revision", async () =>
{
  const typed = deferred(); const calls = []; let info = initial();
  const controller = new NetlistEditorController(info, async (action) =>
  {
    calls.push(action.command.type); assert.equal(action.revision, info.revision);
    if (action.command.type === "text")
    {
      await typed.promise; info = { ...info, text: action.command.text, revision: 2, modified: true, canUndo: true };
    }
    else
    {
      assert.deepEqual(action.command.source, { text: "XΩ😀Z", generation: 1, selection: { start: 1, end: 7 } });
      info = { ...info, text: "XZ", revision: 3, selection: { start: 1, end: 1 } };
    }
    return info;
  });
  controller.edit("XΩ😀Z"); controller.select({ start: 1, end: 7 }); controller.deleteSelection();
  controller.deleteSelection(); controller.edit("blocked"); controller.select({ start: 0, end: 1 }); await tick();
  assert.deepEqual(calls, ["text"]); assert.equal(controller.canDelete, false);
  typed.resolve(); await tick();
  assert.deepEqual(calls, ["text", "delete"]);
  assert.equal(controller.getSnapshot().body, "XZ");
  assert.equal(controller.getSnapshot().pendingEdits, 0);
});

test("Delete has no transport call for absent, collapsed, read-only, questioned or closed selections", async () =>
{
  for (const fields of [{}, { readOnly: true }, { pendingAction: "close" }, { pendingAction: "new" }, { pendingAction: "open" }, { openReady: true }])
  {
    let calls = 0;
    const controller = new NetlistEditorController({ ...initial(), ...fields }, async () => { calls++; throw new Error("unexpected"); });
    controller.deleteSelection(); controller.select({ start: 1, end: 1 }); controller.deleteSelection();
    if (Object.keys(fields).length > 0) { controller.select({ start: 1, end: 9 }); controller.deleteSelection(); }
    await tick(); assert.equal(controller.canDelete, false); assert.equal(calls, 0);
  }
  let calls = 0;
  const controller = new NetlistEditorController(initial(), async () => { calls++; return null; });
  controller.command({ type: "requestClose" }); await tick();
  controller.select({ start: 1, end: 9 }); controller.deleteSelection(); await tick();
  assert.equal(calls, 1); assert.equal(controller.canDelete, false);
});

test("failed queued edits block Delete without losing the draft or sending a destructive request", async () =>
{
  const calls = [];
  const controller = new NetlistEditorController(initial(), async (action) => { calls.push(action.command.type); throw new Error("edit failed"); });
  controller.edit("unapplied Ω draft"); controller.select({ start: 0, end: 9 }); controller.deleteSelection();
  await tick();
  assert.deepEqual(calls, ["text"]);
  assert.equal(controller.getSnapshot().body, "unapplied Ω draft");
  assert.match(controller.getSnapshot().error, /could not be applied/);
  assert.deepEqual(controller.getSnapshot().restoredSelection, { start: 0, end: 9 });
});

test("Delete rejects a captured range from a replaced generation before the host is called", async () =>
{
  let calls = 0;
  const controller = new NetlistEditorController(initial(), async () => { calls++; throw new Error("unexpected"); });
  controller.command({ type: "delete", source: { text: initial().text, generation: 2, selection: { start: 1, end: 9 } } });
  await tick(); assert.equal(calls, 0);
  assert.equal(controller.getSnapshot().body, initial().text);
  assert.match(controller.getSnapshot().error, /no longer current/);
  assert.equal(controller.getSnapshot().restoredSelection, null);
});

test("Delete errors retain the captured range, cancel deferred exit and allow retry", async () =>
{
  const pending = deferred(); const info = initial(); let calls = 0;
  const controller = new NetlistEditorController(info, async () =>
  {
    calls++; if (calls === 1) { await pending.promise; throw new Error("stale request"); }
    return { ...info, revision: 2, text: "AZ", modified: true, canUndo: true, selection: { start: 1, end: 1 } };
  });
  controller.select({ start: 1, end: 9 }); controller.deleteSelection(); controller.requestExit(); await tick();
  assert.equal(controller.getSnapshot().exitRequested, true);
  pending.resolve(); await tick();
  assert.equal(controller.getSnapshot().body, info.text);
  assert.equal(controller.getSnapshot().exitRequested, false);
  assert.deepEqual(controller.getSnapshot().restoredSelection, { start: 1, end: 9 });
  controller.deleteSelection(); await tick();
  assert.equal(calls, 2); assert.equal(controller.getSnapshot().error, "");
  assert.equal(controller.getSnapshot().body, "AZ");
});

test("deferred exit waits for Delete and follows the returned saved checkpoint", async () =>
{
  for (const modified of [true, false])
  {
    const pending = deferred(); const calls = []; const info = initial();
    const controller = new NetlistEditorController(info, async (action) =>
    {
      calls.push(action.command.type);
      if (action.command.type === "delete")
      {
        await pending.promise;
        return { ...info, revision: 2, text: "AZ", modified, canUndo: true, selection: { start: 1, end: 1 } };
      }
      assert.equal(action.revision, 2);
      return modified ? { ...info, text: "AZ", revision: 3, modified, canUndo: true, pendingAction: "close" } : null;
    });
    controller.select({ start: 1, end: 9 }); controller.deleteSelection(); controller.requestExit(); await tick();
    assert.deepEqual(calls, ["delete"]);
    pending.resolve(); await tick();
    assert.deepEqual(calls, ["delete", "requestClose"]);
    assert.equal(controller.getSnapshot().closed, !modified);
    if (modified) { assert.equal(controller.getSnapshot().info.pendingAction, "close"); }
  }
});
