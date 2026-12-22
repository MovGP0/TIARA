const assert = require("node:assert/strict");
const { test } = require("node:test");
const { NetlistEditorController } = require("../src/netlist-editor/controller.ts");
const { ModalEntry } = require("../src/shared/modalEntry.ts");
function initial()
{
  return { session: "source-1", revision: 1, text: "AΩ😀\r\nZ", fileName: "owned.cir", modified: true, readOnly: false, canUndo: true,
    pasteAvailable: true, optionsRequest: null, modalRequest: null, helpAvailable: true,
    selection: { start: 0, end: 0 }, selectionMode: "normal", pendingAction: null, openReady: false, generation: 7,
    fileOutcome: null, fileError: null, search: { open: false, replaceOpen: false, againEnabled: false,
      options: { query: "", direction: "forward", caseSensitive: false, wholeWord: false },
      replaceOptions: { query: "", replacement: "", caseSensitive: false, wholeWord: false }, replacementCount: null, outcome: null } };
}
function deferred()
{
  let resolve;
  const promise = new Promise((done) => { resolve = done; });
  return { promise, resolve };
}
const tick = () => new Promise(setImmediate);
function reserved(info)
{
  return { ...info, revision: info.revision + 1, modalRequest: { kind: "mode", request: "mode-lease", generation: info.generation } };
}

test("Mode drains edits and holds the shared dialog reservation across its child lifetime", async () =>
{
  const typed = deferred(); const closed = deferred(); let info = initial(); const calls = []; let opened = 0;
  const controller = new NetlistEditorController(info, async (action) =>
  {
    calls.push(action.type === "change" ? action.command.type : action.type); assert.equal(action.revision, info.revision);
    if (action.command?.type === "text")
    {
      await typed.promise; info = { ...info, revision: 2, text: action.command.text };
    }
    else if (action.type === "change")
    {
      assert.equal(action.command.type, "beginMode"); info = reserved(info);
    }
    else
    {
      assert.deepEqual(action, { type: "finishModal", kind: "mode", session: info.session, revision: info.revision, generation: 7, request: "mode-lease" });
      info = { ...info, revision: info.revision + 1, modalRequest: null };
    }
    return info;
  });
  controller.edit("AΩ😀Z"); controller.select({ start: 1, end: 7 });
  controller.openMode(async () => { opened++; await closed.promise; }); controller.openMode(async () => { opened++; });
  await tick(); assert.deepEqual(calls, ["text"]); typed.resolve(); await tick();
  assert.deepEqual(calls, ["text", "beginMode"]); assert.equal(opened, 1);
  controller.resume(); controller.finishModal(); controller.finishOptions();
  controller.edit("blocked"); controller.select({ start: 0, end: 1 }); controller.close(); controller.copy(); controller.paste(); controller.help();
  controller.openOptions(async () => { opened++; }); await controller.refreshClipboard();
  await assert.rejects(controller.suspend(), /Finish/); assert.deepEqual(calls, ["text", "beginMode"]);
  closed.resolve(); await tick(); assert.deepEqual(calls, ["text", "beginMode", "finishModal"]);
  assert.equal(controller.getSnapshot().info.modalRequest, null); assert.equal(controller.getSnapshot().body, "AΩ😀Z");
  assert.deepEqual(controller.getSnapshot().restoredSelection, { start: 1, end: 7 });
});

test("Mode permits read-only source and failed dialog opens release only their exact lease", async () =>
{
  for (const readOnly of [false, true])
  {
    const info = { ...initial(), readOnly, canUndo: !readOnly }; const calls = [];
    const controller = new NetlistEditorController(info, async (action) =>
    {
      calls.push(action.type === "change" ? action.command.type : action.type);
      return action.type === "change" ? reserved(info) : { ...info, revision: 3 };
    });
    controller.select({ start: 1, end: 7 }); controller.openMode(async () => { throw new Error("Mode is already open"); }); await tick();
    assert.deepEqual(calls, ["beginMode", "finishModal"]); assert.equal(controller.getSnapshot().info.modalRequest, null);
    assert.equal(controller.getSnapshot().body, info.text); assert.equal(controller.getSnapshot().info.readOnly, readOnly);
    assert.equal(controller.getSnapshot().info.modified, true); assert.equal(controller.getSnapshot().info.fileName, "owned.cir");
    assert.deepEqual(controller.getSnapshot().restoredSelection, { start: 1, end: 7 }); assert.match(controller.getSnapshot().error, /already open/);
  }
});

