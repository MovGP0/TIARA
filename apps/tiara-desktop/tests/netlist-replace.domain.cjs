const assert = require("node:assert/strict");
const { test } = require("node:test");
const { NetlistEditorController } = require("../src/netlist-editor/controller.ts");

function initial()
{
  return { session: "editor-1", revision: 1, text: "Ω Ω\r\n", fileName: "owned.cir", modified: false, readOnly: false, canUndo: false,
    pasteAvailable: false, selection: { start: 0, end: 0 }, selectionMode: "normal", pendingAction: null, openReady: false,
    generation: 1, fileOutcome: null, fileError: null,
    search: { open: false, replaceOpen: true, againEnabled: true, options: { query: "find", direction: "backward", caseSensitive: false, wholeWord: false },
      replaceOptions: { query: "", replacement: "", caseSensitive: false, wholeWord: false }, replacementCount: null, outcome: null } };
}
function deferred()
{
  let resolve;
  const promise = new Promise((done) => { resolve = done; });
  return { promise, resolve };
}
const tick = () => new Promise(setImmediate);

test("Replace captures one/all options and restores the host caret and grouped Undo state", async () =>
{
  for (const mode of ["one", "all"])
  {
    const info = initial(); const calls = [];
    const controller = new NetlistEditorController(info, async (action) =>
    {
      calls.push(action.command.type);
      if (action.command.type === "undo") { return { ...info, revision: 3, selection: { start: 0, end: 2 } }; }
      assert.deepEqual(action.command, { type: "replace", mode, source: { text: info.text, generation: 1, selection: { start: 0, end: 0 } },
        options: { query: "Ω", replacement: "μ😀", caseSensitive: true, wholeWord: true } });
      return { ...info, revision: 2, text: mode === "all" ? "μ😀 μ😀\r\n" : "μ😀 Ω\r\n", modified: true, canUndo: true,
        selection: { start: mode === "all" ? 15 : 6, end: mode === "all" ? 15 : 6 }, search: { ...info.search, replacementCount: mode === "all" ? 2 : 1, outcome: "replaced" } };
    });
    controller.changeReplaceOptions({ query: "Ω", replacement: "μ😀", caseSensitive: true, wholeWord: true }); controller.replace(mode); await tick();
    assert.deepEqual(controller.getSnapshot().restoredSelection, { start: mode === "all" ? 15 : 6, end: mode === "all" ? 15 : 6 });
    assert.equal(controller.getSnapshot().info.fileName, info.fileName);
    assert.equal(controller.getSnapshot().info.canUndo, true);
    controller.command({ type: "undo" }); await tick();
    assert.equal(controller.getSnapshot().body, info.text); assert.equal(controller.getSnapshot().info.modified, false);
    assert.deepEqual(calls, ["replace", "undo"]);
  }
});

test("Replace and Find retain independent unsubmitted drafts across panel switching and cancellation", async () =>
{
  let info = initial(); const calls = [];
  const controller = new NetlistEditorController(info, async (action) =>
  {
    calls.push(action.command.type); info = { ...info, revision: info.revision + 1,
      search: { ...info.search, open: action.command.type === "openFind", replaceOpen: action.command.type === "openReplace" } };
    return info;
  });
  controller.changeFindOptions({ query: "find-only", direction: "backward" });
  controller.changeReplaceOptions({ query: "replace-only", replacement: "μ", caseSensitive: true });
  controller.command({ type: "closeFind" }); await tick(); controller.command({ type: "openFind" }); await tick();
  controller.command({ type: "openReplace" }); await tick();
  assert.deepEqual(calls, ["closeFind", "openFind", "openReplace"]);
  assert.equal(controller.getSnapshot().searchDraft.query, "find-only");
  assert.equal(controller.getSnapshot().searchDraft.direction, "backward");
  assert.equal(controller.getSnapshot().replaceDraft.query, "replace-only");
  assert.equal(controller.getSnapshot().replaceDraft.replacement, "μ");
  assert.equal(controller.getSnapshot().body, info.text);
});

test("Replace Find Next uses replacement draft options and remains available for read-only source", async () =>
{
  const info = { ...initial(), readOnly: true }; const calls = [];
  const controller = new NetlistEditorController(info, async (action) =>
  {
    calls.push(action.command.type);
    assert.deepEqual(action.command.options, { query: "Ω", replacement: "x", caseSensitive: true, wholeWord: false });
    return { ...info, revision: 2, selection: { start: 0, end: 2 }, search: { ...info.search, outcome: "found" } };
  });
  controller.changeReplaceOptions({ query: "Ω", replacement: "x", caseSensitive: true });
  assert.equal(controller.canReplace, false); controller.replace("one"); controller.replace("all"); controller.find(); await tick();
  assert.deepEqual(calls, ["findReplacement"]);
  assert.deepEqual(controller.getSnapshot().restoredSelection, { start: 0, end: 2 });
  assert.equal(controller.getSnapshot().info.modified, false);
});

