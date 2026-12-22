const assert = require("node:assert/strict");
const { test } = require("node:test");
const { NetlistEditorController } = require("../src/netlist-editor/controller.ts");
const { printShortcut } = require("../src/netlist-editor/selection.ts");
const tick = () => new Promise(setImmediate);

test("Print shortcut accepts Ctrl or Meta and rejects IME and unrelated modifiers", () =>
{
  const key = { key: "p", ctrlKey: true, metaKey: false, altKey: false, shiftKey: false, isComposing: false };
  assert.equal(printShortcut(key), true);
  assert.equal(printShortcut({ ...key, key: "P" }), true);
  assert.equal(printShortcut({ ...key, ctrlKey: false, metaKey: true }), true);
  for (const fields of [{ ctrlKey: false }, { altKey: true }, { shiftKey: true }, { isComposing: true }, { key: "o" }])
  {
    assert.equal(printShortcut({ ...key, ...fields }), false);
  }
});
function initial(fields = {})
{
  return { session: "source", revision: 1, generation: 7, text: "AΩ😀Z", fileName: "source.cir", modified: true,
    readOnly: false, canUndo: true, printAvailable: true, optionsRequest: null, modalRequest: null,
    selection: { start: 0, end: 0 }, pendingAction: null, openReady: false,
    search: { options: {}, replaceOptions: {} }, ...fields };
}
function reserved(info)
{
  return { ...info, revision: info.revision + 1,
    modalRequest: { kind: "print", request: "print-lease", generation: info.generation } };
}
test("Print drains typing, captures the exact lease, and holds selection until native completion", async () =>
{
  let info = initial(); const calls = []; let close; let typing;
  const closed = new Promise((resolve) => { close = resolve; });
  const typed = new Promise((resolve) => { typing = resolve; });
  const controller = new NetlistEditorController(info, async (action) =>
  {
    calls.push(action.command?.type ?? action.type);
    if (action.command?.type === "text")
    {
      await typed; info = { ...info, revision: 2, text: action.command.text }; return info;
    }
    if (action.command) { info = reserved(info); return info; }
    assert.deepEqual(action, { type: "finishModal", session: "source", revision: 3, generation: 7, kind: "print", request: "print-lease" });
    return { ...info, revision: 4, modalRequest: null };
  });
  let opened = 0;
  const native = async (request) =>
  {
    opened++; assert.deepEqual(request, { session: "source", revision: 3, generation: 7, request: "print-lease" }); await closed;
  };
  controller.edit("new source Ω"); controller.select({ start: 1, end: 3 }); controller.openPrint(native);
  await tick(); assert.deepEqual(calls, ["text"]); typing(); await tick();
  assert.deepEqual(calls, ["text", "beginPrint"]); assert.equal(opened, 1);
  controller.openPrint(native); controller.openMode(native); controller.resume(); controller.finishModal(); controller.close(); controller.edit("blocked");
  assert.equal(controller.getSnapshot().busy, true); close(); await tick();
  assert.deepEqual(calls, ["text", "beginPrint", "finishModal"]);
  assert.equal(controller.getSnapshot().body, "new source Ω"); assert.deepEqual(controller.getSnapshot().restoredSelection, { start: 1, end: 3 });
});
test("Print supports read-only source and releases the lease on provider failure", async () =>
{
  for (const readOnly of [false, true])
  {
    const info = initial({ readOnly }); const calls = [];
    const controller = new NetlistEditorController(info, async (action) =>
    {
      calls.push(action.command?.type ?? action.type);
      return action.command ? reserved(info) : { ...info, revision: 3 };
    });
    controller.openPrint(async () => { throw new Error("no printer"); }); controller.requestExit(); await tick();
    assert.deepEqual(calls, ["beginPrint", "finishModal"]);
    assert.equal(controller.getSnapshot().exitRequested, false); assert.match(controller.getSnapshot().error, /no printer/);
    assert.equal(controller.getSnapshot().info.readOnly, readOnly); assert.equal(controller.getSnapshot().body, info.text);
  }
});
test("Print is unavailable without capability and while another source operation owns the editor", async () =>
{
  for (const fields of [{ printAvailable: false }, { printAvailable: undefined }, { pendingAction: "close" },
    { openReady: true }, { modalRequest: { kind: "mode", request: "other", generation: 7 } }])
  {
    let calls = 0; const controller = new NetlistEditorController(initial(fields), async () => { calls++; });
    controller.openPrint(async () => { calls++; }); controller.command({ type: "beginPrint" }); await tick(); assert.equal(calls, 0);
  }
});
test("failed lease completion retries only completion and never reopens Print", async () =>
{
  const info = initial(); let opened = 0; let finished = 0;
  const controller = new NetlistEditorController(info, async (action) =>
  {
    if (action.command) { return reserved(info); }
    if (++finished === 1) { throw new Error("release failed"); }
    return { ...info, revision: 3 };
  });
  controller.openPrint(async () => { opened++; }); await tick();
  assert.equal(controller.canPrint, false); controller.finishModal(); await tick();
  assert.equal(opened, 1); assert.equal(finished, 2); assert.equal(controller.canPrint, true);
});
test("application close waits for Print and its exact completion", async () =>
{
  const info = initial({ modified: false }); const calls = []; let close;
  const closed = new Promise((resolve) => { close = resolve; });
  const controller = new NetlistEditorController(info, async (action) =>
  {
    calls.push(action.command?.type ?? action.type);
    if (action.command?.type === "beginPrint") { return reserved(info); }
    if (action.type === "finishModal") { return { ...info, revision: 3 }; }
    assert.equal(action.command.type, "requestClose"); return null;
  });
  controller.openPrint(() => closed); await tick(); controller.requestExit(); await tick();
  assert.deepEqual(calls, ["beginPrint"]); close(); await tick();
  assert.deepEqual(calls, ["beginPrint", "finishModal", "requestClose"]); assert.equal(controller.getSnapshot().closed, true);
});