test("failed Mode completion holds source until a token-specific retry without reopening the dialog", async () =>
{
  const info = initial(); let opened = 0; let finish = 0; const calls = [];
  const controller = new NetlistEditorController(info, async (action) =>
  {
    calls.push(action.type);
    if (action.type === "change") { return reserved(info); }
    assert.equal(action.kind, "mode"); assert.equal(action.request, "mode-lease"); assert.equal(action.generation, 7);
    if (++finish === 1) { throw new Error("release failed"); }
    return { ...info, revision: 3 };
  });
  controller.openMode(async () => { opened++; }); await tick();
  controller.resume(); controller.finishOptions(); controller.edit("blocked"); controller.command({ type: "new" });
  assert.equal(controller.canSelectAll, false); assert.equal(controller.getSnapshot().body, info.text);
  controller.finishModal(); controller.finishModal(); await tick();
  assert.equal(opened, 1); assert.deepEqual(calls, ["change", "finishModal", "finishModal"]);
  assert.equal(controller.getSnapshot().error, ""); assert.equal(controller.canSelectAll, true);
});

test("Mode refuses pending actions, other modal kinds and unapplied source", async () =>
{
  for (const fields of [{ pendingAction: "close" }, { pendingAction: "new" }, { pendingAction: "open" }, { openReady: true },
    { optionsRequest: "legacy" }, { modalRequest: { kind: "options", request: "x", generation: 7 } }, { modalRequest: { kind: "mode", request: "x", generation: 7 } }])
  {
    let calls = 0;
    const controller = new NetlistEditorController({ ...initial(), ...fields }, async () => { calls++; throw new Error("unexpected"); });
    controller.openMode(async () => { calls++; }); controller.command({ type: "beginMode" }); await tick(); assert.equal(calls, 0);
  }
  const calls = []; const controller = new NetlistEditorController(initial(), async (action) => { calls.push(action.command.type); throw new Error("typing failed"); });
  controller.edit("unapplied draft"); controller.openMode(async () => { calls.push("opened"); }); await tick();
  assert.deepEqual(calls, ["text"]); assert.equal(controller.getSnapshot().body, "unapplied draft"); assert.match(controller.getSnapshot().error, /could not be applied/);
});

test("application exit waits for the real Mode entry to close and then applies the source saved checkpoint", async () =>
{
  for (const modified of [false, true])
  {
    const info = { ...initial(), modified }; const entry = new ModalEntry("Analysis Mode Selection"); const calls = [];
    const controller = new NetlistEditorController(info, async (action) =>
    {
      calls.push(action.type === "change" ? action.command.type : action.type);
      if (action.command?.type === "beginMode") { return reserved(info); }
      if (action.type === "finishModal") { return { ...info, revision: 3 }; }
      assert.equal(action.revision, 3); return modified ? { ...info, revision: 4, pendingAction: "close" } : null;
    });
    controller.openMode(() => entry.open("netlist", async () => ({ session: "mode-ui" }), () => {})); await tick();
    controller.requestExit(); await tick(); assert.deepEqual(calls, ["beginMode"]);
    assert.equal(entry.close("obsolete"), null); await tick(); assert.deepEqual(calls, ["beginMode"]);
    assert.equal(entry.close("mode-ui"), "netlist"); await tick();
    assert.deepEqual(calls, ["beginMode", "finishModal", "requestClose"]); assert.equal(controller.getSnapshot().closed, !modified);
  }
});

test("Mode release errors cancel deferred exit and a bad start reply cannot open another source's dialog", async () =>
{
  const modal = deferred(); const info = initial(); const calls = [];
  const controller = new NetlistEditorController(info, async (action) =>
  {
    calls.push(action.type); if (action.type === "finishModal") { throw new Error("completion failed"); } return reserved(info);
  });
  controller.openMode(() => modal.promise); await tick(); controller.requestExit(); modal.resolve(); await tick();
  assert.equal(controller.getSnapshot().exitRequested, false); assert.equal(controller.getSnapshot().info.modalRequest.kind, "mode");
  assert.deepEqual(calls, ["change", "finishModal"]);
  for (const patch of [{ session: "obsolete" }, { generation: 8 }, { text: "other source" },
    { modalRequest: { kind: "options", request: "wrong-kind", generation: 7 } }, { modalRequest: { kind: "mode", request: "wrong-generation", generation: 8 } }])
  {
    let opened = 0;
    const stale = new NetlistEditorController(info, async () => ({ ...reserved(info), ...patch }));
    stale.openMode(async () => { opened++; }); await tick(); assert.equal(opened, 0); assert.equal(stale.getSnapshot().body, info.text); assert.notEqual(stale.getSnapshot().error, "");
  }
});
