const assert = require("node:assert/strict");
const { test } = require("node:test");
const { NetlistEditorController } = require("../src/netlist-editor/controller.ts");
const { sourceSelection, textareaSelection, textareaText } = require("../src/netlist-editor/selection.ts");

function initial()
{
  return { session: "editor-1", revision: 1, text: "source", fileName: "noname.cir", modified: false, readOnly: false, canUndo: false, pasteAvailable: null,
    search: { open: false, replaceOpen: false, againEnabled: false, options: { query: "", direction: "forward", caseSensitive: false, wholeWord: false },
      replaceOptions: { query: "", replacement: "", caseSensitive: false, wholeWord: false }, replacementCount: null, outcome: null },
    selection: { start: 0, end: 0 }, selectionMode: "normal", pendingAction: null, openReady: false, generation: 1, fileOutcome: null, fileError: null };
}
function deferred()
{
  let resolve;
  const promise = new Promise((done) => { resolve = done; });
  return { promise, resolve };
}
const tick = () => new Promise(setImmediate);

test("Compile selects a continued terminal after mixed line endings and supplementary characters", async () =>
{
  const text = "Edited 😀\r\nV1 a 0 5\nR1 a 0 1k\r.noise V(a, ; Ω\r\n+ stale) V1\n.end";
  const info = { ...initial(), text };
  const start = Buffer.byteLength(text.slice(0, text.indexOf("stale")));
  const controller = new NetlistEditorController(info, async ({ command }) =>
  {
    assert.deepEqual(command, { type: "compile", text, generation: info.generation });
    return { ...info, revision: info.revision + 1, selection: { start, end: start + 5 },
      compilation: { success: false, message: "Line 5 — Unknown noise terminal stale." } };
  });
  controller.compile();
  await tick();
  const state = controller.getSnapshot();
  const range = textareaSelection(state.body, state.restoredSelection);
  assert.equal(textareaText(state.body).slice(range.start, range.end), "stale");
  assert.equal(state.body, text);
  assert.equal(state.error, "Line 5 — Unknown noise terminal stale.");
  assert.deepEqual(state.selected.selection, { start, end: start + 5 });
});

test("Set Parameters restores the original comment after inserting a transient step before it", async () =>
{
  const text = "RC 😀\nV1 in 0 1\nR1 in 0 1k\r\n.TRAN 1u 20u; Ω step\n+ UIC\n.end";
  const comment = "; Ω step";
  const start = textareaText(text).indexOf(comment);
  const selection = sourceSelection(text, { start, end: start + comment.length });
  const edited = text.replace("20u;", "20u 0 1e-7;");
  const offset = Buffer.byteLength(edited.slice(0, edited.indexOf(comment)));
  const info = { ...initial(), text };
  const controller = new NetlistEditorController(info, async (action) =>
  {
    if (action.type === "change")
    {
      assert.deepEqual(action.command, { type: "beginParameters", source: { text, generation: info.generation, selection } });
      return { ...info, revision: 2, parameters: { session: "parameters", rows: Array(45).fill({}) } };
    }
    assert.equal(action.type, "finishParameters");
    assert.equal(action.revision, 2);
    return { ...info, revision: 3, text: edited, canUndo: true, modified: true,
      selection: { start: offset, end: offset + Buffer.byteLength(comment) } };
  });
  controller.select(selection);
  controller.openParameters();
  await tick();
  const values = Array(45).fill("0");
  values[22] = "100n";
  await controller.finishParameters("parameters", { type: "accept", values, description: "", restoreDefaults: false });
  const state = controller.getSnapshot();
  const range = textareaSelection(state.body, state.restoredSelection);
  assert.equal(textareaText(state.body).slice(range.start, range.end), comment);
  assert.equal(state.selected.text, edited);
  assert.equal(state.info.canUndo, true);
});

test("netlist edits stay ordered and an older acknowledgement does not replace newer typing", async () =>
{
  const first = deferred(); const second = deferred(); const calls = []; let server = initial();
  const controller = new NetlistEditorController(server, async (action) =>
  {
    calls.push(action);
    await (calls.length === 1 ? first.promise : second.promise);
    assert.equal(action.revision, server.revision);
    server = { ...server, revision: server.revision + 1, text: action.command.text, modified: true };
    return server;
  });
  controller.edit("first Ω"); controller.edit("second Ω\nline");
  await tick(); assert.equal(calls.length, 1);
  first.resolve(); await tick();
  assert.equal(calls.length, 2);
  assert.equal(controller.getSnapshot().info.text, "first Ω");
  assert.equal(controller.getSnapshot().body, "second Ω\nline");
  const drained = controller.suspend(); controller.edit("blocked during reopen");
  second.resolve(); await drained;
  assert.equal(controller.getSnapshot().body, "second Ω\nline");
  assert.equal(controller.getSnapshot().info.text, "second Ω\nline");
  assert.equal(controller.getSnapshot().busy, true);
  controller.resume(); assert.equal(controller.getSnapshot().busy, false);
});

test("a close request follows acknowledged edits and prevents further typing", async () =>
{
  const calls = []; let server = initial();
  const controller = new NetlistEditorController(server, async (action) =>
  {
    calls.push(action.command.type); assert.equal(action.revision, server.revision);
    server = { ...server, revision: server.revision + 1, ...(action.command.type === "text"
      ? { text: action.command.text, modified: true } : { pendingAction: "close" }) };
    return server;
  });
  controller.edit("retained draft"); controller.command({ type: "requestClose" }); controller.edit("blocked");
  await tick();
  assert.deepEqual(calls, ["text", "requestClose"]);
  assert.equal(controller.getSnapshot().body, "retained draft");
  assert.equal(controller.getSnapshot().info.pendingAction, "close");
  controller.edit("still blocked"); await tick(); assert.equal(calls.length, 2);
});