test("Replace drains queued typing before one captured request and suppresses repeated writes", async () =>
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
      assert.deepEqual(action.command.source, { text: "AΩ😀Z", generation: 1, selection: { start: 1, end: 7 } });
      info = { ...info, revision: 3, text: "AXZ", selection: { start: 3, end: 3 }, search: { ...info.search, outcome: "replaced", replacementCount: 1 } };
    }
    return info;
  });
  controller.changeReplaceOptions({ query: "Ω😀", replacement: "X" }); controller.edit("AΩ😀Z");
  controller.select({ start: 1, end: 7 }); controller.replace("all"); controller.replace("all"); controller.edit("blocked"); await tick();
  assert.deepEqual(calls, ["text"]); typed.resolve(); await tick();
  assert.deepEqual(calls, ["text", "replace"]); assert.equal(controller.getSnapshot().body, "AXZ");
});

test("Replace misses preserve current source/range and history while an empty replacement is sent exactly", async () =>
{
  const info = { ...initial(), modified: true, canUndo: true };
  const controller = new NetlistEditorController(info, async (action) =>
  {
    assert.equal(action.command.options.replacement, "");
    return { ...info, revision: 2, selection: action.command.source.selection,
      search: { ...info.search, outcome: "notFound", replacementCount: null } };
  });
  controller.changeReplaceOptions({ query: "absent", replacement: "" }); controller.select({ start: 0, end: 2 }); controller.replace("one"); await tick();
  assert.equal(controller.getSnapshot().body, info.text); assert.equal(controller.getSnapshot().info.modified, true);
  assert.equal(controller.getSnapshot().info.canUndo, true); assert.equal(controller.getSnapshot().error, "");
  assert.deepEqual(controller.getSnapshot().restoredSelection, { start: 0, end: 2 });
});

test("Replace blocks failed edits, unknown pending caret and replaced generations without destructive dispatch", async () =>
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
    controller.changeReplaceOptions({ query: "Ω", replacement: "x" }); controller.edit("new Ω");
    if (failure !== "caret") { controller.select({ start: 0, end: 0 }); }
    controller.replace("all"); await tick();
    if (failure === "caret") { assert.match(controller.getSnapshot().error, /caret before replacing/); }
    typed.resolve(); await tick(); assert.deepEqual(calls, ["text"]); assert.equal(controller.getSnapshot().body, "new Ω");
    if (failure !== "caret") { assert.match(controller.getSnapshot().error, failure === "failed" ? /could not be applied/ : /no longer current/); }
  }
});

test("Replace blocks questions, Open continuations, closed panels and read-only source", async () =>
{
  for (const fields of [{ pendingAction: "close" }, { pendingAction: "new" }, { pendingAction: "open" }, { openReady: true }, { readOnly: true }, { search: { ...initial().search, replaceOpen: false } }])
  {
    let calls = 0;
    const controller = new NetlistEditorController({ ...initial(), ...fields }, async () => { calls++; throw new Error("unexpected"); });
    controller.replace("one"); controller.replace("all"); await tick(); assert.equal(calls, 0); assert.equal(controller.canReplace, false);
  }
});

test("Replace errors preserve draft/options/range, cancel exit and allow a current-revision retry", async () =>
{
  const pending = deferred(); const info = initial(); let calls = 0;
  const controller = new NetlistEditorController(info, async () =>
  {
    calls++; if (calls === 1) { await pending.promise; throw new Error("stale replacement"); }
    return { ...info, revision: 2, text: "x x\r\n", modified: true, canUndo: true, selection: { start: 3, end: 3 }, search: { ...info.search, outcome: "replaced", replacementCount: 2 } };
  });
  controller.changeReplaceOptions({ query: "Ω", replacement: "x" }); controller.select({ start: 0, end: 0 });
  controller.replace("all"); controller.requestExit(); await tick(); pending.resolve(); await tick();
  assert.equal(controller.getSnapshot().body, info.text); assert.equal(controller.getSnapshot().exitRequested, false);
  assert.deepEqual(controller.getSnapshot().restoredSelection, { start: 0, end: 0 });
  assert.equal(controller.getSnapshot().replaceDraft.replacement, "x");
  controller.replace("all"); await tick(); assert.equal(calls, 2); assert.equal(controller.getSnapshot().error, "");
});

test("deferred exit waits for Replace and uses the returned checkpoint after a dirty or clean replacement", async () =>
{
  for (const modified of [false, true])
  {
    const pending = deferred(); const calls = []; const info = initial();
    const controller = new NetlistEditorController(info, async (action) =>
    {
      calls.push(action.command.type);
      if (action.command.type === "replace")
      {
        await pending.promise; return { ...info, revision: 2, text: "x", modified, canUndo: true, selection: { start: 1, end: 1 },
          search: { ...info.search, outcome: "replaced", replacementCount: 2 } };
      }
      assert.equal(action.revision, 2);
      return modified ? { ...info, revision: 3, text: "x", modified, pendingAction: "close" } : null;
    });
    controller.changeReplaceOptions({ query: "Ω", replacement: "x" }); controller.replace("all"); controller.requestExit(); await tick();
    assert.deepEqual(calls, ["replace"]); pending.resolve(); await tick();
    assert.deepEqual(calls, ["replace", "requestClose"]); assert.equal(controller.getSnapshot().closed, !modified);
    if (modified) { assert.equal(controller.getSnapshot().info.pendingAction, "close"); }
  }
});
