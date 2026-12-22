const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const { test } = require("node:test");
const { textMenuReference, textMenuReferenceCommit } = require("../src/insert-text/menuReference.ts");
const { textToolsMenu, isTextSelectAll } = require("../src/insert-text/menu.ts");
const { TextEntryActions } = require("../src/insert-text/actions.ts");

function nodes(entries)
{
  return entries.flatMap((entry) => [entry, ...nodes(entry.children ?? [])]);
}
function entry()
{
  const events = [];
  const actions = new TextEntryActions({ session: "entry", at: { x: 1, y: 2 }, helpAvailable: true },
    async () => events.push("submit"), async () => events.push("help"),
    { busy: () => {}, error: () => {}, close: () => events.push("close") });
  return { actions, events };
}

test("Text tools retains every recovered popup identity, caption, parent, separator and handler", () =>
{
  const evidence = JSON.parse(fs.readFileSync(path.resolve(__dirname, "../../../../TIARA2/TIARA/DecompiledSources/Tina16/resources/dfm/ui-evidence.json"), "utf8").replace(/^\uFEFF/, ""));
  const source = evidence.forms.find((form) => form.resource === "CSysTextDlg").components
    .filter((item) => item.path.startsWith("CSysTextDlg.TTPopupMnu."));
  const exported = nodes(textMenuReference);
  assert.equal(textMenuReferenceCommit, "01967d792c3bf765bf2deedbc8127e691ac5f2eb");
  assert.equal(exported.length, 20);
  assert.deepEqual(exported.map((item) => item.id), source.map((item) => item.name));
  for (const item of exported)
  {
    const original = source.find((candidate) => candidate.name === item.id);
    const click = original.events.find((event) => event.name === "OnClick");
    assert.equal(item.caption, original.properties.Caption);
    assert.equal(item.handler, click?.handler);
    assert.equal(item.address, click?.codeAddress);
    assert.deepEqual((item.children ?? []).map((child) => child.id), source.filter((child) => child.parentPath === original.path).map((child) => child.name));
  }
  assert.equal(exported.filter((item) => item.separator).length, 3);
  assert.equal(exported.filter((item) => item.handler).length, 15);
  assert.deepEqual(exported.filter((item) => item.shortcut).map((item) => [item.id, item.shortcut]),
    [["CutMnu", "Ctrl+X"], ["CopyMnu", "Ctrl+C"], ["PasteMnu", "Ctrl+V"], ["Selectall1", "Ctrl+A"]]);
  assert.deepEqual(exported.filter((item) => item.accelerator !== undefined).map((item) => [item.label, item.accelerator]),
    [["Open...", 0], ["Save...", 0], ["Save As...", 5], ["Background", 0], ["Border", 1], ["Properties...", 0]]);
});

test("Text tools exposes the original popup groups and keeps Copy disabled without its service binding", () =>
{
  let selected = 0;
  let available = true;
  const menu = textToolsMenu({ available: () => available, selectAll: () => selected++ });
  assert.equal(menu.id, "TTPopUpBtn");
  const all = nodes(menu.items);
  assert.deepEqual(menu.items.map((item) => item.id), ["OpenMnu", "SaveMnu", "SaveAsMnu", "N3", "CutMnu", "CopyMnu", "PasteMnu", "Selectall1", "N1", "AutoWrapMnu", "N2", "PopupText", "Background1", "Border1", "Properties1"]);
  assert.deepEqual(all.find((item) => item.id === "Background1").children.map((item) => item.id), ["TransparentMnu", "OpaqueMnu"]);
  assert.deepEqual(all.find((item) => item.id === "Border1").children.map((item) => item.id), ["NoneMnu", "SolidMnu", "DottedMnu"]);
  const connected = all.filter((item) => item.run);
  assert.deepEqual(connected.map((item) => item.id), ["Selectall1"]);
  assert.equal(connected[0].shortcut, "Ctrl+A");
  assert.equal(connected[0].disabled, false);
  connected[0].run();
  assert.equal(selected, 1);
  available = false;
  connected[0].run();
  assert.equal(selected, 1, "stale callbacks must recheck live action ownership");
  for (const item of all.filter((item) => !item.children && !item.separator && !item.run))
  {
    assert.equal(item.disabled, true, item.id);
    assert.ok(item.reason.length > 15, item.id);
  }
  assert.ok(nodes(textToolsMenu({ available: () => false, selectAll: () => selected++ }).items).every((item) => item.separator || item.disabled));
});

test("Select all uses the complete UTF-16 memo range and leaves text, session and submission untouched", () =>
{
  for (const body of ["", "AΩ😀Z", "\nfirst\r\nsecond\n", "  \\f(n,d)  "])
  {
    const { actions, events } = entry();
    const ranges = [];
    actions.selectAll(body, (range) => ranges.push(range));
    actions.selectAll(body, (range) => ranges.push(range));
    assert.deepEqual(ranges, [0, 1].map(() => ({ start: 0, end: body.length, direction: "forward" })));
    assert.deepEqual(events, []);
    assert.equal(actions.available, true);
  }
});

test("Select all refuses a busy or closed entry without changing its staged range", async () =>
{
  let finish;
  const waiting = new Promise((resolve) => { finish = resolve; });
  const actions = new TextEntryActions({ session: "entry", at: { x: 1, y: 2 }, helpAvailable: true },
    async () => {}, () => waiting, { busy: () => {}, error: () => {}, close: () => {} });
  const range = () => assert.fail("No selection change during another operation or after close");
  const pending = actions.help();
  assert.equal(actions.available, false);
  actions.selectAll("draft", range);
  finish(); await pending;
  assert.equal(actions.available, true);
  await actions.send({ type: "cancel" });
  assert.equal(actions.available, false);
  actions.selectAll("draft", range);
});

test("Select all shortcut requires A with Control or Meta and no extra modifiers", () =>
{
  const base = { key: "a", ctrlKey: true, metaKey: false, altKey: false, shiftKey: false };
  assert.equal(isTextSelectAll(base), true);
  assert.equal(isTextSelectAll({ ...base, key: "A" }), true);
  assert.equal(isTextSelectAll({ ...base, ctrlKey: false, metaKey: true }), true);
  for (const change of [{ key: "x" }, { ctrlKey: false }, { altKey: true }, { shiftKey: true }])
  {
    assert.equal(isTextSelectAll({ ...base, ...change }), false);
  }
});