test("failed edits remain visible and cannot be discarded by a later close acknowledgement", async () =>
{
  let calls = 0; let server = initial();
  const controller = new NetlistEditorController(server, async (action) =>
  {
    calls++;
    if (calls === 1) { throw new Error("injected edit failure"); }
    server = { ...server, revision: server.revision + 1, text: action.command.text, modified: true };
    return server;
  });
  controller.edit("keep this draft"); controller.requestExit(); await tick();
  assert.equal(calls, 1); assert.equal(controller.getSnapshot().closed, false);
  assert.equal(controller.getSnapshot().exitRequested, false);
  assert.equal(controller.getSnapshot().body, "keep this draft");
  assert.match(controller.getSnapshot().error, /could not be applied/);
  await assert.rejects(controller.suspend(), /could not be applied/);
  assert.equal(controller.getSnapshot().busy, false);
  controller.edit("keep this draft"); await controller.suspend();
  assert.equal(controller.getSnapshot().info.text, "keep this draft");
});

test("closed editor controllers cannot send late edits or reopen requests", async () =>
{
  let calls = 0;
  const controller = new NetlistEditorController(initial(), async () => { calls++; return null; });
  controller.command({ type: "requestClose" }); await tick();
  assert.equal(controller.getSnapshot().closed, true);
  controller.edit("late"); controller.command({ type: "cancelQuestion" });
  await assert.rejects(controller.suspend(), /Finish the current/);
  assert.equal(calls, 1);
});

test("application exit drains pending typing and Cancel clears the exit intent", async () =>
{
  let server = initial(); const calls = [];
  const controller = new NetlistEditorController(server, async (action) =>
  {
    calls.push(action.command.type);
    server = { ...server, revision: server.revision + 1, ...(action.command.type === "text"
      ? { text: action.command.text, modified: true } : { pendingAction: action.command.type === "requestClose" ? "close" : null }) };
    return server;
  });
  controller.edit("unsaved at exit"); controller.requestExit(); await tick();
  assert.deepEqual(calls, ["text", "requestClose"]);
  assert.equal(controller.getSnapshot().info.text, "unsaved at exit");
  assert.equal(controller.getSnapshot().exitRequested, true);
  controller.requestExit(); await tick(); assert.equal(calls.length, 2);
  controller.command({ type: "cancelQuestion" }); await tick();
  assert.equal(controller.getSnapshot().exitRequested, false);
  assert.equal(controller.getSnapshot().body, "unsaved at exit");
});

test("Save and Save As capture acknowledged edits and defer application exit until the write finishes", async () =>
{
  for (const fileCommand of ["saveAs", "save"])
  {
    const saved = deferred(); let server = initial(); const calls = [];
    const controller = new NetlistEditorController(server, async (action) =>
    {
      calls.push(action.command.type); assert.equal(action.revision, server.revision);
      if (action.command.type === "requestClose") { return null; }
      if (action.command.type === fileCommand)
      {
        assert.equal(server.text, "latest Ω");
        await saved.promise;
        server = { ...server, revision: server.revision + 1, modified: false, fileName: "chosen.cir", fileOutcome: "saved" };
      }
      else { server = { ...server, revision: server.revision + 1, text: action.command.text, modified: true }; }
      return server;
    });
    controller.edit("latest Ω"); controller.command({ type: fileCommand }); await tick();
    controller.edit("blocked during picker"); controller.requestExit();
    assert.deepEqual(calls, ["text", fileCommand]);
    saved.resolve(); await tick();
    assert.deepEqual(calls, ["text", fileCommand, "requestClose"]);
    assert.equal(controller.getSnapshot().closed, true);
    assert.equal(controller.getSnapshot().exitRequested, true);
  }
});

test("Save and Save As cancellation and failure keep text, release busy state and cancel deferred exit", async () =>
{
  for (const fileCommand of ["saveAs", "save"])
  {
    for (const outcome of ["cancelled", "failure"])
    {
      const selected = deferred(); let server = { ...initial(), text: "keep draft", modified: true }; const calls = [];
      const controller = new NetlistEditorController(server, async (action) =>
      {
        calls.push(action.command.type); await selected.promise;
        if (outcome === "failure") { throw new Error("injected write failure"); }
        return { ...server, revision: server.revision + 1, fileOutcome: "cancelled" };
      });
      controller.command({ type: fileCommand }); await tick(); controller.requestExit();
      selected.resolve(); await tick();
      assert.deepEqual(calls, [fileCommand]);
      assert.equal(controller.getSnapshot().exitRequested, false);
      assert.equal(controller.getSnapshot().busy, false);
      assert.equal(controller.getSnapshot().closed, false);
      assert.equal(controller.getSnapshot().body, "keep draft");
      assert.equal(controller.getSnapshot().info.fileName, "noname.cir");
    }
  }
});

test("Save in the close question closes only saved current text and preserves cancel or later edits", async () =>
{
  for (const outcome of ["saved", "cancelled", "later"])
  {
    let server = { ...initial(), modified: true }; const calls = [];
    const controller = new NetlistEditorController(server, async (action) =>
    {
      calls.push(action.command.type);
      if (action.command.type === "requestClose")
      {
        server = { ...server, revision: server.revision + 1, pendingAction: "close" };
        return server;
      }
      if (outcome === "saved") { return null; }
      return { ...server, revision: server.revision + 1, fileOutcome: outcome === "later" ? "saved" : "cancelled",
        text: outcome === "later" ? "later text" : server.text };
    });
    controller.requestExit(); await tick(); controller.command({ type: "save" }); await tick();
    assert.deepEqual(calls, ["requestClose", "save"]);
    assert.equal(controller.getSnapshot().closed, outcome === "saved");
    assert.equal(controller.getSnapshot().exitRequested, outcome !== "cancelled");
    if (outcome !== "saved") { assert.equal(controller.getSnapshot().info.pendingAction, "close"); }
    if (outcome === "later") { assert.equal(controller.getSnapshot().body, "later text"); }
  }
});

