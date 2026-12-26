const assert = require("node:assert/strict");
const { test } = require("node:test");
const { checkMenu } = require("./menu-contract.cjs");
const { NetlistEditorController } = require("../src/netlist-editor/controller.ts");
const { netlistMenus } = require("../src/netlist-editor/menus.ts");
const { netlistMenuReference } = require("../src/netlist-editor/menuReference.ts");

function nodes(entries)
{
  return entries.flatMap((entry) => [entry, ...nodes(entry.children ?? entry.items ?? [])]);
}
function setup(fields = {})
{
  const info = { session: "editor-1", revision: 1, text: "AΩ😀Z", fileName: "source.cir", modified: true, readOnly: false, canUndo: true,
    pasteAvailable: true, optionsRequest: null, modalRequest: null, helpAvailable: true, warningsVisible: true, printerSetupAvailable: true, printAvailable: true,
    selection: { start: 0, end: 0 }, selectionMode: "normal", pendingAction: null, openReady: false, generation: 1,
    fileOutcome: null, fileError: null, search: { open: false, replaceOpen: false, againEnabled: true,
      options: { query: "", direction: "forward", caseSensitive: false, wholeWord: false },
      replaceOptions: { query: "", replacement: "", caseSensitive: false, wholeWord: false }, outcome: null, replacementCount: null }, ...fields };
  const calls = [];
  const controller = new NetlistEditorController(info, async () => { throw new Error("No native services in a menu model test"); });
  controller.select({ start: 1, end: 7 });
  controller.command = (command) => calls.push(command.type === "analyze" ? command.request.settings.kind : command.type);
  controller.openOptions = (open) => { calls.push("options"); void open(); };
  controller.openMode = (open) => { calls.push("mode"); void open(); };
  controller.openPrinterSetup = (open) => { calls.push("printerSetup"); void open({}); };
  controller.openPrint = (open) => { calls.push("print"); void open({}); };
  const bindings = { controller, acNodal: () => calls.push("ac-dialog"), cut: () => controller.cut(), copy: () => controller.copy(), paste: () => controller.paste(),
    search: (mode) => calls.push(mode), options: async () => { calls.push("options-dialog"); }, mode: async () => { calls.push("mode-dialog"); }, printerSetup: async () => { calls.push("printer-dialog"); }, print: async () => { calls.push("print-dialog"); } };
  return { controller, bindings, calls, info };
}
const active = {
  MIACMultisineAnalysis: ["acMultisine"],
  MIACVectorDiagram: ["acVectorDiagram"],
  MIACTimeFunction: ["acTimeFunction"],
  MISteadyStateSolver: ["steadyState"],
  MIFourierSeries: ["fourierSeries"],
  MIFourierSpectrum: ["fourierSpectrum"],
  MIDigitalTransient: ["digitalTransient"],
  MIDCResult: ["dcSymbolicResult"],
  MISemisymbolicDCResult: ["dcSemiSymbolicResult"],
  MIACResult: ["acSymbolicResult"],
  MISemisymbolicACResult: ["acSemiSymbolicResult"],
  MIACTransfer: ["acTransfer"],
  MISemisymbolicACTransfer: ["acSemiSymbolicTransfer"],
  MIPolesandZeros: ["polesAndZeros"],
  MISemisymbolicTransient: ["semiSymbolicTransient"],
  MISetParameters: ["beginParameters"],
  MINoiseAnalysis: ["noise"], MITransient: ["transient"], MIACTransferCharacteristic: ["acTransfer"], MITemperatureAnalysis: ["temperature"], MIDCTransferCharacteristic: ["dcTransfer"], MIACCalculateNodalVoltages: ["ac-dialog"], MIDCCalculateNodalVoltages: ["dcNodalVoltages"], MICompile: ["compile"], MIERC: ["erc"],
  MINew: ["new"], MIOpen: ["openFile"], MISave: ["save"], MISaveAs: ["saveAs"], MIExit: ["requestClose"], MIUndo: ["undo"],
  MICut: ["cut"], MICopy: ["copy"], MIPaste: ["paste"], MIDelete: ["delete"], MISelectAll: ["selectAll"],
  MIFind: ["find"], MIReplace: ["replace"], MISearchAgain: ["searchAgain"], MIMode: ["mode", "mode-dialog"],
  MIOption: ["options", "options-dialog"], MIShowWarnings: ["toggleWarnings"], MINetlistEditor: ["help"],
  MIPrinterSetup: ["printerSetup", "printer-dialog"],
  MIPrint: ["print", "print-dialog"],
};

