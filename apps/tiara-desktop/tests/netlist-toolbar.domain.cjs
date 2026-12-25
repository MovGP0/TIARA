const assert = require("node:assert/strict");
const { test } = require("node:test");
const { NetlistEditorController } = require("../src/netlist-editor/controller.ts");
const { netlistToolbar } = require("../src/netlist-editor/toolbar.ts");

function initial()
{
  return { session: "editor-1", revision: 1, text: "AΩ😀\r\nZ", fileName: "owned.cir", modified: false, readOnly: false, canUndo: false,
    pasteAvailable: true, optionsRequest: null, helpAvailable: true, selection: { start: 0, end: 0 }, selectionMode: "normal", pendingAction: null, openReady: false,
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
function buttons(controller, copy = () => controller.copy(), paste = () => controller.paste())
{
  return netlistToolbar(controller, copy, paste);
}
function button(controller, id)
{
  return buttons(controller).find((item) => item.id === id);
}

test("toolbar Open, Save and Close dispatch their own guarded commands rather than a shared wrong action", async () =>
{
  for (const [id, expected] of [["OpenButton", ["openFile", "readOpen"]], ["SaveButton", ["save"]], ["ToolClose", ["requestClose"]]])
  {
    let info = initial(); const calls = [];
    const controller = new NetlistEditorController(info, async (action) =>
    {
      calls.push(action.command.type);
      if (action.command.type === "requestClose") { return null; }
      info = { ...info, revision: info.revision + 1, openReady: action.command.type === "openFile", fileOutcome: action.command.type === "readOpen" ? "opened" : null };
      return info;
    });
    assert.equal(button(controller, id).disabled, false); button(controller, id).run(); await tick();
    assert.deepEqual(calls, expected);
    assert.equal(controller.getSnapshot().closed, id === "ToolClose");
  }
});

test("toolbar Save drains queued typing and a stale repeated click cannot send a second write", async () =>
{
  const typed = deferred(); const saved = deferred(); let info = initial(); const calls = [];
  const controller = new NetlistEditorController(info, async (action) =>
  {
    calls.push(action.command.type); assert.equal(action.revision, info.revision);
    if (action.command.type === "text")
    {
      await typed.promise; info = { ...info, revision: 2, text: action.command.text, modified: true, canUndo: true };
    }
    else
    {
      assert.equal(info.text, "pending Ω draft"); await saved.promise;
      info = { ...info, revision: 3, modified: false, fileOutcome: "saved" };
    }
    return info;
  });
  controller.edit("pending Ω draft"); const save = button(controller, "SaveButton"); save.run(); save.run(); await tick();
  assert.deepEqual(calls, ["text"]); typed.resolve(); await tick(); assert.deepEqual(calls, ["text", "save"]);
  save.run(); saved.resolve(); await tick(); assert.deepEqual(calls, ["text", "save"]);
  assert.equal(controller.getSnapshot().body, "pending Ω draft"); assert.equal(controller.getSnapshot().info.modified, false);
});

test("toolbar clipboard callbacks capture current source selection and preserve read-only Copy versus Paste capability", async () =>
{
  for (const readOnly of [true, false])
  {
    const info = { ...initial(), readOnly }; const calls = []; let range = { start: 1, end: 7 };
    const controller = new NetlistEditorController(info, async (action) =>
    {
      calls.push(action.command.type); assert.deepEqual(action.command.source.selection, range);
      return { ...info, revision: action.revision + 1 };
    });
    controller.select({ start: 0, end: 1 });
    const toolbar = buttons(controller,
      () => { controller.select(range); controller.copy(); },
      () => { controller.select(range); controller.paste(); });
    assert.equal(toolbar.find((item) => item.id === "CopyButton").disabled, false);
    assert.equal(toolbar.find((item) => item.id === "PasteButton").disabled, readOnly);
    toolbar.find((item) => item.id === "CopyButton").run(); await tick();
    assert.deepEqual(controller.getSnapshot().restoredSelection, range);
    range = { start: 7, end: 7 };
    toolbar.find((item) => item.id === "PasteButton").run(); await tick();
    assert.deepEqual(calls, readOnly ? ["copy"] : ["copy", "paste"]);
    assert.equal(controller.getSnapshot().body, info.text);
  }
});

test("toolbar actions recheck busy/question/file/Options/closed ownership including Compile", async () =>
{
  for (const fields of [{ pendingAction: "close" }, { pendingAction: "new" }, { pendingAction: "open" }, { openReady: true }, { optionsRequest: "lease" }])
  {
    let calls = 0;
    const controller = new NetlistEditorController({ ...initial(), ...fields }, async () => { calls++; throw new Error("unexpected"); });
    const toolbar = buttons(controller);
    for (const action of toolbar) { assert.equal(action.disabled, true); action.run?.(); }
    await tick(); assert.equal(calls, 0);
  }
  let calls = 0;
  const controller = new NetlistEditorController(initial(), async () => { calls++; return null; });
  const stale = buttons(controller); button(controller, "ToolClose").run(); await tick();
  for (const action of stale) { action.run?.(); }
  await tick(); assert.equal(calls, 1);
});

test("toolbar Close retains the unsaved guard through Cancel and closes only after Discard", async () =>
{
  let info = { ...initial(), modified: true, canUndo: true }; const calls = [];
  const controller = new NetlistEditorController(info, async (action) =>
  {
    calls.push(action.command.type);
    if (action.command.type === "discardQuestion") { return null; }
    info = { ...info, revision: info.revision + 1, pendingAction: action.command.type === "requestClose" ? "close" : null };
    return info;
  });
  button(controller, "ToolClose").run(); await tick(); assert.equal(controller.getSnapshot().info.pendingAction, "close");
  assert.equal(controller.canClose, false); controller.close(); await tick(); assert.deepEqual(calls, ["requestClose"]);
  controller.command({ type: "cancelQuestion" }); await tick(); assert.equal(controller.getSnapshot().closed, false);
  assert.equal(controller.getSnapshot().body, info.text); assert.equal(controller.getSnapshot().info.modified, true);
  controller.close(); await tick(); controller.command({ type: "discardQuestion" }); await tick();
  assert.equal(controller.getSnapshot().closed, true);
  assert.deepEqual(calls, ["requestClose", "cancelQuestion", "requestClose", "discardQuestion"]);
});


test("Compile waits for typing and selects the offending token through mixed newlines and Unicode", async () =>
{
  const { textareaSelection, textareaText } = require("../src/netlist-editor/selection.ts");
  const text = "Divider \u{1f600}\r\n* \u03a9 note\nV1 1 0 DC 10\rR1 1 2 1k\nR2 2 0\r\n+ 3e\n.OP\n.END\n";
  let info = initial();
  const calls = [];
  const controller = new NetlistEditorController(info, async (action) =>
  {
    calls.push(action);
    info = { ...info, text, revision: info.revision + 1, modified: true };
    if (action.command.type === "text") { return info; }
    return { ...info, selection: { start: 57, end: 59 }, compilation: { success: false, message: "Line 6 invalid number" } };
  });
  controller.edit(text);
  button(controller, "CompileButton").run();
  await tick();
  assert.equal(calls.length, 2);
  assert.deepEqual(calls[1], { type: "change", session: "editor-1", revision: 2, command: { type: "compile", text, generation: 1 } });
  const result = controller.getSnapshot();
  assert.equal(result.error, "Line 6 invalid number");
  const range = textareaSelection(result.body, result.restoredSelection);
  assert.equal(textareaText(result.body).slice(range.start, range.end), "3e");
  assert.equal(result.body, text);
  assert.equal(result.info.modified, true);
});

test("Compile accepts only the captured session, next revision, generation and text", async () =>
{
  for (const change of [{ session: "foreign" }, { revision: 1 }, { generation: 2 }, { text: "other" }, { compilation: null }])
  {
    const info = initial();
    const controller = new NetlistEditorController(info, async () => ({ ...info, revision: 2, compilation: { success: true, message: "stale" }, ...change }));
    controller.compile();
    await tick();
    const state = controller.getSnapshot();
    assert.equal(state.info, info);
    assert.match(state.error, /compile result/);
    assert.equal(state.body, info.text);
    assert.equal(state.closed, false);
  }
});

test("successful Compile preserves a read-only selection and its original dirty state", async () =>
{
  const info = { ...initial(), readOnly: true, modified: true };
  const controller = new NetlistEditorController(info, async () => ({ ...info, revision: 2, compilation: { success: true, message: "Compiled" } }));
  controller.select({ start: 1, end: 7 });
  button(controller, "CompileButton").run();
  await tick();
  const state = controller.getSnapshot();
  assert.equal(state.info.compilation.message, "Compiled");
  assert.equal(state.info.modified, true);
  assert.deepEqual(state.restoredSelection, { start: 1, end: 7 });
  assert.equal(state.error, "");
});


test("DC waits for queued edits, survives selection, and clears on editing and undo", async () =>
{
  let info = initial();
  const calls = [];
  const rows = [{ node: "007", volts: -9e-3 }];
  const controller = new NetlistEditorController(info, async ({ command, revision }) =>
  {
    calls.push({ command, revision });
    info = { ...info, text: command.type === "undo" ? "two" : command.text ?? info.text, revision: revision + 1, canUndo: true };
    if (command.type === "dcNodalVoltages") { return { ...info, compilation: { success: true, voltages: rows, message: "Complete" } }; }
    return info;
  });
  controller.edit("one");
  controller.edit("two");
  controller.calculateDcVoltages();
  await tick();
  assert.deepEqual(calls[2], { command: { type: "dcNodalVoltages", generation: 1, text: "two" }, revision: 3 });
  assert.deepEqual(controller.getSnapshot().voltages, rows);
  controller.selectAll();
  await tick();
  assert.deepEqual(controller.getSnapshot().voltages, rows);
  controller.edit("new");
  assert.equal(controller.getSnapshot().voltages, null);
  await tick();
  controller.command({ type: "undo" });
  await tick();
  assert.equal(controller.getSnapshot().body, "two");
  assert.equal(controller.getSnapshot().voltages, null);
});

test("wrong owner and missing or invalid readings cannot publish DC voltages", async () =>
{
  for (const change of [{ session: "foreign" }, { fileName: "other.cir" }, { revision: 1 }, { generation: 9 }, { text: "foreign" },
    { compilation: null }, { compilation: { success: true, voltages: [] } }, { compilation: { success: true, voltages: [{ node: "a", volts: NaN }] } }])
  {
    const info = initial();
    const controller = new NetlistEditorController(info, async () => ({ ...info, revision: 2,
      compilation: { success: true, voltages: [{ node: "a", volts: 10 }] }, ...change }));
    controller.calculateDcVoltages();
    await tick();
    const state = controller.getSnapshot();
    assert.equal(state.info, info);
    assert.ok(state.error);
    assert.equal(state.voltages, null);
  }
});

test("DC readings use engineering units and round across SI boundaries", () =>
{
  const { engineeringReading } = require("../src/analysis-results/axes.ts");
  for (const [volts, text] of [[0, "0 V"], [-0, "0 V"], [-9e-3, "-9 mV"], [0.99999999, "1 V"], [3e-6, "3 \u00b5V"],
    [2e12, "2 TV"], [2e-20, "2e-20 V"], [2.4e6, "2.4 MV"]])
  {
    assert.equal(engineeringReading(volts, "V"), text);
  }
});

test("AC readings keep their frequency through selection and reject mismatched or incomplete replies", async () =>
{
  const ac = { input: "2k", hertz: 2000 };
  const rows = [{ node: "a", volts: 0.5, phaseDegrees: -45 }];
  for (const fields of [null, { ac: undefined }, { ac: { ...ac, input: "1k" } }, { ac: { ...ac, hertz: -1 } },
    { voltages: [{ node: "a", volts: 1 }] }, { voltages: [{ node: "a", volts: -1, phaseDegrees: 0 }] },
    { voltages: [{ node: "a", volts: 1, phaseDegrees: Infinity }] }])
  {
    let info = initial();
    const controller = new NetlistEditorController(info, async ({ command, revision }) =>
    {
      info = { ...info, revision: revision + 1, text: command.text ?? info.text };
      if (command.type !== "acNodalVoltages") { return info; }
      assert.equal(command.frequency, "2k");
      assert.equal(command.text, "New draft");
      return { ...info, compilation: { success: true, ac, voltages: rows, message: "Complete", ...fields } };
    });
    controller.edit("New draft");
    const error = await controller.calculateAcVoltages("2k");
    if (fields)
    {
      assert.match(error, /incomplete/);
      assert.equal(controller.getSnapshot().voltages, null);
      assert.equal(controller.getSnapshot().ac, null);
      continue;
    }
    assert.equal(error, null);
    controller.selectAll();
    await tick();
    assert.deepEqual(controller.getSnapshot().voltages, rows);
    assert.deepEqual(controller.getSnapshot().ac, ac);
    controller.edit("Further edit");
    assert.equal(controller.getSnapshot().voltages, null);
    assert.equal(controller.getSnapshot().ac, null);
  }
});

test("Temperature Analysis waits for edits and rejects stale sessions, unrelated axes and malformed tables", async () =>
{
  const result = { type: "temperatureResults", columns: ["TEMP", "V(out)", "I(V1)"], rows: [[-5, 1, -0.001], [35, 2, -0.002]] };
  for (const change of [null, { session: "other" }, { generation: 99 }, { text: "earlier" }, { revision: 1 }, { fileName: "old.cir" },
    { compilation: null }, ...[{ ...result, type: "results" }, { type: "settings", sources: ["TEMP"] },
      { ...result, columns: ["I1", "V(out)", "I(V1)"] }, { ...result, columns: ["TEMP", "V(out)", "V(out)"] },
      { ...result, rows: [] }, { ...result, rows: [[-273.15, 1, 0]] }, { ...result, rows: [[27, 1]] },
      { ...result, rows: [[27, 1, Infinity]] }].map(transfer => ({ compilation: { success: true, transfer } }))])
  {
    let info = initial();
    const controller = new NetlistEditorController(info, async ({ command, revision }) =>
    {
      info = { ...info, revision: revision + 1, text: command.text };
      if (command.type === "text") { return info; }
      assert.equal(command.type, "temperature");
      assert.equal(command.text, "Edited circuit");
      assert.equal(revision, 2);
      return { ...info, compilation: { success: true, transfer: result }, ...change };
    });
    controller.edit("Edited circuit");
    const error = await controller.temperature();
    assert.equal(!!error, !!change);
    assert.deepEqual(controller.getSnapshot().transfer, change ? null : result);
    controller.edit("Later");
    assert.equal(controller.getSnapshot().transfer, null);
  }
});

test("temperature setup is bound to the draft and requires exactly the submitted number of increasing points", async () =>
{
  const info = initial();
  const settings = { start: "0", end: "100", points: "3" };
  for (const samples of [[0, 100], [0, 50, 50], [100, 50, 0], [0, 50, 100]])
  {
    const controller = new NetlistEditorController(info, async ({ command, revision }) =>
    {
      const transfer = !command.settings ? { type: "temperatureSettings" }
        : { type: "temperatureResults", columns: ["TEMP", "V(out)"], rows: samples.map(t => [t, 2]) };
      return { ...info, revision: revision + 1, text: command.text, compilation: { success: true, transfer } };
    });
    await controller.temperature();
    assert.equal(controller.getSnapshot().transfer.type, "temperatureSettings");
    assert.match(await controller.dcTransfer({}), /expired/);
    const error = await controller.temperature(settings);
    if (samples.length === 3 && samples[2] === 100)
    {
      assert.equal(error, null);
      assert.equal(controller.getSnapshot().transfer.type, "temperatureResults");
    }
    else
    {
      assert.match(error, /incomplete/);
      assert.equal(controller.getSnapshot().transfer.type, "temperatureSettings");
    }
    controller.edit("New source");
    await tick();
    assert.equal(controller.getSnapshot().transfer, null);
    assert.match(await controller.temperature(settings), /expired/);
  }
});

test("DC transfer waits for queued edits and rejects mixed or incomplete matrices", async () =>
{
  const result = { type: "results", columns: ["V1", "V(out)"], rows: [[0, 0], [1, 0.5]] };
  for (const change of [null, { session: "other" }, { generation: 2 }, { text: "earlier" }, { revision: 1 },
    { compilation: null }, ...[{}, { ...result, rows: [] }, { ...result, rows: [[1]] }, { ...result, rows: [[1, NaN]] },
      { ...result, columns: ["V1", "V1"] }, { type: "settings", sources: ["C1"] }]
      .map(transfer => ({ compilation: { success: true, transfer } }))])
  {
    let info = initial();
    const controller = new NetlistEditorController(info, async ({ command, revision }) =>
    {
      info = { ...info, revision: revision + 1, text: command.text };
      if (command.type === "text") { return info; }
      assert.equal(command.type, "dcTransfer");
      assert.equal(command.text, "New draft");
      assert.equal(revision, 2);
      return { ...info, compilation: { success: true, transfer: result }, ...change };
    });
    controller.edit("New draft");
    const error = await controller.dcTransfer();
    assert.equal(!!error, !!change);
    assert.deepEqual(controller.getSnapshot().transfer, change ? null : result);
    controller.edit("Changed");
    assert.equal(controller.getSnapshot().transfer, null);
  }
});

test("a stale sweep dialog cannot apply settings to a different source", async () =>
{
  const info = initial();
  const controller = new NetlistEditorController(info, async ({ command, revision }) => ({
    ...info, revision: revision + 1, text: command.text,
    compilation: { success: true, transfer: { type: "settings", sources: ["Va", "Ib", "rLoad", "TEMP"] } }
  }));
  await controller.dcTransfer();
  assert.deepEqual(controller.getSnapshot().transfer.sources, ["Va", "Ib", "rLoad", "TEMP"]);
  controller.edit("Changed");
  await tick();
  assert.match(await controller.dcTransfer({ main: { input: "Va" } }), /expired/);
  assert.equal(controller.getSnapshot().transfer, null);
});

test("AC transfer rejects mismatched grids, data types, labels and superseded responses", async () =>
{
  const voltage = { columns: ["frequency", "V(out)", "P(out)"], rows: [[1, 0.1, -70], [2, 0.05, -80]], plots: [] };
  const current = { ...voltage, columns: ["frequency", "I(V1)", "P(V1)"] };
  const result = { type: "acResults", voltage, current };
  for (const change of [null, { session: "other" }, { generation: 2 }, { text: "earlier" }, { revision: 1 },
    { compilation: null }, ...[{ type: "settings", sources: ["V1"] }, { ...result, voltage: current },
      { ...result, voltage: { ...voltage, rows: [[2, 1, 0], [1, 1, 0]] } },
      { ...result, voltage: { ...voltage, rows: [[1, 0, NaN]] } },
      { ...result, current: { ...current, rows: [[1, 0, 0], [3, 0, 0]] } },
      { ...result, voltage: { ...voltage, columns: ["frequency", "V(a)", "P(b)"] } },
      { ...result, voltage: { ...voltage, plots: [{ title: "Phase", xLabel: "Hz", yLabel: "°", curves: [] }] } }]
      .map(transfer => ({ compilation: { success: true, transfer } }))])
  {
    let info = initial();
    const controller = new NetlistEditorController(info, async ({ command, revision }) =>
    {
      info = { ...info, revision: revision + 1, text: command.text };
      if (command.type === "text") { return info; }
      assert.equal(command.type, "acTransfer");
      assert.equal(command.text, "Different circuit");
      assert.equal(revision, 2);
      return { ...info, compilation: { success: true, transfer: result }, ...change };
    });
    controller.edit("Different circuit");
    const error = await controller.acTransfer();
    assert.equal(!!error, !!change);
    assert.deepEqual(controller.getSnapshot().transfer, change ? null : result);
    controller.edit("Later");
    assert.equal(controller.getSnapshot().transfer, null);
  }
});

test("AC sweep settings are specific to their draft and cannot submit a DC dialog", async () =>
{
  const info = initial();
  const controller = new NetlistEditorController(info, async ({ command, revision }) => ({
    ...info, revision: revision + 1, text: command.text,
    compilation: { success: true, transfer: { type: "acSettings" } }
  }));
  await controller.acTransfer();
  assert.equal(controller.getSnapshot().transfer.type, "acSettings");
  assert.match(await controller.dcTransfer({}), /expired/);
  controller.edit("Replacement");
  assert.match(await controller.acTransfer({}), /expired/);
});

test("transient output must be a complete time series for the exact unsaved draft", async () =>
{
  const result = { type: "transientResults", columns: ["time", "V(out)", "I(V1)", "Excitation I(Iin)"], rows: [[0, 0, 0, 0], [1e-6, -2, 0.1, 0.1]] };
  for (const change of [null, { session: "elsewhere" }, { generation: 2 }, { text: "earlier" }, { revision: 1 },
    { compilation: null }, ...[{ type: "acSettings" }, { ...result, columns: ["frequency", "V(out)", "I(V1)", "Excitation I(Iin)"] },
      { ...result, rows: [] }, { ...result, rows: [[0, 0]] }, { ...result, rows: [[-1, 1, 0, 0]] },
      { ...result, rows: [[0, NaN, 0, 1]] }, { ...result, rows: [result.rows[1], result.rows[0]] },
      { ...result, columns: ["time", "P(out)", "I(V1)", "Excitation I(Iin)"] }]
      .map(transfer => ({ compilation: { success: true, transfer } }))])
  {
    let info = initial();
    const controller = new NetlistEditorController(info, async ({ command, revision }) =>
    {
      info = { ...info, revision: revision + 1, text: command.text };
      if (command.type === "text") { return info; }
      assert.equal(command.type, "transient");
      assert.equal(command.text, "New pulse draft");
      assert.equal(revision, 2);
      return { ...info, compilation: { success: true, transfer: result }, ...change };
    });
    controller.edit("New pulse draft");
    const error = await controller.transient();
    assert.equal(!!error, !!change);
    assert.deepEqual(controller.getSnapshot().transfer, change ? null : result);
    controller.edit("Replacement");
    assert.equal(controller.getSnapshot().transfer, null);
  }
});

test("transient dialog cannot submit after an edit or as another analysis", async () =>
{
  const info = initial();
  const controller = new NetlistEditorController(info, async ({ command, revision }) => ({
    ...info, revision: revision + 1, text: command.text,
    compilation: { success: true, transfer: { type: "transientSettings" } }
  }));
  await controller.transient();
  assert.equal(controller.getSnapshot().transfer.type, "transientSettings");
  assert.match(await controller.acTransfer({}), /expired/);
  controller.edit("Replacement");
  assert.match(await controller.transient({}), /expired/);
});

test("ERC navigates both UTF-8 targets only while the same draft owns the report", async () =>
{
  const info = { ...initial(), readOnly: true, text: "Title \u{1f600}\r\nV1 A 0 1\nR1 a 0 1k\r.end" };
  const targets = ["A ", "a "].map(token =>
  {
    const start = Buffer.byteLength(info.text.slice(0, info.text.indexOf(token)));
    return { start, end: start + 1 };
  });
  const findings = [{ severity: "error", message: "Incompatible pins", targets }];
  const controller = new NetlistEditorController(info, async ({ command, revision }) =>
  {
    assert.equal(command.text, info.text);
    return { ...info, revision: revision + 1, compilation: command.type === "erc"
      ? { success: true, message: "1 error", findings } : { success: true, message: "Compiled" } };
  });
  controller.checkRules();
  await tick();
  const [a, b] = controller.getSnapshot().findings[0].targets;
  assert.deepEqual([a.line, a.column, b.line, b.column], [2, 4, 3, 4]);
  controller.showFinding(b);
  assert.deepEqual(controller.getSnapshot().restoredSelection, targets[1]);
  controller.compile();
  await tick();
  assert.equal(controller.getSnapshot().findings, null);
  controller.showFinding(a);
  assert.deepEqual(controller.getSnapshot().restoredSelection, targets[1]);
});

test("ERC refuses stale ownership, absent findings and invalid source spans", async () =>
{
  const info = initial();
  const bad = { severity: "warning", message: "Floating node", targets: [{ start: 2, end: 3 }] };
  for (const fields of [{ session: "other" }, { generation: 4 }, { revision: 3 }, { text: "changed" },
    { fileName: "other.cir" }, { compilation: { success: true, message: "No report" } },
    ...[bad, { ...bad, targets: [] }, { ...bad, targets: [{ start: -1, end: 10 }] }].map(finding =>
      ({ compilation: { success: true, message: "Invalid", findings: [finding] } }))])
  {
    const controller = new NetlistEditorController(info, async () => ({ ...info, revision: 2,
      compilation: { success: true, message: "Checked", findings: [] }, ...fields }));
    controller.checkRules();
    await tick();
    assert.match(controller.getSnapshot().error, /ERC/);
    assert.equal(controller.getSnapshot().findings, null);
    assert.equal(controller.getSnapshot().restoredSelection, null);
  }
});

test("Set Parameters queues behind typing and blocks replacement until a valid completion", async () =>
{
  const info = initial();
  const calls = [];
  const parameters = { session: "parameters-1", rows: Array.from({ length: 45 }, (_, i) => ({ slot: i + 1 })) };
  const draft = "Test\n.options reltol=1m\n.end";
  const updated = draft.replace("1m", "0.01");
  const controller = new NetlistEditorController(info, async action =>
  {
    calls.push(action);
    if (action.command?.type === "text") { return { ...info, revision: 2, text: draft }; }
    if (action.command?.type === "beginParameters") { return { ...info, revision: 3, text: draft, parameters }; }
    if (action.action.values[0] === "-999") { throw new Error("Temperature out of bounds"); }
    return { ...info, revision: 4, text: updated, canUndo: true, selection: { start: 5, end: 6 } };
  });
  controller.edit(draft);
  controller.select({ start: 5, end: 6 });
  controller.openParameters();
  await tick();
  assert.deepEqual(calls[1].command.source, { text: draft, generation: 1, selection: { start: 5, end: 6 } });
  assert.equal(controller.canSelectAll, false);
  await assert.rejects(controller.suspend(), /Finish/);
  controller.edit("blocked");
  controller.command({ type: "new" });
  await assert.rejects(controller.finishParameters("other", { type: "cancel" }), /expired/);
  assert.equal(calls.length, 2);
  const values = Array(45).fill("1");
  const action = { type: "accept", values, description: "", restoreDefaults: false };
  await assert.rejects(controller.finishParameters(parameters.session, { ...action, values: ["-999", ...values.slice(1)] }), /bounds/);
  assert.equal(controller.getSnapshot().body, draft);
  assert.equal(controller.getSnapshot().info.parameters, parameters);
  await controller.finishParameters(parameters.session, action);
  assert.deepEqual(calls[3], { session: info.session, revision: 3, generation: 1, type: "finishParameters", request: parameters.session, action });
  assert.equal(controller.getSnapshot().body, updated);
  assert.deepEqual(controller.getSnapshot().restoredSelection, { start: 5, end: 6 });
  assert.ok(controller.canSelectAll);
});

test("Set Parameters rejects stale dialogs and mismatched cancellation results", async () =>
{
  const info = initial();
  const parameters = { session: "p", rows: Array.from({ length: 45 }, (_, i) => ({ slot: i + 1 })) };
  for (const change of [{ session: "other" }, { generation: 2 }, { revision: 11 }, { fileName: "other.cir" }, { text: "changed" }])
  {
    const controller = new NetlistEditorController(info, async () => ({ ...info, revision: 2, parameters, ...change }));
    controller.openParameters();
    await tick();
    assert.match(controller.getSnapshot().error, /editor revision/);
    assert.equal(controller.getSnapshot().info, info);
    const pending = { ...info, parameters };
    const dialog = new NetlistEditorController(pending, async () => ({ ...info, revision: 2, ...change }));
    await assert.rejects(dialog.finishParameters("p", { type: "cancel" }), /editor revision/);
    assert.equal(dialog.getSnapshot().info, pending);
    assert.equal(dialog.getSnapshot().body, info.text);
  }
});