test("New follows pending typing and its Cancel or Discard decision keeps the correct document generation", async () =>
{
  for (const discard of [false, true])
  {
    const calls = []; const source = initial();
    const replies = [
      { ...source, revision: 2, text: "typed Ω", modified: true },
      { ...source, revision: 3, text: "typed Ω", modified: true, pendingAction: "new" },
      { ...source, revision: 4, text: discard ? "" : "typed Ω", modified: !discard, generation: discard ? 2 : 1 },
    ];
    const controller = new NetlistEditorController(source, async (action) =>
    {
      assert.equal(action.revision, calls.length + 1);
      calls.push(action.command.type);
      return replies[calls.length - 1];
    });
    controller.edit("typed Ω"); controller.command({ type: "new" }); controller.edit("blocked"); await tick();
    assert.deepEqual(calls, ["text", "new"]);
    assert.equal(controller.getSnapshot().info.pendingAction, "new");
    assert.equal(controller.getSnapshot().body, "typed Ω");
    controller.edit("blocked by question");
    controller.command({ type: discard ? "discardQuestion" : "cancelQuestion" }); await tick();
    assert.equal(controller.getSnapshot().closed, false);
    assert.equal(controller.getSnapshot().body, discard ? "" : "typed Ω");
    assert.equal(controller.getSnapshot().info.generation, discard ? 2 : 1);
    assert.equal(calls.length, 3);
  }
});

test("New never reaches the host when a prior edit is still unapplied", async () =>
{
  const calls = [];
  const controller = new NetlistEditorController(initial(), async (action) =>
  {
    calls.push(action.command.type); throw new Error("injected edit failure");
  });
  controller.edit("keep this unsent draft"); controller.command({ type: "new" }); await tick();
  assert.deepEqual(calls, ["text"]);
  assert.equal(controller.getSnapshot().body, "keep this unsent draft");
  assert.equal(controller.getSnapshot().info.generation, 1);
  assert.equal(controller.getSnapshot().closed, false);
  assert.match(controller.getSnapshot().error, /could not be applied/);
});

test("an exit during New replaces its pending question without discarding or resetting source", async () =>
{
  const opened = deferred(); const calls = []; let server = { ...initial(), modified: true };
  const controller = new NetlistEditorController(server, async (action) =>
  {
    calls.push(action.command.type);
    if (action.command.type === "new") { await opened.promise; }
    server = { ...server, revision: server.revision + 1, pendingAction: action.command.type === "new" ? "new"
      : action.command.type === "requestClose" ? "close" : null };
    return server;
  });
  controller.command({ type: "new" }); await tick(); controller.requestExit();
  opened.resolve(); await tick();
  assert.deepEqual(calls, ["new", "requestClose"]);
  assert.equal(controller.getSnapshot().info.pendingAction, "close");
  assert.equal(controller.getSnapshot().body, "source");
  assert.equal(controller.getSnapshot().info.generation, 1);
  controller.command({ type: "cancelQuestion" }); await tick();
  assert.equal(controller.getSnapshot().exitRequested, false);
  assert.equal(controller.getSnapshot().info.pendingAction, null);
});

test("Save before New resets only saved source and preserves cancellation, failure or later edits", async () =>
{
  for (const exit of [false, true])
  {
    for (const outcome of ["success", "cancelled", "error", "later"])
    {
      const saved = deferred(); const calls = []; let server = { ...initial(), modified: true };
      const controller = new NetlistEditorController(server, async (action) =>
      {
        calls.push(action.command.type);
        if (action.command.type === "new") { server = { ...server, revision: server.revision + 1, pendingAction: "new" }; }
        else if (action.command.type === "save")
        {
          await saved.promise;
          if (outcome === "error") { throw new Error("injected write failure"); }
          server = outcome === "success" ? { ...server, revision: server.revision + 1, text: "", modified: false, pendingAction: null, generation: 2, fileOutcome: null }
            : { ...server, revision: server.revision + 1, fileOutcome: outcome === "cancelled" ? "cancelled" : "saved", text: outcome === "later" ? "later source" : "source" };
        }
        else if (action.command.type === "requestClose")
        {
          if (!server.modified) { return null; }
          server = { ...server, revision: server.revision + 1, pendingAction: "close" };
        }
        return server;
      });
      controller.command({ type: "new" }); await tick(); controller.command({ type: "save" }); await tick();
      if (exit) { controller.requestExit(); }
      saved.resolve(); await tick();
      const state = controller.getSnapshot();
      assert.equal(state.closed, exit && outcome === "success");
      assert.equal(state.body, outcome === "success" ? "" : outcome === "later" ? "later source" : "source");
      assert.equal(state.info.generation, outcome === "success" ? 2 : 1);
      assert.equal(state.exitRequested, exit && !["cancelled", "error"].includes(outcome));
      if (outcome !== "success") { assert.equal(state.info.pendingAction, exit && outcome === "later" ? "close" : "new"); }
      assert.deepEqual(calls, exit && ["success", "later"].includes(outcome) ? ["new", "save", "requestClose"] : ["new", "save"]);
    }
  }
});

test("an explicit exit can retry after a file error without losing confirmed source", async () =>
{
  const calls = []; const server = { ...initial(), modified: true };
  const controller = new NetlistEditorController(server, async (action) =>
  {
    calls.push(action.command.type);
    if (action.command.type === "save") { throw new Error("injected file error"); }
    return { ...server, revision: server.revision + 1, pendingAction: "close" };
  });
  controller.command({ type: "save" }); await tick();
  assert.match(controller.getSnapshot().error, /injected file error/);
  controller.requestExit(); await tick();
  assert.deepEqual(calls, ["save", "requestClose"]);
  assert.equal(controller.getSnapshot().info.pendingAction, "close");
  assert.equal(controller.getSnapshot().body, "source");
  assert.equal(controller.getSnapshot().closed, false);
});

test("Open follows queued typing and Cancel never starts file selection", async () =>
{
  const calls = []; let server = initial();
  const controller = new NetlistEditorController(server, async (action) =>
  {
    assert.equal(action.revision, server.revision);
    calls.push(action.command.type);
    server = { ...server, revision: server.revision + 1,
      ...(action.command.type === "text" ? { text: action.command.text, modified: true }
        : { pendingAction: action.command.type === "openFile" ? "open" : null }) };
    return server;
  });
  controller.edit("latest Ω draft"); controller.command({ type: "openFile" }); await tick();
  assert.deepEqual(calls, ["text", "openFile"]);
  assert.equal(controller.getSnapshot().info.pendingAction, "open");
  controller.command({ type: "cancelQuestion" }); await tick();
  assert.deepEqual(calls, ["text", "openFile", "cancelQuestion"]);
  assert.equal(controller.getSnapshot().body, "latest Ω draft");
  assert.equal(controller.getSnapshot().info.generation, 1);
  assert.equal(controller.getSnapshot().busy, false);
});