test("Netlist menus render ordered groups with distinct commands and matching caption accelerators", () =>
{
  const exported = nodes(netlistMenuReference);
  const rendered = nodes(netlistMenus(setup().bindings));
  assert.equal(exported.length, 62);
  const group = (id) => rendered.find((item) => item.id === id).items.map((item) => item.id);
  assert.deepEqual(group("MFile"), ["MINew", "MIOpen", "MISave", "MISaveAs", "MFN1", "MIPrint", "MIPrinterSetup", "MFN2", "MIExit"]);
  assert.deepEqual(group("MEdit"), ["MIUndo", "MEN1", "MICut", "MICopy", "MIPaste", "MIDelete", "MISelectAll", "MEN2", "MIFind", "MIReplace", "MISearchAgain"]);
  assert.deepEqual(group("MAnalysis"), ["MIERC", "MICompile", "MIMode", "MISetParameters", "MAN1", "MIDCAnalysis", "MIACAnalysis",
    "MITransient", "MISteadyStateSolver", "MIFourier", "MIDigitalTransient", "MISymbolic", "MINoiseAnalysis", "MAN2", "MIOption", "MIShowWarnings"]);
  assert.deepEqual(group("MHelp"), ["MINetlistEditor"]);
  checkMenu(exported, rendered, 45);
});

test("the styled menu contains all four roots, nine separators and complete nested analysis families", () =>
{
  const { bindings } = setup(); const menus = netlistMenus(bindings); const all = nodes(menus);
  assert.deepEqual(menus.map((menu) => menu.id), ["MFile", "MEdit", "MAnalysis", "MHelp"]);
  assert.equal(all.length, 62); assert.equal(all.filter((entry) => entry.separator).length, 9);
  const family = (id) => all.find((entry) => entry.id === id).children.filter((entry) => !entry.separator).map((entry) => entry.id);
  assert.deepEqual(family("MIDCAnalysis"), ["MIDCCalculateNodalVoltages", "MIDCTransferCharacteristic", "MITemperatureAnalysis"]);
  assert.deepEqual(family("MIACAnalysis"), ["MIACCalculateNodalVoltages", "MIACTransferCharacteristic", "MIACMultisineAnalysis", "MIACVectorDiagram", "MIACTimeFunction"]);
  assert.deepEqual(family("MIFourier"), ["MIFourierSeries", "MIFourierSpectrum"]);
  assert.deepEqual(family("MISymbolic"), ["MIDCResult", "MISemisymbolicDCResult", "MIACResult", "MISemisymbolicACResult", "MIACTransfer", "MISemisymbolicACTransfer", "MIPolesandZeros", "MISemisymbolicTransient"]);
  assert.deepEqual(menus.find((entry) => entry.id === "MAnalysis").items.slice(0, 4).map((entry) => entry.id), ["MIERC", "MICompile", "MIMode", "MISetParameters"]);
});

test("each connected menu command dispatches its distinct existing controller or dialog workflow", () =>
{
  for (const [id, expected] of Object.entries(active))
  {
    const { bindings, calls } = setup(); const item = nodes(netlistMenus(bindings)).find((entry) => entry.id === id);
    assert.equal(item.disabled, false, id); assert.equal(typeof item.run, "function", id);
    item.run(); assert.deepEqual(calls, expected, id);
  }
});

test("all 45 Netlist Editor commands have a distinct workflow", () =>
{
  const { bindings, calls } = setup(); const leaves = nodes(netlistMenus(bindings)).filter((entry) => !entry.items && !entry.children && !entry.separator);
  assert.equal(leaves.length, 45);
  assert.deepEqual(leaves.filter((entry) => entry.run).map((entry) => entry.id).sort(), Object.keys(active).sort());
  assert.deepEqual(calls, []);
});

