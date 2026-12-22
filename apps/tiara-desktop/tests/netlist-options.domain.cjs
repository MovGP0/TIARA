const assert = require("node:assert/strict");
const { test } = require("node:test");
const { NetlistEditorController } = require("../src/netlist-editor/controller.ts");
const { AnalysisOptionsEntry } = require("../src/analysis-options/entry.ts");

function initial()
{
  return { session: "editor-1", revision: 1, text: "source Ω\r\n", fileName: "owned.cir", modified: false, readOnly: false, canUndo: false,
    pasteAvailable: true, optionsRequest: null, selection: { start: 0, end: 0 }, selectionMode: "normal", pendingAction: null, openReady: false,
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

test("Options drains edits, holds its native reservation through modal close and blocks competing controls", async () =>
{
  const typed = deferred(); const modal = deferred(); let info = initial(); const calls = []; let opened = 0;
  const controller = new NetlistEditorController(info, async (action) =>
  {
    calls.push(action.type === "change" ? action.command.type : action.type); assert.equal(action.revision, info.revision);
    if (action.type === "finishOptions")
    {
      assert.equal(action.request, "lease-1"); info = { ...info, revision: 4, optionsRequest: null };
    }
    else if (action.command.type === "text")
    {
      await typed.promise; info = { ...info, revision: 2, text: action.command.text, modified: true, canUndo: true };
    }
    else { info = { ...info, revision: 3, optionsRequest: "lease-1" }; }
    return info;
  });
  controller.edit("draft Ω"); controller.select({ start: 0, end: 5 });
  controller.openOptions(async () => { opened++; await modal.promise; }); controller.openOptions(async () => { opened++; });
  await tick(); assert.deepEqual(calls, ["text"]); typed.resolve(); await tick();
  assert.equal(opened, 1); assert.deepEqual(calls, ["text", "beginOptions"]);
  controller.resume(); assert.equal(controller.getSnapshot().busy, true);
  controller.edit("blocked"); controller.command({ type: "new" }); controller.copy(); controller.paste(); controller.find(); controller.selectAll();
  await controller.refreshClipboard(); await assert.rejects(controller.suspend(), /Finish/);
  assert.deepEqual(calls, ["text", "beginOptions"]);
  modal.resolve(); await tick(); assert.deepEqual(calls, ["text", "beginOptions", "finishOptions"]);
  assert.equal(controller.getSnapshot().body, "draft Ω"); assert.equal(controller.getSnapshot().busy, false);
  assert.equal(controller.getSnapshot().info.optionsRequest, null);
  assert.deepEqual(controller.getSnapshot().restoredSelection, { start: 0, end: 5 });
});

test("Options may open for read-only source and an open failure releases the reservation without losing draft", async () =>
{
  for (const readOnly of [false, true])
  {
    const info = { ...initial(), readOnly, modified: true, canUndo: !readOnly }; const calls = [];
    const controller = new NetlistEditorController(info, async (action) =>
    {
      calls.push(action.type === "change" ? action.command.type : action.type);
      return { ...info, revision: action.type === "change" ? 2 : 3, optionsRequest: action.type === "change" ? "lease" : null };
    });
    controller.openOptions(async () => { throw new Error("Shared dialog already open"); }); await tick();
    assert.deepEqual(calls, ["beginOptions", "finishOptions"]);
    assert.equal(controller.getSnapshot().body, info.text); assert.equal(controller.getSnapshot().info.fileName, info.fileName);
    assert.equal(controller.getSnapshot().info.canUndo, !readOnly); assert.equal(controller.getSnapshot().info.modified, true);
    assert.equal(controller.getSnapshot().info.optionsRequest, null); assert.match(controller.getSnapshot().error, /already open/);
  }
});

test("failed modal completion keeps source reserved and can retry the captured owner/revision/token", async () =>
{
  const info = initial(); const calls = []; let finish = 0; let opened = 0;
  const controller = new NetlistEditorController(info, async (action) =>
  {
    calls.push(action.type);
    if (action.type === "change") { return { ...info, revision: 2, optionsRequest: "lease" }; }
    assert.deepEqual(action, { type: "finishOptions", session: info.session, revision: 2, request: "lease" });
    finish++; if (finish === 1) { throw new Error("Completion failed"); }
    return { ...info, revision: 3, optionsRequest: null };
  });
  controller.openOptions(async () => { opened++; }); await tick();
  assert.equal(controller.getSnapshot().busy, false); assert.equal(controller.canSelectAll, false);
  controller.resume(); controller.edit("blocked"); controller.command({ type: "new" });
  await assert.rejects(controller.suspend(), /Finish/);
  assert.equal(controller.getSnapshot().body, info.text);
  controller.finishOptions(); controller.finishOptions(); await tick();
  assert.equal(opened, 1); assert.deepEqual(calls, ["change", "finishOptions", "finishOptions"]);
  assert.equal(controller.getSnapshot().info.optionsRequest, null); assert.equal(controller.getSnapshot().error, "");
});

test("Options refuses unapplied edits, stale starts, pending questions and Open continuations", async () =>
{
  for (const fields of [{ pendingAction: "close" }, { pendingAction: "new" }, { pendingAction: "open" }, { openReady: true }, { optionsRequest: "existing" }])
  {
    let calls = 0; let opened = 0;
    const controller = new NetlistEditorController({ ...initial(), ...fields }, async () => { calls++; throw new Error("unexpected"); });
    controller.openOptions(async () => { opened++; }); await tick(); assert.equal(calls, 0); assert.equal(opened, 0);
  }
  const calls = []; let opened = 0;
  const controller = new NetlistEditorController(initial(), async (action) => { calls.push(action.command.type); throw new Error("edit failed"); });
  controller.edit("unapplied draft"); controller.openOptions(async () => { opened++; }); await tick();
  assert.deepEqual(calls, ["text"]); assert.equal(opened, 0); assert.equal(controller.getSnapshot().body, "unapplied draft");
  assert.match(controller.getSnapshot().error, /could not be applied/);
  const obsolete = new NetlistEditorController(initial(), async () => { throw new Error("obsolete owner"); });
  obsolete.openOptions(async () => { opened++; }); await tick(); assert.equal(opened, 0); assert.match(obsolete.getSnapshot().error, /obsolete owner/);
});

test("exit waits through the actual shared entry session and then uses the unchanged saved checkpoint", async () =>
{
  for (const modified of [false, true])
  {
    const info = { ...initial(), modified, canUndo: modified }; const calls = []; const entry = new AnalysisOptionsEntry();
    const controller = new NetlistEditorController(info, async (action) =>
    {
      calls.push(action.type === "change" ? action.command.type : action.type);
      if (action.type === "finishOptions") { return { ...info, revision: 3, optionsRequest: null }; }
      if (action.command.type === "beginOptions") { return { ...info, revision: 2, optionsRequest: "lease" }; }
      assert.equal(action.revision, 3);
      return modified ? { ...info, revision: 4, pendingAction: "close" } : null;
    });
    controller.openOptions(() => entry.open("netlist", async () => ({ session: "options-1" }), () => {})); await tick();
    controller.requestExit(); await tick(); assert.deepEqual(calls, ["beginOptions"]);
    assert.equal(entry.close("options-1"), "netlist"); await tick();
    assert.deepEqual(calls, ["beginOptions", "finishOptions", "requestClose"]);
    assert.equal(controller.getSnapshot().closed, !modified);
    if (modified) { assert.equal(controller.getSnapshot().info.pendingAction, "close"); }
  }
});

test("Options errors cancel a pending exit while preserving source and reservation recovery", async () =>
{
  const modal = deferred(); const info = initial(); const calls = [];
  const controller = new NetlistEditorController(info, async (action) =>
  {
    calls.push(action.type === "change" ? action.command.type : action.type);
    if (action.type === "finishOptions") { throw new Error("completion failed"); }
    return { ...info, revision: 2, optionsRequest: "lease" };
  });
  controller.openOptions(() => modal.promise); await tick(); controller.requestExit(); modal.resolve(); await tick();
  assert.deepEqual(calls, ["beginOptions", "finishOptions"]); assert.equal(controller.getSnapshot().exitRequested, false);
  assert.equal(controller.getSnapshot().body, info.text); assert.equal(controller.getSnapshot().info.optionsRequest, "lease");
});

test("shared Options entry refuses concurrent opens, including a pending provider, and ignores stale closure", async () =>
{
  const entry = new AnalysisOptionsEntry(); const provider = deferred(); let firstClosed = false; let presents = 0;
  const first = entry.open("netlist", () => provider.promise, () => { presents++; }).then(() => { firstClosed = true; });
  await assert.rejects(entry.open("schematic", async () => { throw new Error("must not run"); }, () => {}), /already open/);
  assert.equal(entry.close("unknown"), null); provider.resolve({ session: "one" }); await tick();
  assert.equal(presents, 1); assert.equal(firstClosed, false); assert.equal(entry.active, true);
  assert.equal(entry.close("obsolete"), null); assert.equal(entry.close("one"), "netlist"); await first;
  assert.equal(entry.active, false); assert.equal(firstClosed, true);
  await entry.open("schematic", async () => ({ session: "two" }), () => { presents++; });
  assert.equal(entry.active, true); assert.equal(entry.close("one"), null); assert.equal(entry.close("two"), "schematic");
  assert.equal(presents, 2);
});

test("shared Options entry releases failed and missing providers and permits a fresh dialog", async () =>
{
  const entry = new AnalysisOptionsEntry(); let presents = 0;
  await assert.rejects(entry.open("netlist", async () => { throw new Error("open failed"); }, () => { presents++; }), /open failed/);
  assert.equal(entry.active, false);
  await assert.rejects(entry.open("schematic", async () => null, () => { presents++; }), /did not open/);
  assert.equal(entry.active, false); assert.equal(presents, 0);
  await entry.open("schematic", async () => ({ session: "fresh" }), () => { presents++; });
  assert.equal(presents, 1); assert.equal(entry.close("fresh"), "schematic");
});