test("Open Save or Discard is acknowledged before the read; cancel and failure keep coherent revisions", async () =>
{
  for (const decision of ["save", "discardQuestion"])
  {
    for (const outcome of ["opened", "cancelled", "failed"])
    {
      const selected = deferred(); const calls = [];
      let server = { ...initial(), modified: true, pendingAction: "open" };
      const controller = new NetlistEditorController(server, async (action) =>
      {
        assert.equal(action.revision, server.revision); calls.push(action.command.type);
        if (action.command.type === decision)
        {
          server = { ...server, revision: server.revision + 1, pendingAction: null, openReady: true,
            modified: decision !== "save", fileName: decision === "save" ? "saved.cir" : "noname.cir" };
        }
        else if (action.command.type === "readOpen")
        {
          assert.equal(controller.getSnapshot().info.revision, server.revision);
          assert.equal(controller.getSnapshot().body, "source");
          await selected.promise;
          server = { ...server, revision: server.revision + 1, openReady: false, fileOutcome: outcome,
            fileError: outcome === "failed" ? "cannot read selected source" : null,
            ...(outcome === "opened" ? { text: "loaded Ω", fileName: "loaded.cir", generation: 2, modified: false } : {}) };
        }
        else { server = { ...server, revision: server.revision + 1, text: action.command.text, modified: true, fileError: null, fileOutcome: null }; }
        return server;
      });
      controller.command({ type: decision }); await tick();
      assert.deepEqual(calls, [decision, "readOpen"]);
      assert.equal(controller.getSnapshot().busy, true);
      controller.edit("blocked while reading");
      selected.resolve(); await tick();
      assert.equal(controller.getSnapshot().body, outcome === "opened" ? "loaded Ω" : "source");
      assert.equal(controller.getSnapshot().info.generation, outcome === "opened" ? 2 : 1);
      assert.equal(controller.getSnapshot().info.modified, outcome !== "opened" && decision !== "save");
      assert.equal(Boolean(controller.getSnapshot().error), outcome === "failed");
      assert.equal(controller.getSnapshot().busy, false);
      controller.edit("next edit"); await tick();
      assert.deepEqual(calls, [decision, "readOpen", "text"]);
      assert.equal(controller.getSnapshot().info.text, "next edit");
    }
  }
});

test("Open does not start a read after a cancelled or failed Save or unapplied local edit", async () =>
{
  for (const failure of ["cancelled", "saveError", "editError"])
  {
    const calls = []; const source = { ...initial(), modified: true, pendingAction: failure === "editError" ? null : "open" };
    const controller = new NetlistEditorController(source, async (action) =>
    {
      calls.push(action.command.type);
      if (failure !== "cancelled") { throw new Error("injected failure"); }
      return { ...source, revision: source.revision + 1, fileOutcome: "cancelled" };
    });
    if (failure === "editError") { controller.edit("unapplied draft"); controller.command({ type: "openFile" }); }
    else { controller.command({ type: "save" }); }
    await tick();
    assert.deepEqual(calls, [failure === "editError" ? "text" : "save"]);
    assert.equal(controller.getSnapshot().body, failure === "editError" ? "unapplied draft" : "source");
    assert.equal(controller.getSnapshot().info.generation, 1);
    assert.equal(controller.getSnapshot().busy, false);
  }
});

test("exit while selecting or reading waits, then closes only a successful load", async () =>
{
  for (const outcome of ["opened", "cancelled", "failed"])
  {
    const selected = deferred(); const calls = []; let server = initial();
    const controller = new NetlistEditorController(server, async (action) =>
    {
      assert.equal(action.revision, server.revision); calls.push(action.command.type);
      if (action.command.type === "requestClose") { return null; }
      if (action.command.type === "openFile") { server = { ...server, revision: server.revision + 1, openReady: true }; }
      else
      {
        await selected.promise;
        server = { ...server, revision: server.revision + 1, openReady: false, fileOutcome: outcome,
          fileError: outcome === "failed" ? "read error" : null, ...(outcome === "opened" ? { text: "loaded", generation: 2 } : {}) };
      }
      return server;
    });
    controller.command({ type: "openFile" }); await tick(); controller.requestExit();
    assert.deepEqual(calls, ["openFile", "readOpen"]);
    selected.resolve(); await tick();
    assert.equal(controller.getSnapshot().closed, outcome === "opened");
    assert.equal(controller.getSnapshot().exitRequested, outcome === "opened");
    assert.deepEqual(calls, outcome === "opened" ? ["openFile", "readOpen", "requestClose"] : ["openFile", "readOpen"]);
  }
});

test("exit requested before the Open continuation takes precedence over file selection", async () =>
{
  const acknowledged = deferred(); const calls = []; let server = { ...initial(), modified: true, pendingAction: "open" };
  const controller = new NetlistEditorController(server, async (action) =>
  {
    assert.equal(action.revision, server.revision); calls.push(action.command.type);
    if (action.command.type === "save")
    {
      await acknowledged.promise;
      server = { ...server, revision: server.revision + 1, pendingAction: null, openReady: true, modified: false };
      return server;
    }
    return null;
  });
  controller.command({ type: "save" }); await tick(); controller.requestExit();
  acknowledged.resolve(); await tick();
  assert.deepEqual(calls, ["save", "requestClose"]);
  assert.equal(controller.getSnapshot().closed, true);
});