test("resource accelerators, shortcuts, checked state and read-only capabilities are preserved", () =>
{
  const { bindings, info } = setup({ readOnly: true }); const menus = netlistMenus(bindings); const all = nodes(menus);
  const item = (id) => all.find((entry) => entry.id === id);
  assert.equal(menus[2].accelerator, 0); assert.equal(item("MIPrint").shortcut, "Ctrl+P");
  assert.equal(item("MIDelete").shortcut, "Ctrl+Delete"); assert.equal(item("MISearchAgain").shortcut, "F3");
  assert.equal(item("MIExit").shortcut, "Ctrl+F4"); assert.equal(item("MISetParameters").label, "Set Parameters...");
  assert.equal(item("MIMode").shortcut, undefined); assert.equal(item("MIMode").accelerator, 0);
  assert.equal(item("MICopy").disabled, false); assert.equal(item("MISelectAll").disabled, false);
  assert.equal(item("MIPrinterSetup").disabled, false);
  for (const id of ["MIUndo", "MICut", "MIPaste", "MIDelete", "MISetParameters"]) { assert.equal(item(id).disabled, true, id); }
  assert.equal(item("MIShowWarnings").checked, true); info.warningsVisible = false;
  assert.equal(nodes(netlistMenus(bindings)).find((entry) => entry.id === "MIShowWarnings").checked, false);
});

test("Printer Setup and Print require their separate native capabilities", () =>
{
  const { bindings, calls } = setup({ printerSetupAvailable: false, printAvailable: false });
  const all = nodes(netlistMenus(bindings));
  const setupItem = all.find((entry) => entry.id === "MIPrinterSetup");
  assert.equal(setupItem.disabled, true); assert.match(setupItem.reason, /Windows/);
  setupItem.run(); assert.deepEqual(calls, []);
  const print = all.find((entry) => entry.id === "MIPrint");
  assert.equal(print.disabled, true); assert.match(print.reason, /Windows/);
  print.run(); assert.deepEqual(calls, []);
});

test("busy, question, file and modal ownership disable actions and stale callbacks recheck live capability", () =>
{
  for (const fields of [{ pendingAction: "close" }, { pendingAction: "open" }, { pendingAction: "new" }, { openReady: true },
    { optionsRequest: "legacy" }, { modalRequest: { kind: "mode", request: "lease", generation: 1 } }])
  {
    const { bindings } = setup(fields);
    const actions = nodes(netlistMenus(bindings)).filter((entry) => entry.run);
    for (const entry of actions) { assert.equal(entry.disabled, true, entry.id); }
  }
  const { bindings, controller, calls } = setup(); const stale = nodes(netlistMenus(bindings)).filter((entry) => entry.run);
  controller.getSnapshot().busy = true;
  for (const entry of stale) { entry.run(); }
  assert.deepEqual(calls, []);
});

const digitalRequest = { family: "digital", settings: { kind: "digitalTransient" } };
function digitalReply(info)
{
  const data = { kind: "digitalTransient", startPs: 0, endPs: 100, ideal: true,
    lanes: [["clock", [{ atPs: 0, level: "low" }, { atPs: 50, level: "high" }]]] };
  return { ...info, revision: info.revision + 1,
    compilation: { success: true, message: "OK", transfer: { type: "digital", data } } };
}

test("an analysis result must match both the family and the selected command", async () =>
{
  const { info } = setup();
  for (const change of [{ type: "harmonic" }, { data: { kind: "acVectorDiagram" } }])
  {
    const reply = digitalReply(info);
    Object.assign(reply.compilation.transfer, change);
    const controller = new NetlistEditorController(info, async () => reply);
    assert.match(await controller.analyze(digitalRequest), /does not match the selected analysis/);
    assert.equal(controller.getSnapshot().transfer, null);
  }
});

test("an old analysis dialog cannot rerun while busy or after editing the draft", async () =>
{
  const { info } = setup();
  const calls = [];
  const controller = new NetlistEditorController(info, async ({ command, revision }) =>
  {
    calls.push(command.type);
    if (command.type === "text") { return { ...info, revision: revision + 1, text: command.text }; }
    return digitalReply({ ...info, revision });
  });
  assert.equal(await controller.analyze(digitalRequest), "");
  const owner = controller.getSnapshot().transfer;
  assert.equal(owner.type, "digital");
  const pending = controller.analyze(digitalRequest, owner);
  assert.match(await controller.analyze(digitalRequest, owner), /no longer belongs/);
  assert.equal(await pending, "");
  const replacement = controller.getSnapshot().transfer;
  assert.notEqual(owner, replacement);
  assert.match(await controller.analyze(digitalRequest, owner), /no longer belongs/);
  controller.edit("changed source");
  assert.equal(controller.getSnapshot().transfer, null);
  assert.match(await controller.analyze(digitalRequest, replacement), /no longer belongs/);
  assert.deepEqual(calls, ["analyze", "analyze", "text"]);
});
