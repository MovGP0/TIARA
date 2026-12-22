const assert = require("node:assert/strict");
const { test } = require("node:test");
const { NetlistEditorController } = require("../src/netlist-editor/controller.ts");
const tick = () => new Promise(setImmediate);
function initial(fields = {})
{
  return { session: "source", revision: 1, generation: 7, text: "AΩ😀Z", fileName: "source.cir", modified: true,
    readOnly: false, canUndo: true, printerSetupAvailable: true, optionsRequest: null, modalRequest: null,
    selection: { start: 0, end: 0 }, pendingAction: null, openReady: false,
    search: { options: {}, replaceOptions: {} }, ...fields };
}
function reserved(info)
{
  return { ...info, revision: info.revision + 1,
    modalRequest: { kind: "printerSetup", request: "printer-lease", generation: info.generation } };
}
test("Printer Setup drains typing, captures the exact lease, and holds selection until native completion", async () =>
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
    assert.deepEqual(action, { type: "finishModal", session: "source", revision: 3, generation: 7, kind: "printerSetup", request: "printer-lease" });
    return { ...info, revision: 4, modalRequest: null };
  });
  let opened = 0;
  const native = async (request) =>
  {
    opened++; assert.deepEqual(request, { session: "source", revision: 3, generation: 7, request: "printer-lease" }); await closed;
  };
  controller.edit("new source Ω"); controller.select({ start: 1, end: 3 }); controller.openPrinterSetup(native);
  await tick(); assert.deepEqual(calls, ["text"]); typing(); await tick();
  assert.deepEqual(calls, ["text", "beginPrinterSetup"]); assert.equal(opened, 1);
  controller.openPrinterSetup(native); controller.openMode(native); controller.resume(); controller.finishModal(); controller.close(); controller.edit("blocked");
  assert.equal(controller.getSnapshot().busy, true); close(); await tick();
  assert.deepEqual(calls, ["text", "beginPrinterSetup", "finishModal"]);
  assert.equal(controller.getSnapshot().body, "new source Ω"); assert.deepEqual(controller.getSnapshot().restoredSelection, { start: 1, end: 3 });
});
test("Printer Setup supports read-only source and releases the lease on provider failure", async () =>
{
  for (const readOnly of [false, true])
  {
    const info = initial({ readOnly }); const calls = [];
    const controller = new NetlistEditorController(info, async (action) =>
    {
      calls.push(action.command?.type ?? action.type);
      return action.command ? reserved(info) : { ...info, revision: 3 };
    });
    controller.openPrinterSetup(async () => { throw new Error("no printer"); }); controller.requestExit(); await tick();
    assert.deepEqual(calls, ["beginPrinterSetup", "finishModal"]);
    assert.equal(controller.getSnapshot().exitRequested, false); assert.match(controller.getSnapshot().error, /no printer/);
    assert.equal(controller.getSnapshot().info.readOnly, readOnly); assert.equal(controller.getSnapshot().body, info.text);
  }
});
test("Printer Setup is unavailable without capability and while another source operation owns the editor", async () =>
{
  for (const fields of [{ printerSetupAvailable: false }, { printerSetupAvailable: undefined }, { pendingAction: "close" },
    { openReady: true }, { modalRequest: { kind: "mode", request: "other", generation: 7 } }])
  {
    let calls = 0; const controller = new NetlistEditorController(initial(fields), async () => { calls++; });
    controller.openPrinterSetup(async () => { calls++; }); controller.command({ type: "beginPrinterSetup" }); await tick(); assert.equal(calls, 0);
  }
});
test("failed lease completion retries only completion and never reopens Printer Setup", async () =>
{
  const info = initial(); let opened = 0; let finished = 0;
  const controller = new NetlistEditorController(info, async (action) =>
  {
    if (action.command) { return reserved(info); }
    if (++finished === 1) { throw new Error("release failed"); }
    return { ...info, revision: 3 };
  });
  controller.openPrinterSetup(async () => { opened++; }); await tick();
  assert.equal(controller.canPrinterSetup, false); controller.finishModal(); await tick();
  assert.equal(opened, 1); assert.equal(finished, 2); assert.equal(controller.canPrinterSetup, true);
});
test("application close waits for Printer Setup and its exact completion", async () =>
{
  const info = initial({ modified: false }); const calls = []; let close;
  const closed = new Promise((resolve) => { close = resolve; });
  const controller = new NetlistEditorController(info, async (action) =>
  {
    calls.push(action.command?.type ?? action.type);
    if (action.command?.type === "beginPrinterSetup") { return reserved(info); }
    if (action.type === "finishModal") { return { ...info, revision: 3 }; }
    assert.equal(action.command.type, "requestClose"); return null;
  });
  controller.openPrinterSetup(() => closed); await tick(); controller.requestExit(); await tick();
  assert.deepEqual(calls, ["beginPrinterSetup"]); close(); await tick();
  assert.deepEqual(calls, ["beginPrinterSetup", "finishModal", "requestClose"]); assert.equal(controller.getSnapshot().closed, true);
});