test("Undo drains queued typing, captures its pre-edit selection and restores the acknowledged selection", async () =>
{
  const typed = deferred(); const calls = []; let server = { ...initial(), text: "AΩ😀Z" };
  const controller = new NetlistEditorController(server, async (action) =>
  {
    assert.equal(action.revision, server.revision); calls.push(action.command);
    if (action.command.type === "text")
    {
      await typed.promise;
      server = { ...server, revision: server.revision + 1, text: action.command.text, modified: true, canUndo: true };
    }
    else { server = { ...server, revision: server.revision + 1, text: "AΩ😀Z", selection: { start: 3, end: 7 }, modified: false, canUndo: false }; }
    return server;
  });
  controller.edit("AΩxZ", { start: 3, end: 7 }); controller.command({ type: "undo" });
  controller.edit("blocked during Undo"); await tick();
  assert.deepEqual(calls, [{ type: "text", text: "AΩxZ", selection: { start: 3, end: 7 } }]);
  typed.resolve(); await tick();
  assert.equal(calls[1].type, "undo");
  assert.equal(controller.getSnapshot().body, "AΩ😀Z");
  assert.deepEqual(controller.getSnapshot().restoredSelection, { start: 3, end: 7 });
  assert.equal(controller.getSnapshot().info.modified, false);
  assert.equal(controller.getSnapshot().info.canUndo, false);
  assert.equal(controller.getSnapshot().busy, false);
  controller.edit("next edit");
  assert.equal(controller.getSnapshot().restoredSelection, null);
  await tick();
});

test("Undo cannot discard unapplied local text after a failed edit", async () =>
{
  const calls = [];
  const controller = new NetlistEditorController(initial(), async (action) =>
  {
    calls.push(action.command.type); throw new Error("edit failed");
  });
  controller.edit("retain local draft", { start: 1, end: 3 }); controller.command({ type: "undo" }); await tick();
  assert.deepEqual(calls, ["text"]);
  assert.equal(controller.getSnapshot().body, "retain local draft");
  assert.equal(controller.getSnapshot().restoredSelection, null);
  assert.match(controller.getSnapshot().error, /could not be applied/);
  assert.equal(controller.getSnapshot().busy, false);
});

test("Undo is refused for empty history, pending questions, Open continuations and an active command", async () =>
{
  const source = { ...initial(), modified: true, canUndo: true };
  for (const info of [{ ...source, canUndo: false }, { ...source, pendingAction: "new" },
    { ...source, pendingAction: "close" }, { ...source, pendingAction: "open" }, { ...source, openReady: true }])
  {
    let calls = 0;
    const controller = new NetlistEditorController(info, async () => { calls++; return source; });
    controller.command({ type: "undo" }); await tick();
    assert.equal(calls, 0); assert.equal(controller.getSnapshot().busy, false);
  }
  const undone = deferred(); let calls = 0;
  const controller = new NetlistEditorController(source, async () => { calls++; await undone.promise; return { ...source, canUndo: false }; });
  controller.command({ type: "undo" }); controller.command({ type: "undo" }); await tick();
  assert.equal(calls, 1);
  undone.resolve(); await tick(); assert.equal(controller.getSnapshot().busy, false);
});

test("a failed Undo preserves confirmed source and can be retried without a stale revision", async () =>
{
  const source = { ...initial(), text: "draft", modified: true, canUndo: true }; let calls = 0;
  const controller = new NetlistEditorController(source, async (action) =>
  {
    calls++; assert.equal(action.revision, source.revision);
    if (calls === 1) { throw new Error("injected Undo failure"); }
    return { ...source, revision: source.revision + 1, text: "source", modified: false, canUndo: false, selection: { start: 2, end: 4 } };
  });
  controller.command({ type: "undo" }); await tick();
  assert.equal(controller.getSnapshot().body, "draft");
  assert.equal(controller.getSnapshot().restoredSelection, null);
  assert.match(controller.getSnapshot().error, /Undo failure/);
  controller.command({ type: "undo" }); await tick();
  assert.equal(controller.getSnapshot().body, "source");
  assert.deepEqual(controller.getSnapshot().restoredSelection, { start: 2, end: 4 });
  assert.equal(controller.getSnapshot().error, "");
});

test("exit waits for Undo and then closes or asks according to its restored saved state", async () =>
{
  for (const outcome of ["clean", "dirty", "error"])
  {
    const undone = deferred(); const calls = []; let server = { ...initial(), text: "draft", modified: true, canUndo: true };
    const controller = new NetlistEditorController(server, async (action) =>
    {
      assert.equal(action.revision, server.revision); calls.push(action.command.type);
      if (action.command.type === "undo")
      {
        await undone.promise;
        if (outcome === "error") { throw new Error("Undo failed"); }
        server = { ...server, revision: server.revision + 1, text: "restored", modified: outcome === "dirty", selection: { start: 0, end: 2 } };
      }
      else
      {
        if (!server.modified) { return null; }
        server = { ...server, revision: server.revision + 1, pendingAction: "close" };
      }
      return server;
    });
    controller.command({ type: "undo" }); await tick(); controller.requestExit();
    assert.deepEqual(calls, ["undo"]);
    undone.resolve(); await tick();
    assert.deepEqual(calls, outcome === "error" ? ["undo"] : ["undo", "requestClose"]);
    assert.equal(controller.getSnapshot().closed, outcome === "clean");
    assert.equal(controller.getSnapshot().exitRequested, outcome !== "error");
    if (outcome === "dirty") { assert.equal(controller.getSnapshot().info.pendingAction, "close"); }
  }
});

test("New clears restored selections and prevents Undo from using a previous document history", async () =>
{
  const calls = []; let server = { ...initial(), canUndo: true };
  const controller = new NetlistEditorController(server, async (action) =>
  {
    calls.push(action.command.type);
    server = action.command.type === "undo" ? { ...server, revision: server.revision + 1, selection: { start: 1, end: 3 } }
      : { ...initial(), revision: server.revision + 1, text: "", generation: 2 };
    return server;
  });
  controller.command({ type: "undo" }); await tick();
  assert.deepEqual(controller.getSnapshot().restoredSelection, { start: 1, end: 3 });
  controller.command({ type: "new" });
  assert.equal(controller.getSnapshot().restoredSelection, null);
  await tick(); controller.command({ type: "undo" }); await tick();
  assert.deepEqual(calls, ["undo", "new"]);
  assert.equal(controller.getSnapshot().body, "");
  assert.equal(controller.getSnapshot().info.generation, 2);
});

