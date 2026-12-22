const assert = require("node:assert/strict");
const { test } = require("node:test");
const { NetlistEditorController } = require("../src/netlist-editor/controller.ts");

function initial()
{
  return { session: "editor-1", revision: 1, text: "AΩ😀\r\nZ", fileName: "owned.cir", modified: false, readOnly: false, canUndo: false,
    pasteAvailable: false, selection: { start: 0, end: 0 }, selectionMode: "normal", pendingAction: null, openReady: false,
    generation: 1, fileOutcome: null, fileError: null,
    search: { open: false, replaceOpen: false, againEnabled: true, options: { query: "Ω", direction: "forward", caseSensitive: true, wholeWord: false },
      replaceOptions: { query: "", replacement: "", caseSensitive: false, wholeWord: false }, replacementCount: null, outcome: null } };
}
function deferred()
{
  let resolve;
  const promise = new Promise((done) => { resolve = done; });
  return { promise, resolve };
}
const tick = () => new Promise(setImmediate);

test("Search Again follows native availability and its no-query result preserves the captured selection", async () =>
{
  let info = initial(); info.search = { ...info.search, againEnabled: false }; const calls = [];
  const controller = new NetlistEditorController(info, async (action) =>
  {
    calls.push(action.command.type); info = { ...info, revision: info.revision + 1 };
    if (action.command.type === "openFind") { info = { ...info, search: { ...info.search, open: true, againEnabled: true } }; }
    if (action.command.type === "closeFind") { info = { ...info, search: { ...info.search, open: false } }; }
    return info;
  });
  controller.searchAgain(); await tick(); assert.equal(controller.canSearchAgain, false); assert.deepEqual(calls, []);
  controller.command({ type: "openFind" }); await tick(); controller.command({ type: "closeFind" }); await tick();
  controller.select({ start: 1, end: 7 }); controller.searchAgain(); await tick();
  assert.deepEqual(calls, ["openFind", "closeFind", "searchAgain"]);
  assert.deepEqual(controller.getSnapshot().restoredSelection, { start: 1, end: 7 });
  assert.equal(controller.getSnapshot().body, info.text);
});

test("Search Again sends only captured source and uses confirmed options rather than an unsubmitted draft", async () =>
{
  const info = { ...initial(), readOnly: true };
  const controller = new NetlistEditorController(info, async (action) =>
  {
    assert.deepEqual(action.command, { type: "searchAgain", source: { text: info.text, generation: 1, selection: { start: 0, end: 0 } } });
    return { ...info, revision: 2, selection: { start: 1, end: 3 }, search: { ...info.search, outcome: "found" } };
  });
  controller.changeFindOptions({ query: "unsubmitted", direction: "backward", wholeWord: true });
  controller.select({ start: 0, end: 0 }); controller.searchAgain(); await tick();
  assert.deepEqual(controller.getSnapshot().restoredSelection, { start: 1, end: 3 });
  assert.deepEqual(controller.getSnapshot().info.search.options, info.search.options);
  assert.equal(controller.getSnapshot().searchDraft.query, "unsubmitted");
  assert.equal(controller.getSnapshot().info.search.open, false);
  assert.equal(controller.getSnapshot().info.modified, false); assert.equal(controller.getSnapshot().info.canUndo, false);
  assert.equal(controller.canCopy, true); assert.equal(controller.canCut, false);
});

test("Search Again drains new source and suppresses duplicate requests while retaining the current caret", async () =>
{
  const typed = deferred(); let info = initial(); const calls = [];
  const controller = new NetlistEditorController(info, async (action) =>
  {
    calls.push(action.command.type); assert.equal(action.revision, info.revision);
    if (action.command.type === "text")
    {
      await typed.promise; info = { ...info, revision: 2, text: action.command.text, modified: true, canUndo: true };
    }
    else
    {
      assert.deepEqual(action.command.source, { text: "Ω Ω", generation: 1, selection: { start: 0, end: 2 } });
      info = { ...info, revision: 3, selection: { start: 3, end: 5 }, search: { ...info.search, outcome: "found" } };
    }
    return info;
  });
  controller.edit("Ω Ω"); controller.select({ start: 0, end: 2 }); controller.searchAgain(); controller.searchAgain(); controller.edit("blocked");
  await tick(); assert.deepEqual(calls, ["text"]); typed.resolve(); await tick();
  assert.deepEqual(calls, ["text", "searchAgain"]);
  assert.deepEqual(controller.getSnapshot().restoredSelection, { start: 3, end: 5 });
});

