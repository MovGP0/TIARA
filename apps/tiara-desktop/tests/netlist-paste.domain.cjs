const assert = require("node:assert/strict");
const { test } = require("node:test");
const { NetlistEditorController } = require("../src/netlist-editor/controller.ts");

function initial()
{
  return { session: "editor-1", revision: 1, text: "source", fileName: "noname.cir", modified: false, readOnly: false, canUndo: false,
    search: { open: false, replaceOpen: false, againEnabled: false, options: { query: "", direction: "forward", caseSensitive: false, wholeWord: false },
      replaceOptions: { query: "", replacement: "", caseSensitive: false, wholeWord: false }, replacementCount: null, outcome: null },
    pasteAvailable: true, selection: { start: 0, end: 0 }, selectionMode: "normal", pendingAction: null, openReady: false,
    generation: 1, fileOutcome: null, fileError: null };
}
function deferred()
{
  let resolve;
  const promise = new Promise((done) => { resolve = done; });
  return { promise, resolve };
}
const tick = () => new Promise(setImmediate);

test("Paste inserts into an empty document without requiring a nonempty selection", async () =>
{
  const info = { ...initial(), text: "" }; const calls = [];
  const controller = new NetlistEditorController(info, async (action) =>
  {
    calls.push(action.command.type);
    assert.deepEqual(action.command.source, { text: "", generation: 1, selection: { start: 0, end: 0 } });
    return { ...info, revision: 2, text: "Ω\n", modified: true, canUndo: true, selection: { start: 3, end: 3 } };
  });
  assert.equal(controller.canPaste, true); controller.paste(); await tick();
  assert.deepEqual(calls, ["paste"]); assert.equal(controller.getSnapshot().body, "Ω\n");
  assert.deepEqual(controller.getSnapshot().restoredSelection, { start: 3, end: 3 });
});

test("Paste drains queued typing and replaces its captured Unicode range once", async () =>
{
  const typed = deferred(); const calls = []; let server = initial();
  const controller = new NetlistEditorController(server, async (action) =>
  {
    calls.push(action.command.type); assert.equal(action.revision, server.revision);
    if (action.command.type === "text")
    {
      await typed.promise; server = { ...server, revision: 2, text: action.command.text, modified: true, canUndo: true };
    }
    else
    {
      assert.deepEqual(action.command.source, { text: "AΩ😀Z", generation: 1, selection: { start: 1, end: 7 } });
      server = { ...server, revision: 3, text: "Aμ\r\nZ", selection: { start: 5, end: 5 } };
    }
    return server;
  });
  controller.edit("AΩ😀Z"); controller.select({ start: 1, end: 7 }); controller.paste();
  controller.paste(); controller.edit("blocked"); controller.select({ start: 0, end: 1 }); await tick();
  assert.deepEqual(calls, ["text"]); assert.equal(controller.canPaste, false);
  typed.resolve(); await tick(); assert.deepEqual(calls, ["text", "paste"]);
  assert.equal(controller.getSnapshot().body, "Aμ\r\nZ");
  assert.deepEqual(controller.getSnapshot().restoredSelection, { start: 5, end: 5 });
});

test("unavailable Paste restores the captured selection while present empty text accepts the returned caret", async () =>
{
  for (const available of [false, true])
  {
    const info = { ...initial(), text: "AΩZ" };
    const controller = new NetlistEditorController(info, async () => ({ ...info, revision: 2, pasteAvailable: available,
      text: available ? "AZ" : info.text, modified: available, canUndo: available,
      selection: available ? { start: 1, end: 1 } : { start: 0, end: 0 } }));
    controller.select({ start: 1, end: 3 }); controller.paste(); await tick();
    assert.equal(controller.getSnapshot().body, available ? "AZ" : "AΩZ");
    assert.deepEqual(controller.getSnapshot().restoredSelection, available ? { start: 1, end: 1 } : { start: 1, end: 3 });
    assert.equal(controller.getSnapshot().info.canUndo, available);
    assert.equal(controller.canPaste, available);
  }
});

test("Paste read errors retain source and selection, cancel exit and permit a current-revision retry", async () =>
{
  for (const error of ["clipboard busy", "read failed", "read cancelled"])
  {
    const read = deferred(); let calls = 0; const info = { ...initial(), text: "AΩZ", modified: true, canUndo: true, fileName: "owned.cir" };
    const controller = new NetlistEditorController(info, async (action) =>
    {
      calls++; assert.equal(action.revision, info.revision);
      if (calls === 1) { await read.promise; throw new Error(error); }
      return { ...info, revision: 2, text: "AXZ", selection: { start: 2, end: 2 } };
    });
    controller.select({ start: 1, end: 3 }); controller.paste(); await tick(); controller.requestExit();
    read.resolve(); await tick();
    assert.equal(controller.getSnapshot().body, info.text);
    assert.equal(controller.getSnapshot().info.fileName, "owned.cir");
    assert.equal(controller.getSnapshot().info.modified, true);
    assert.equal(controller.getSnapshot().exitRequested, false);
    assert.deepEqual(controller.getSnapshot().restoredSelection, { start: 1, end: 3 });
    controller.paste(); await tick(); assert.equal(calls, 2);
    assert.equal(controller.getSnapshot().body, "AXZ"); assert.equal(controller.getSnapshot().error, "");
  }
});