test("Undo still drains edits that returned to the original text before either acknowledgement", async () =>
{
  const typed = deferred(); const calls = []; let server = initial();
  const controller = new NetlistEditorController(server, async (action) =>
  {
    assert.equal(action.revision, server.revision); calls.push(action.command.type);
    if (action.command.type === "text")
    {
      await typed.promise;
      server = { ...server, revision: server.revision + 1, text: action.command.text, canUndo: true };
    }
    else { server = { ...server, revision: server.revision + 1, text: "intermediate", modified: true, canUndo: true }; }
    return server;
  });
  controller.edit("intermediate"); controller.edit("source"); controller.command({ type: "undo" });
  await tick(); typed.resolve(); await tick();
  assert.deepEqual(calls, ["text", "text", "undo"]);
  assert.equal(controller.getSnapshot().body, "intermediate");
});

test("suspending a reopened editor clears a previous Undo caret request before resume", async () =>
{
  const source = { ...initial(), canUndo: true };
  const controller = new NetlistEditorController(source, async () =>
    ({ ...source, revision: source.revision + 1, selection: { start: 1, end: 3 } }));
  controller.command({ type: "undo" }); await tick();
  assert.deepEqual(controller.getSnapshot().restoredSelection, { start: 1, end: 3 });
  await controller.suspend();
  assert.equal(controller.getSnapshot().restoredSelection, null);
  controller.resume();
  assert.equal(controller.getSnapshot().restoredSelection, null);
  assert.equal(controller.getSnapshot().body, "source");
});

test("Cut captures the selected source after pending edits and restores the accepted caret", async () =>
{
  const typed = deferred(); const calls = []; let server = initial();
  const controller = new NetlistEditorController(server, async (action) =>
  {
    calls.push(action.command); assert.equal(action.revision, server.revision);
    if (action.command.type === "text")
    {
      await typed.promise;
      server = { ...server, revision: server.revision + 1, text: action.command.text, modified: true, canUndo: true };
    }
    else
    {
      assert.deepEqual(action.command.source, { text: "AΩ😀\r\nZ", generation: 1, selection: { start: 3, end: 9 } });
      server = { ...server, revision: server.revision + 1, text: "AΩZ", selection: { start: 3, end: 3 } };
    }
    return server;
  });
  controller.edit("AΩ😀\r\nZ"); controller.select({ start: 3, end: 9 });
  assert.equal(controller.canCut, true);
  controller.cut(); controller.cut(); controller.edit("blocked"); controller.select({ start: 0, end: 1 }); await tick();
  assert.deepEqual(calls.map((command) => command.type), ["text"]);
  assert.equal(controller.canCut, false);
  typed.resolve(); await tick();
  assert.deepEqual(calls.map((command) => command.type), ["text", "cut"]);
  assert.equal(controller.getSnapshot().body, "AΩZ");
  assert.deepEqual(controller.getSnapshot().restoredSelection, { start: 3, end: 3 });
  assert.equal(controller.getSnapshot().selected.text, "AΩZ");
  assert.equal(controller.canCut, false);
  assert.equal(controller.getSnapshot().busy, false);
});

test("Cut clipboard errors keep source and selection, cancel deferred exit and permit a current-revision retry", async () =>
{
  for (const error of ["clipboard failed", "clipboard unavailable", "clipboard cancelled"])
  {
    const written = deferred(); const source = { ...initial(), text: "selected source", fileName: "owned.cir" }; let calls = 0;
    const controller = new NetlistEditorController(source, async (action) =>
    {
      calls++; assert.equal(action.revision, source.revision);
      if (calls === 1) { await written.promise; throw new Error(error); }
      return { ...source, revision: source.revision + 1, text: "source", modified: true, canUndo: true, selection: { start: 0, end: 0 } };
    });
    controller.select({ start: 0, end: 9 }); controller.cut(); await tick(); controller.requestExit();
    written.resolve(); await tick();
    assert.equal(controller.getSnapshot().body, source.text);
    assert.deepEqual(controller.getSnapshot().restoredSelection, { start: 0, end: 9 });
    assert.equal(controller.getSnapshot().info.fileName, source.fileName);
    assert.equal(controller.getSnapshot().info.modified, false);
    assert.equal(controller.getSnapshot().exitRequested, false);
    assert.equal(controller.canCut, true);
    controller.cut(); await tick();
    assert.equal(calls, 2); assert.equal(controller.getSnapshot().body, "source");
    assert.equal(controller.getSnapshot().error, "");
  }
});

test("Cut refuses empty or read-only ranges, pending questions and Open continuations without clipboard RPCs", async () =>
{
  for (const info of [initial(), { ...initial(), readOnly: true }, { ...initial(), pendingAction: "new" },
    { ...initial(), pendingAction: "close" }, { ...initial(), pendingAction: "open" }, { ...initial(), openReady: true }])
  {
    let calls = 0;
    const controller = new NetlistEditorController(info, async () => { calls++; return info; });
    controller.select({ start: 1, end: 1 });
    assert.equal(controller.canCut, false); controller.cut();
    if (info.readOnly || info.pendingAction || info.openReady)
    {
      controller.select({ start: 0, end: 2 }); controller.cut();
      controller.command({ type: "cut", source: { text: info.text, generation: info.generation, selection: { start: 0, end: 2 } } });
    }
    await tick(); assert.equal(calls, 0); assert.equal(controller.getSnapshot().busy, false);
    if (info.readOnly) { controller.edit("blocked read-only edit"); assert.equal(controller.getSnapshot().body, info.text); }
  }
});

test("Cut cannot discard unapplied local source after an edit failure", async () =>
{
  const calls = [];
  const controller = new NetlistEditorController(initial(), async (action) => { calls.push(action.command.type); throw new Error("edit failed"); });
  controller.edit("retained draft"); controller.select({ start: 0, end: 8 }); controller.cut(); await tick();
  assert.deepEqual(calls, ["text"]);
  assert.equal(controller.getSnapshot().body, "retained draft");
  assert.match(controller.getSnapshot().error, /could not be applied/);
  assert.equal(controller.getSnapshot().closed, false);
});

