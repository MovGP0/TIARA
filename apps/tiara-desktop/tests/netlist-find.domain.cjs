const assert = require("node:assert/strict");
const { test } = require("node:test");
const { NetlistEditorController } = require("../src/netlist-editor/controller.ts");

function initial()
{
  return { session: "editor-1", revision: 1, text: "AΩ😀\r\nZ", fileName: "owned.cir", modified: false, readOnly: false, canUndo: false,
    pasteAvailable: false, selection: { start: 0, end: 0 }, selectionMode: "normal", pendingAction: null, openReady: false,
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
function opened() { const info = initial(); return { ...info, search: { ...info.search, open: true, againEnabled: true } }; }

test("Find opens and closes without changing source and retains unsubmitted query/options for reopening", async () =>
{
  let info = initial(); const calls = [];
  const controller = new NetlistEditorController(info, async (action) =>
  {
    calls.push(action.command.type);
    info = { ...info, revision: info.revision + 1, search: { ...info.search, open: action.command.type === "openFind", againEnabled: true } };
    return info;
  });
  controller.command({ type: "openFind" }); await tick();
  assert.equal(controller.getSnapshot().info.search.open, true);
  controller.changeFindOptions({ query: "Ω", direction: "backward", caseSensitive: true, wholeWord: true });
  controller.command({ type: "closeFind" }); await tick();
  assert.equal(controller.getSnapshot().info.search.open, false);
  controller.command({ type: "openFind" }); await tick();
  assert.deepEqual(controller.getSnapshot().searchDraft, { query: "Ω", direction: "backward", caseSensitive: true, wholeWord: true });
  assert.equal(controller.getSnapshot().body, info.text);
  assert.equal(controller.getSnapshot().info.modified, false);
  assert.equal(controller.getSnapshot().info.canUndo, false);
  assert.deepEqual(calls, ["openFind", "closeFind", "openFind"]);
});

test("Find captures exact selection and options, selects a returned Unicode range and remains open in read-only source", async () =>
{
  const info = { ...opened(), readOnly: true }; const calls = [];
  const controller = new NetlistEditorController(info, async (action) =>
  {
    calls.push(action.command.type);
    assert.deepEqual(action.command.source, { text: info.text, generation: 1, selection: { start: 9, end: 10 } });
    assert.deepEqual(action.command.options, { query: "Ω😀", direction: "backward", caseSensitive: true, wholeWord: false });
    return { ...info, revision: 2, selection: { start: 1, end: 7 }, search: { ...info.search, options: action.command.options, outcome: "found" } };
  });
  controller.select({ start: 9, end: 10 });
  controller.changeFindOptions({ query: "Ω😀", direction: "backward", caseSensitive: true }); controller.find(); await tick();
  assert.deepEqual(calls, ["find"]);
  assert.deepEqual(controller.getSnapshot().restoredSelection, { start: 1, end: 7 });
  assert.equal(controller.getSnapshot().body, info.text);
  assert.equal(controller.getSnapshot().info.modified, false);
  assert.equal(controller.getSnapshot().info.canUndo, false);
  assert.equal(controller.getSnapshot().info.search.open, true);
  assert.equal(controller.canCopy, true); assert.equal(controller.canCut, false);
});

test("modeless Find allows new source edits and drains their acknowledgement before searching once", async () =>
{
  const typed = deferred(); let info = opened(); const calls = [];
  const controller = new NetlistEditorController(info, async (action) =>
  {
    calls.push(action.command.type); assert.equal(action.revision, info.revision);
    if (action.command.type === "text")
    {
      await typed.promise; info = { ...info, text: action.command.text, revision: 2, modified: true, canUndo: true };
    }
    else
    {
      assert.deepEqual(action.command.source, { text: "Ω R1\r\nR1", generation: 1, selection: { start: 0, end: 0 } });
      assert.equal(action.command.options.query, "R1");
      info = { ...info, revision: 3, selection: { start: 3, end: 5 }, search: { ...info.search, options: action.command.options, outcome: "found" } };
    }
    return info;
  });
  controller.changeFindOptions({ query: "R1" }); controller.edit("Ω R1\r\nR1"); controller.select({ start: 0, end: 0 }); controller.find();
  controller.find(); controller.changeFindOptions({ query: "blocked" }); controller.edit("blocked"); await tick();
  assert.deepEqual(calls, ["text"]); typed.resolve(); await tick();
  assert.deepEqual(calls, ["text", "find"]);
  assert.deepEqual(controller.getSnapshot().restoredSelection, { start: 3, end: 5 });
  assert.equal(controller.getSnapshot().info.search.open, true);
  assert.equal(controller.getSnapshot().searchDraft.query, "R1");
});

test("a Find miss restores the captured selection and remains a nonfatal status with unchanged source/history", async () =>
{
  const info = { ...opened(), modified: true, canUndo: true }; const calls = [];
  const controller = new NetlistEditorController(info, async (action) =>
  {
    calls.push(action.command.type);
    return { ...info, revision: 2, selection: action.command.source.selection, search: { ...info.search, options: action.command.options, outcome: "notFound" } };
  });
  controller.changeFindOptions({ query: "absent" }); controller.select({ start: 1, end: 7 }); controller.find(); await tick();
  assert.deepEqual(calls, ["find"]);
  assert.equal(controller.getSnapshot().error, "");
  assert.deepEqual(controller.getSnapshot().restoredSelection, { start: 1, end: 7 });
  assert.equal(controller.getSnapshot().body, info.text);
  assert.equal(controller.getSnapshot().info.canUndo, true);
  assert.equal(controller.getSnapshot().info.modified, true);
  assert.equal(controller.getSnapshot().info.search.outcome, "notFound");
});

test("Find uses an acknowledged fallback caret but refuses an unknown caret in unapplied source", async () =>
{
  for (const pending of [false, true])
  {
    const typed = deferred(); const info = opened(); const calls = [];
    const controller = new NetlistEditorController(info, async (action) =>
    {
      calls.push(action.command.type);
      if (action.command.type === "text") { await typed.promise; return { ...info, revision: 2, text: action.command.text }; }
      assert.deepEqual(action.command.source.selection, info.selection);
      return { ...info, revision: 2, search: { ...info.search, options: action.command.options, outcome: "notFound" } };
    });
    controller.changeFindOptions({ query: "Ω" });
    if (pending) { controller.edit("unacknowledged"); }
    controller.find(); await tick();
    assert.deepEqual(calls, pending ? ["text"] : ["find"]);
    if (pending) { assert.match(controller.getSnapshot().error, /caret before searching/); }
    typed.resolve(); await tick();
  }
});

test("Find rejects failed queued edits and replacement generations before dispatch", async () =>
{
  for (const replacement of [false, true])
  {
    const info = opened(); const calls = [];
    const controller = new NetlistEditorController(info, async (action) =>
    {
      calls.push(action.command.type);
      if (!replacement) { throw new Error("edit failed"); }
      return { ...info, revision: 2, text: action.command.text, generation: 2 };
    });
    controller.changeFindOptions({ query: "Ω" }); controller.edit("new Ω source"); controller.select({ start: 0, end: 0 }); controller.find();
    await tick(); assert.deepEqual(calls, ["text"]);
    assert.equal(controller.getSnapshot().body, "new Ω source");
    assert.match(controller.getSnapshot().error, replacement ? /no longer current/ : /could not be applied/);
  }
});

test("Find errors preserve source/range/options, cancel deferred exit and permit retry", async () =>
{
  const pending = deferred(); const info = opened(); let calls = 0;
  const controller = new NetlistEditorController(info, async (action) =>
  {
    calls++; if (calls === 1) { await pending.promise; throw new Error("stale search"); }
    return { ...info, revision: 2, selection: { start: 1, end: 3 }, search: { ...info.search, options: action.command.options, outcome: "found" } };
  });
  controller.changeFindOptions({ query: "Ω" }); controller.select({ start: 0, end: 0 }); controller.find(); controller.requestExit(); await tick();
  pending.resolve(); await tick();
  assert.equal(controller.getSnapshot().exitRequested, false);
  assert.equal(controller.getSnapshot().body, info.text);
  assert.deepEqual(controller.getSnapshot().restoredSelection, { start: 0, end: 0 });
  assert.equal(controller.getSnapshot().searchDraft.query, "Ω");
  controller.find(); await tick(); assert.equal(calls, 2); assert.equal(controller.getSnapshot().error, "");
});

test("Find and its controls wait for questions, Open continuation, closure and the open dialog", async () =>
{
  for (const fields of [{ pendingAction: "close" }, { pendingAction: "new" }, { pendingAction: "open" }, { openReady: true }])
  {
    let calls = 0;
    const controller = new NetlistEditorController({ ...opened(), ...fields }, async () => { calls++; throw new Error("unexpected"); });
    controller.command({ type: "openFind" }); controller.command({ type: "closeFind" }); controller.find(); controller.changeFindOptions({ query: "blocked" });
    await tick(); assert.equal(calls, 0); assert.equal(controller.getSnapshot().searchDraft.query, "");
  }
  let calls = 0;
  const controller = new NetlistEditorController(initial(), async () => { calls++; return null; });
  controller.find(); await tick(); assert.equal(calls, 0);
  controller.command({ type: "requestClose" }); await tick(); controller.find(); controller.command({ type: "openFind" });
  await tick(); assert.equal(calls, 1);
});

test("deferred exit waits for a Find result including a miss and preserves the existing dirty decision", async () =>
{
  for (const modified of [false, true])
  {
    const pending = deferred(); const calls = []; const info = { ...opened(), modified, canUndo: modified };
    const controller = new NetlistEditorController(info, async (action) =>
    {
      calls.push(action.command.type);
      if (action.command.type === "find")
      {
        await pending.promise;
        return { ...info, revision: 2, search: { ...info.search, options: action.command.options, outcome: "notFound" } };
      }
      assert.equal(action.revision, 2);
      return modified ? { ...info, revision: 3, pendingAction: "close" } : null;
    });
    controller.changeFindOptions({ query: "absent" }); controller.find(); controller.requestExit(); await tick();
    assert.deepEqual(calls, ["find"]); pending.resolve(); await tick();
    assert.deepEqual(calls, ["find", "requestClose"]);
    assert.equal(controller.getSnapshot().closed, !modified);
    if (modified) { assert.equal(controller.getSnapshot().info.pendingAction, "close"); }
  }
});