test("Search Again refuses an unknown pending caret, failed edits and replaced source generations", async () =>
{
  for (const failure of ["caret", "failed", "generation"])
  {
    const typed = deferred(); const info = initial(); const calls = [];
    const controller = new NetlistEditorController(info, async (action) =>
    {
      calls.push(action.command.type); await typed.promise;
      if (failure === "failed") { throw new Error("edit failed"); }
      return { ...info, revision: 2, text: action.command.text, generation: failure === "generation" ? 2 : 1 };
    });
    controller.edit("new Ω");
    if (failure !== "caret") { controller.select({ start: 0, end: 0 }); }
    controller.searchAgain(); await tick();
    if (failure === "caret") { assert.match(controller.getSnapshot().error, /caret before searching/); }
    typed.resolve(); await tick();
    assert.deepEqual(calls, ["text"]); assert.equal(controller.getSnapshot().body, "new Ω");
    if (failure !== "caret") { assert.match(controller.getSnapshot().error, failure === "failed" ? /could not be applied/ : /no longer current/); }
  }
});

test("Search Again does not dispatch for questions, Open continuations, closed sessions or unavailable state", async () =>
{
  for (const fields of [{ pendingAction: "close" }, { pendingAction: "new" }, { pendingAction: "open" }, { openReady: true }, { search: { ...initial().search, againEnabled: false } }])
  {
    let calls = 0;
    const controller = new NetlistEditorController({ ...initial(), ...fields }, async () => { calls++; throw new Error("unexpected"); });
    controller.select({ start: 0, end: 0 }); controller.searchAgain(); await tick();
    assert.equal(calls, 0); assert.equal(controller.canSearchAgain, false);
  }
  let calls = 0;
  const controller = new NetlistEditorController(initial(), async () => { calls++; return null; });
  controller.command({ type: "requestClose" }); await tick(); controller.searchAgain(); await tick(); assert.equal(calls, 1);
});

test("Search Again errors retain the captured selection, cancel exit and permit retry", async () =>
{
  const pending = deferred(); const info = initial(); let calls = 0;
  const controller = new NetlistEditorController(info, async () =>
  {
    calls++; if (calls === 1) { await pending.promise; throw new Error("stale request"); }
    return { ...info, revision: 2, selection: { start: 1, end: 3 }, search: { ...info.search, outcome: "found" } };
  });
  controller.select({ start: 0, end: 0 }); controller.searchAgain(); controller.requestExit(); await tick(); pending.resolve(); await tick();
  assert.equal(controller.getSnapshot().body, info.text);
  assert.equal(controller.getSnapshot().exitRequested, false);
  assert.deepEqual(controller.getSnapshot().restoredSelection, { start: 0, end: 0 });
  controller.searchAgain(); await tick(); assert.equal(calls, 2); assert.equal(controller.getSnapshot().error, "");
});

test("deferred exit waits for Search Again including misses and retains the existing saved-state decision", async () =>
{
  for (const modified of [false, true])
  {
    const pending = deferred(); const calls = []; const info = { ...initial(), modified, canUndo: modified };
    const controller = new NetlistEditorController(info, async (action) =>
    {
      calls.push(action.command.type);
      if (action.command.type === "searchAgain")
      {
        await pending.promise; return { ...info, revision: 2, search: { ...info.search, outcome: "notFound" } };
      }
      assert.equal(action.revision, 2);
      return modified ? { ...info, revision: 3, pendingAction: "close" } : null;
    });
    controller.searchAgain(); controller.requestExit(); await tick(); assert.deepEqual(calls, ["searchAgain"]);
    pending.resolve(); await tick(); assert.deepEqual(calls, ["searchAgain", "requestClose"]);
    assert.equal(controller.getSnapshot().closed, !modified);
    if (modified) { assert.equal(controller.getSnapshot().info.pendingAction, "close"); }
  }
});