test("Cut captures a selection by value and typing invalidates its previous range", async () =>
{
  const calls = []; let server = initial();
  const controller = new NetlistEditorController(server, async (action) =>
  {
    calls.push(action.command.type);
    server = { ...server, revision: server.revision + 1, text: action.command.text };
    return server;
  });
  const range = { start: 0, end: 2 };
  controller.select(range); range.end = 6;
  assert.equal(controller.getSnapshot().selected.selection.end, 2);
  controller.edit("changed source"); assert.equal(controller.canCut, false);
  controller.cut(); await tick(); assert.deepEqual(calls, ["text"]);
});

test("document replacement invalidates a Cut selection even when the replacement text is identical", async () =>
{
  const calls = []; const info = initial();
  const controller = new NetlistEditorController(info, async (action) =>
  {
    calls.push(action.command.type); return { ...info, revision: 2, generation: 2 };
  });
  controller.select({ start: 0, end: 2 }); const captured = controller.getSnapshot().selected;
  controller.command({ type: "new" }); await tick();
  assert.equal(controller.getSnapshot().selected, null); assert.equal(controller.canCut, false);
  controller.cut(); controller.command({ type: "cut", source: captured }); await tick();
  assert.deepEqual(calls, ["new"]);
  assert.match(controller.getSnapshot().error, /selection is no longer current/);
  assert.equal(controller.getSnapshot().body, info.text);
});

test("exit waits for Cut then uses its accepted saved state while clipboard errors cancel the exit", async () =>
{
  for (const outcome of ["dirty", "clean", "error"])
  {
    const copied = deferred(); const calls = []; let server = initial();
    const controller = new NetlistEditorController(server, async (action) =>
    {
      calls.push(action.command.type); assert.equal(action.revision, server.revision);
      if (action.command.type === "cut")
      {
        await copied.promise;
        if (outcome === "error") { throw new Error("clipboard failed"); }
        server = { ...server, revision: server.revision + 1, text: "restored", modified: outcome === "dirty", canUndo: true, selection: { start: 0, end: 0 } };
      }
      else
      {
        if (!server.modified) { return null; }
        server = { ...server, revision: server.revision + 1, pendingAction: "close" };
      }
      return server;
    });
    controller.select({ start: 0, end: 2 }); controller.cut(); await tick(); controller.requestExit();
    assert.deepEqual(calls, ["cut"]); copied.resolve(); await tick();
    assert.deepEqual(calls, outcome === "error" ? ["cut"] : ["cut", "requestClose"]);
    assert.equal(controller.getSnapshot().closed, outcome === "clean");
    assert.equal(controller.getSnapshot().exitRequested, outcome !== "error");
    if (outcome === "dirty") { assert.equal(controller.getSnapshot().info.pendingAction, "close"); }
  }
});

test("Copy restores the captured selection instead of a previous backend caret without changing source", async () =>
{
  const info = { ...initial(), text: "AΩ😀\r\nZ", selection: { start: 0, end: 0 } };
  const controller = new NetlistEditorController(info, async (action) =>
  {
    assert.equal(action.command.type, "copy");
    assert.deepEqual(action.command.source, { text: info.text, generation: info.generation, selection: { start: 1, end: 9 } });
    return { ...info, revision: info.revision + 1 };
  });
  controller.select({ start: 1, end: 9 });
  controller.command({ type: "copy", source: controller.getSnapshot().selected }); await tick();
  assert.equal(controller.getSnapshot().body, info.text);
  assert.equal(controller.getSnapshot().info.modified, false);
  assert.equal(controller.getSnapshot().info.canUndo, false);
  assert.deepEqual(controller.getSnapshot().restoredSelection, { start: 1, end: 9 });
  assert.deepEqual(controller.getSnapshot().selected.selection, { start: 1, end: 9 });
});

test("Copy remains available for read-only text and preserves selection for repeated copies", async () =>
{
  let server = { ...initial(), text: "selected source", readOnly: true }; const calls = [];
  const controller = new NetlistEditorController(server, async (action) =>
  {
    assert.equal(action.revision, server.revision); calls.push(action.command.type);
    server = { ...server, revision: server.revision + 1 };
    return server;
  });
  controller.select({ start: 0, end: 8 });
  assert.equal(controller.canCut, false); assert.equal(controller.canCopy, true);
  controller.edit("blocked read-only edit");
  controller.copy(); await tick(); controller.copy(); await tick();
  assert.deepEqual(calls, ["copy", "copy"]);
  assert.equal(controller.getSnapshot().body, "selected source");
  assert.equal(controller.getSnapshot().info.readOnly, true);
  assert.equal(controller.getSnapshot().info.modified, false);
  assert.equal(controller.getSnapshot().info.canUndo, false);
  assert.deepEqual(controller.getSnapshot().restoredSelection, { start: 0, end: 8 });
  assert.equal(controller.canCopy, true); assert.equal(controller.canCut, false);
});

test("Copy drains queued edits, refuses duplicates and keeps its selection usable by a subsequent Cut", async () =>
{
  const typed = deferred(); const calls = []; let server = initial();
  const controller = new NetlistEditorController(server, async (action) =>
  {
    assert.equal(action.revision, server.revision); calls.push(action.command.type);
    if (action.command.type === "text")
    {
      await typed.promise;
      server = { ...server, revision: server.revision + 1, text: action.command.text, modified: true, canUndo: true };
    }
    else if (action.command.type === "copy")
    {
      assert.deepEqual(action.command.source, { text: "selected Ω\r\nsource", generation: 1, selection: { start: 0, end: 8 } });
      server = { ...server, revision: server.revision + 1 };
    }
    else { server = { ...server, revision: server.revision + 1, text: " Ω\r\nsource", selection: { start: 0, end: 0 } }; }
    return server;
  });
  controller.edit("selected Ω\r\nsource"); controller.select({ start: 0, end: 8 }); controller.copy();
  controller.copy(); controller.cut(); controller.edit("blocked"); await tick();
  assert.deepEqual(calls, ["text"]); assert.equal(controller.canCopy, false);
  typed.resolve(); await tick();
  assert.deepEqual(calls, ["text", "copy"]);
  assert.equal(controller.getSnapshot().body, "selected Ω\r\nsource");
  assert.deepEqual(controller.getSnapshot().selected.selection, { start: 0, end: 8 });
  assert.equal(controller.canCut, true);
  controller.cut(); await tick(); assert.deepEqual(calls, ["text", "copy", "cut"]);
  assert.equal(controller.getSnapshot().body, " Ω\r\nsource");
});

