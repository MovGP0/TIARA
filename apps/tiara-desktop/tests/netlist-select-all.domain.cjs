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

test("Select All uses full returned byte selection, preserves source and enables the appropriate follow-up commands", async () =>
{
  for (const readOnly of [true, false])
  {
    for (const text of ["", "AΩ😀\r\nZ"])
    {
      const info = { ...initial(), readOnly, text }; const calls = [];
      const controller = new NetlistEditorController(info, async (action) =>
      {
        calls.push(action.command.type);
        assert.deepEqual(action.command, { type: "selectAll", text, generation: 1 });
        return { ...info, revision: 2, selection: { start: 0, end: Buffer.byteLength(text) } };
      });
      assert.equal(controller.canSelectAll, true); controller.selectAll(); await tick();
      const state = controller.getSnapshot();
      assert.deepEqual(calls, ["selectAll"]);
      assert.equal(state.body, text); assert.equal(state.info.modified, false); assert.equal(state.info.canUndo, false);
      assert.equal(state.info.fileName, info.fileName);
      assert.deepEqual(state.restoredSelection, { start: 0, end: Buffer.byteLength(text) });
      assert.equal(controller.canCopy, text.length > 0);
      assert.equal(controller.canDelete, text.length > 0 && !readOnly);
      assert.equal(controller.canCut, text.length > 0 && !readOnly);
    }
  }
});

test("Select All drains queued typing before capturing all accepted source and suppresses duplicate commands", async () =>
{
  const typed = deferred(); let info = initial(); const calls = [];
  const controller = new NetlistEditorController(info, async (action) =>
  {
    calls.push(action.command.type); assert.equal(action.revision, info.revision);
    if (action.command.type === "text")
    {
      await typed.promise; info = { ...info, text: action.command.text, revision: 2, modified: true, canUndo: true };
    }
    else
    {
      assert.deepEqual(action.command, { type: "selectAll", text: "typed Ω😀", generation: 1 });
      info = { ...info, revision: 3, selection: { start: 0, end: Buffer.byteLength(info.text) } };
    }
    return info;
  });
  controller.edit("typed Ω😀"); controller.selectAll(); controller.selectAll(); controller.edit("blocked"); await tick();
  assert.equal(controller.canSelectAll, false); assert.deepEqual(calls, ["text"]);
  typed.resolve(); await tick();
  assert.deepEqual(calls, ["text", "selectAll"]);
  assert.equal(controller.getSnapshot().body, "typed Ω😀");
  assert.deepEqual(controller.getSnapshot().restoredSelection, { start: 0, end: Buffer.byteLength("typed Ω😀") });
});

test("Select All cannot select an unapplied draft or a source from another generation", async () =>
{
  for (const obsolete of [false, true])
  {
    const info = initial(); const calls = [];
    const controller = new NetlistEditorController(info, async (action) => { calls.push(action.command.type); throw new Error("edit failed"); });
    if (obsolete) { controller.command({ type: "selectAll", text: info.text, generation: 2 }); }
    else { controller.edit("unapplied source"); controller.selectAll(); }
    await tick();
    assert.deepEqual(calls, obsolete ? [] : ["text"]);
    assert.equal(controller.getSnapshot().body, obsolete ? info.text : "unapplied source");
    assert.match(controller.getSnapshot().error, obsolete ? /no longer current/ : /could not be applied/);
    assert.equal(controller.getSnapshot().restoredSelection, null);
  }
});

test("Select All refuses pending questions, Open continuations and closed sessions", async () =>
{
  for (const fields of [{ pendingAction: "close" }, { pendingAction: "new" }, { pendingAction: "open" }, { openReady: true }])
  {
    let calls = 0;
    const controller = new NetlistEditorController({ ...initial(), ...fields }, async () => { calls++; throw new Error("unexpected"); });
    controller.selectAll(); await tick();
    assert.equal(controller.canSelectAll, false); assert.equal(calls, 0);
  }
  let calls = 0;
  const controller = new NetlistEditorController(initial(), async () => { calls++; return null; });
  controller.command({ type: "requestClose" }); await tick(); controller.selectAll(); await tick();
  assert.equal(controller.canSelectAll, false); assert.equal(calls, 1);
});

test("Select All errors preserve the source and existing selection, cancel exit and permit retry", async () =>
{
  const pending = deferred(); const info = initial(); let calls = 0;
  const controller = new NetlistEditorController(info, async () =>
  {
    calls++; if (calls === 1) { await pending.promise; throw new Error("stale request"); }
    return { ...info, revision: 2, selection: { start: 0, end: Buffer.byteLength(info.text) } };
  });
  controller.select({ start: 1, end: 3 }); controller.selectAll(); controller.requestExit(); await tick();
  pending.resolve(); await tick();
  assert.equal(controller.getSnapshot().body, info.text);
  assert.equal(controller.getSnapshot().exitRequested, false);
  assert.deepEqual(controller.getSnapshot().selected.selection, { start: 1, end: 3 });
  controller.selectAll(); await tick(); assert.equal(calls, 2);
  assert.equal(controller.getSnapshot().error, "");
});

test("deferred exit waits for Select All and retains the resulting saved-state decision", async () =>
{
  for (const modified of [true, false])
  {
    const pending = deferred(); const calls = []; const info = { ...initial(), modified, canUndo: modified };
    const controller = new NetlistEditorController(info, async (action) =>
    {
      calls.push(action.command.type);
      if (action.command.type === "selectAll")
      {
        await pending.promise; return { ...info, revision: 2, selection: { start: 0, end: Buffer.byteLength(info.text) } };
      }
      assert.equal(action.revision, 2);
      return modified ? { ...info, revision: 3, pendingAction: "close" } : null;
    });
    controller.selectAll(); controller.requestExit(); await tick();
    assert.deepEqual(calls, ["selectAll"]);
    pending.resolve(); await tick();
    assert.deepEqual(calls, ["selectAll", "requestClose"]);
    assert.equal(controller.getSnapshot().closed, !modified);
    if (modified) { assert.equal(controller.getSnapshot().info.pendingAction, "close"); }
  }
});