test("Paste refuses read-only source, questions, Open continuations and closed controllers", async () =>
{
  for (const info of [{ ...initial(), readOnly: true }, { ...initial(), pendingAction: "new" },
    { ...initial(), pendingAction: "close" }, { ...initial(), pendingAction: "open" }, { ...initial(), openReady: true }])
  {
    let calls = 0;
    const controller = new NetlistEditorController(info, async () => { calls++; return info; });
    controller.select({ start: 0, end: 0 }); controller.paste();
    controller.command({ type: "paste", source: { text: info.text, generation: 1, selection: { start: 0, end: 0 } } }); await tick();
    assert.equal(calls, 0); assert.equal(controller.canPaste, false);
  }
  const controller = new NetlistEditorController(initial(), async () => null);
  controller.command({ type: "requestClose" }); await tick(); controller.paste();
  assert.equal(controller.canPaste, false); assert.equal(controller.getSnapshot().closed, true);
});

test("menu Paste follows idle availability while a direct gesture rechecks a stale or unknown snapshot", async () =>
{
  for (const pasteAvailable of [false, null])
  {
    const info = { ...initial(), pasteAvailable }; let calls = 0;
    const controller = new NetlistEditorController(info, async (action) =>
    {
      assert.equal(action.command.type, "paste"); calls++;
      return { ...info, revision: 2, pasteAvailable: true, text: "Xsource", modified: true, canUndo: true, selection: { start: 1, end: 1 } };
    });
    assert.equal(controller.canPaste, false); controller.paste(); await tick();
    assert.equal(calls, 1); assert.equal(controller.canPaste, true);
    assert.equal(controller.getSnapshot().body, "Xsource");
  }
});

test("Paste cannot replace unapplied local edits or infer a caret in pending text", async () =>
{
  for (const selected of [false, true])
  {
    const calls = [];
    const controller = new NetlistEditorController(initial(), async (action) => { calls.push(action.command.type); throw new Error("edit failed"); });
    controller.edit("retained local draft");
    if (selected) { controller.select({ start: 1, end: 3 }); }
    controller.paste(); await tick();
    assert.deepEqual(calls, ["text"]);
    assert.equal(controller.getSnapshot().body, "retained local draft");
    assert.equal(controller.getSnapshot().closed, false);
    if (selected) { assert.match(controller.getSnapshot().error, /could not be applied/); }
  }
});

test("a replacement generation invalidates captured Paste ranges even for identical text", async () =>
{
  const calls = []; let server = initial();
  const controller = new NetlistEditorController(server, async (action) =>
  {
    calls.push(action.command.type);
    server = { ...server, revision: server.revision + 1, generation: 2,
      ...(action.command.type === "paste" ? { text: "pasted", modified: true, canUndo: true, selection: { start: 6, end: 6 } } : {}) };
    return server;
  });
  controller.select({ start: 1, end: 3 }); const captured = controller.getSnapshot().selected;
  controller.command({ type: "new" }); await tick();
  controller.command({ type: "paste", source: captured }); await tick();
  assert.deepEqual(calls, ["new"]); assert.match(controller.getSnapshot().error, /selection is no longer current/);
  controller.select({ start: 0, end: 0 }); controller.paste(); await tick();
  assert.deepEqual(calls, ["new", "paste"]); assert.equal(controller.getSnapshot().body, "pasted");
});

test("exit waits for Paste, uses the accepted saved state and stops after read errors", async () =>
{
  for (const outcome of ["dirty", "clean", "unavailable", "error"])
  {
    const read = deferred(); const calls = []; let server = { ...initial(), modified: outcome !== "dirty" };
    const controller = new NetlistEditorController(server, async (action) =>
    {
      calls.push(action.command.type); assert.equal(action.revision, server.revision);
      if (action.command.type === "paste")
      {
        await read.promise;
        if (outcome === "error") { throw new Error("read failed"); }
        server = { ...server, revision: 2, pasteAvailable: outcome !== "unavailable",
          ...(outcome === "unavailable" ? {} : { text: "accepted", modified: outcome === "dirty", selection: { start: 8, end: 8 } }) };
      }
      else
      {
        if (!server.modified) { return null; }
        server = { ...server, revision: 3, pendingAction: "close" };
      }
      return server;
    });
    controller.select({ start: 0, end: 2 }); controller.paste(); await tick(); controller.requestExit();
    assert.deepEqual(calls, ["paste"]); read.resolve(); await tick();
    assert.deepEqual(calls, outcome === "error" ? ["paste"] : ["paste", "requestClose"]);
    assert.equal(controller.getSnapshot().closed, outcome === "clean");
    assert.equal(controller.getSnapshot().exitRequested, outcome !== "error");
    if (["dirty", "unavailable"].includes(outcome)) { assert.equal(controller.getSnapshot().info.pendingAction, "close"); }
  }
});