test("Copy clipboard errors preserve the selected source, cancel exit and allow retry for editable or read-only text", async () =>
{
  for (const readOnly of [false, true])
  {
    for (const error of ["clipboard failed", "clipboard unavailable", "clipboard cancelled"])
    {
      const copied = deferred(); let server = { ...initial(), text: "selected source", modified: true, readOnly, canUndo: !readOnly }; let calls = 0;
      const controller = new NetlistEditorController(server, async (action) =>
      {
        assert.equal(action.revision, server.revision); calls++;
        if (calls === 1) { await copied.promise; throw new Error(error); }
        server = { ...server, revision: server.revision + 1 };
        return server;
      });
      controller.select({ start: 0, end: 8 }); controller.copy(); await tick(); controller.requestExit();
      copied.resolve(); await tick();
      assert.equal(controller.getSnapshot().body, "selected source");
      assert.equal(controller.getSnapshot().exitRequested, false);
      assert.equal(controller.getSnapshot().info.modified, true);
      assert.equal(controller.getSnapshot().info.canUndo, !readOnly);
      assert.deepEqual(controller.getSnapshot().restoredSelection, { start: 0, end: 8 });
      assert.equal(controller.canCopy, true);
      controller.copy(); await tick();
      assert.equal(calls, 2); assert.equal(controller.getSnapshot().body, "selected source");
      assert.equal(controller.getSnapshot().error, "");
    }
  }
});

test("Copy refuses empty selections, pending questions and Open continuations without sending clipboard requests", async () =>
{
  for (const info of [initial(), { ...initial(), pendingAction: "new" }, { ...initial(), pendingAction: "close" },
    { ...initial(), pendingAction: "open" }, { ...initial(), openReady: true }])
  {
    let calls = 0;
    const controller = new NetlistEditorController(info, async () => { calls++; return info; });
    controller.copy(); controller.select({ start: 1, end: 1 }); controller.copy();
    if (info.pendingAction || info.openReady)
    {
      controller.select({ start: 0, end: 2 }); controller.copy();
      controller.command({ type: "copy", source: { text: info.text, generation: info.generation, selection: { start: 0, end: 2 } } });
    }
    await tick(); assert.equal(calls, 0); assert.equal(controller.canCopy, false);
  }
  const controller = new NetlistEditorController(initial(), async () => null);
  controller.select({ start: 0, end: 2 }); controller.command({ type: "requestClose" }); await tick();
  assert.equal(controller.canCopy, false); controller.copy(); assert.equal(controller.getSnapshot().closed, true);
});

test("Copy cannot discard unapplied local edits or use a source snapshot replaced during queued edits", async () =>
{
  for (const failure of ["editError", "generation", "text"])
  {
    const calls = []; const info = initial();
    const controller = new NetlistEditorController(info, async (action) =>
    {
      calls.push(action.command.type);
      if (failure === "editError") { throw new Error("edit failed"); }
      return { ...info, revision: info.revision + 1, text: action.command.text, generation: failure === "generation" ? 2 : 1 };
    });
    controller.edit("first edit"); controller.select({ start: 0, end: 5 });
    const captured = controller.getSnapshot().selected;
    if (failure === "text") { controller.edit("second edit"); }
    controller.command({ type: "copy", source: captured }); await tick();
    assert.deepEqual(calls, failure === "text" ? ["text", "text"] : ["text"]);
    assert.equal(controller.getSnapshot().body, failure === "text" ? "second edit" : "first edit");
    assert.match(controller.getSnapshot().error, failure === "editError" ? /could not be applied/ : /selection is no longer current/);
    assert.equal(controller.getSnapshot().closed, false);
  }
});

test("exit waits for Copy and preserves the original saved state when it closes or asks", async () =>
{
  for (const readOnly of [false, true])
  {
    for (const modified of [false, true])
    {
      const copied = deferred(); const calls = []; let server = { ...initial(), modified, readOnly, canUndo: modified && !readOnly };
      const controller = new NetlistEditorController(server, async (action) =>
      {
        assert.equal(action.revision, server.revision); calls.push(action.command.type);
        if (action.command.type === "copy")
        {
          await copied.promise; server = { ...server, revision: server.revision + 1 };
        }
        else
        {
          if (!server.modified) { return null; }
          server = { ...server, revision: server.revision + 1, pendingAction: "close" };
        }
        return server;
      });
      controller.select({ start: 0, end: 2 }); controller.copy(); await tick(); controller.requestExit();
      assert.deepEqual(calls, ["copy"]); copied.resolve(); await tick();
      assert.deepEqual(calls, ["copy", "requestClose"]);
      assert.equal(controller.getSnapshot().closed, !modified);
      assert.equal(controller.getSnapshot().body, "source");
      assert.equal(controller.getSnapshot().info.modified, modified);
      if (modified) { assert.equal(controller.getSnapshot().info.pendingAction, "close"); }
    }
  }
});

test("a replacement generation invalidates Copy even for identical text and requires a new selection", async () =>
{
  const calls = []; let server = initial();
  const controller = new NetlistEditorController(server, async (action) =>
  {
    calls.push(action.command.type);
    server = { ...server, revision: server.revision + 1, generation: 2 };
    return server;
  });
  controller.select({ start: 0, end: 2 }); const captured = controller.getSnapshot().selected;
  controller.command({ type: "new" }); await tick();
  assert.equal(controller.canCopy, false); controller.copy();
  controller.command({ type: "copy", source: captured }); await tick();
  assert.deepEqual(calls, ["new"]);
  controller.select({ start: 1, end: 3 }); controller.copy(); await tick();
  assert.deepEqual(calls, ["new", "copy"]);
  assert.deepEqual(controller.getSnapshot().restoredSelection, { start: 1, end: 3 });
  assert.equal(controller.getSnapshot().body, "source");
});