test("idle clipboard refresh merges only availability without changing revision, selection or editability", async () =>
{
  const info = { ...initial(), readOnly: true, modified: true, pasteAvailable: null }; const calls = []; let available = true;
  const controller = new NetlistEditorController(info, async (action) =>
  {
    calls.push(action); return { ...info, pasteAvailable: available, readOnly: false, modified: false, selection: { start: 5, end: 5 } };
  });
  controller.select({ start: 1, end: 3 }); const captured = controller.getSnapshot().selected;
  await controller.refreshClipboard();
  assert.deepEqual(calls, [{ type: "clipboardStatus", session: info.session, revision: info.revision }]);
  assert.equal(controller.getSnapshot().info.pasteAvailable, true);
  assert.equal(controller.getSnapshot().info.readOnly, true); assert.equal(controller.getSnapshot().info.modified, true);
  assert.equal(controller.getSnapshot().info.revision, info.revision); assert.equal(controller.getSnapshot().busy, false);
  assert.equal(controller.getSnapshot().selected, captured); assert.equal(controller.getSnapshot().restoredSelection, null);
  assert.equal(controller.canPaste, false);
  available = false; await controller.refreshClipboard(); assert.equal(controller.getSnapshot().info.pasteAvailable, false);
});

test("only one clipboard probe runs and late replies cannot replace newer edits or document generations", async () =>
{
  for (const command of ["text", "new"])
  {
    const probe = deferred(); const calls = []; let server = { ...initial(), pasteAvailable: null }; let probes = 0;
    const controller = new NetlistEditorController(server, async (action) =>
    {
      calls.push(action.type === "clipboardStatus" ? action.type : action.command.type);
      if (action.type === "clipboardStatus")
      {
        probes++; const captured = server;
        if (probes === 1) { await probe.promise; }
        return { ...captured, pasteAvailable: true };
      }
      server = { ...server, revision: 2, text: command === "text" ? action.command.text : server.text, generation: command === "new" ? 2 : 1 };
      return server;
    });
    const pending = controller.refreshClipboard(); await controller.refreshClipboard();
    assert.equal(probes, 1); assert.equal(controller.getSnapshot().busy, false);
    if (command === "text") { controller.edit("new source"); } else { controller.command({ type: "new" }); }
    await tick(); probe.resolve(); await pending;
    assert.equal(controller.getSnapshot().body, command === "text" ? "new source" : "source");
    assert.equal(controller.getSnapshot().info.revision, 2); assert.equal(controller.getSnapshot().info.pasteAvailable, null);
    await controller.refreshClipboard(); assert.equal(controller.getSnapshot().info.pasteAvailable, true);
    assert.deepEqual(calls, ["clipboardStatus", command, "clipboardStatus"]);
  }
});

test("clipboard probes wait while edits, questions, source operations or closure are unresolved", async () =>
{
  for (const info of [{ ...initial(), pendingAction: "new" }, { ...initial(), pendingAction: "close" },
    { ...initial(), pendingAction: "open" }, { ...initial(), openReady: true }])
  {
    let calls = 0;
    const controller = new NetlistEditorController(info, async () => { calls++; return info; });
    await controller.refreshClipboard(); assert.equal(calls, 0);
  }
  const edited = deferred(); const calls = [];
  const controller = new NetlistEditorController(initial(), async (action) =>
  {
    calls.push(action.type); await edited.promise; throw new Error("unapplied edit");
  });
  controller.edit("retain draft"); await tick(); await controller.refreshClipboard();
  edited.resolve(); await tick(); await controller.refreshClipboard();
  assert.deepEqual(calls, ["change"]);
  const closed = new NetlistEditorController(initial(), async () => null);
  closed.command({ type: "requestClose" }); await tick(); await closed.refreshClipboard();
  assert.equal(closed.getSnapshot().closed, true);
});

test("failed or foreign clipboard status replies cannot change source and a later probe can recover", async () =>
{
  for (const mismatch of ["error", "session", "revision", "generation", "text"])
  {
    const info = { ...initial(), pasteAvailable: null }; let calls = 0;
    const controller = new NetlistEditorController(info, async () =>
    {
      calls++;
      if (calls === 1)
      {
        if (mismatch === "error") { throw new Error("status unavailable"); }
        return { ...info, pasteAvailable: true, [mismatch]: mismatch === "session" || mismatch === "text" ? "foreign" : 99 };
      }
      return { ...info, pasteAvailable: true };
    });
    await controller.refreshClipboard();
    assert.equal(controller.getSnapshot().info.pasteAvailable, null);
    assert.equal(controller.getSnapshot().body, info.text); assert.equal(controller.getSnapshot().error, "");
    await controller.refreshClipboard(); assert.equal(controller.getSnapshot().info.pasteAvailable, true);
  }
});
