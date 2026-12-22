const assert = require("node:assert/strict");
const { test } = require("node:test");
const { interactiveModeMenu } = require("../src/interactive/modeMenu.ts");

function fixture()
{
  const calls = [];
  const items = [
    ["mnStartInteractive", "Start"], ["mnStopInteractive", "Stop"],
    ["mnIntDC", "DC"], ["mnIntAC", "AC"], ["mnIntTransient", "Transient"],
    ["mnIntTransientSingleShot", "Transient Single Shot"], ["mnIntDigital", "Digital"], ["mnIntOptions", "Options..."],
  ].map(([id, label]) => ({ id, label, run: () => calls.push(id) }));
  return { calls, items, menus: [{ id: "mnInteractive", label: "Interactive", items }] };
}

test("the selector exposes the recovered popup identities and order without starting a command", () =>
{
  const f = fixture();
  const popup = interactiveModeMenu(f.menus);
  assert.equal(popup.id, "ToolInteractModeSelect");
  assert.deepEqual(popup.items.map((item) => item.id), ["pmIntDC", "pmIntAC", "pmIntTransient", "pmIntTransientSingleShot", "pmIntDigital", "N25", "pmIntOptions"]);
  assert.deepEqual(popup.items.map((item) => item.label), ["DC", "AC", "Transient", "Transient Single Shot", "Digital", "-", "Options..."]);
  assert.equal(popup.items[5].separator, true);
  assert.deepEqual(f.calls, []);
  for (const item of popup.items.filter((item) => !item.separator))
  {
    item.run();
  }
  assert.deepEqual(f.calls, ["mnIntDC", "mnIntAC", "mnIntTransient", "mnIntTransientSingleShot", "mnIntDigital", "mnIntOptions"]);
});

test("popup choices retain current host checks, availability, reasons and exact command callbacks", () =>
{
  const f = fixture();
  f.items[2].checked = false;
  f.items[3].checked = true;
  f.items[4].disabled = true;
  f.items[4].reason = "Host mode request pending";
  const popup = interactiveModeMenu(f.menus);
  assert.equal(popup.items[0].checked, false);
  assert.equal(popup.items[1].checked, true);
  assert.equal(popup.items[2].disabled, true);
  assert.equal(popup.items[2].reason, "Host mode request pending");
  assert.equal(popup.items[6].run, f.items[7].run);
  assert.equal(f.items[3].id, "mnIntAC");
  f.items[3].checked = false;
  f.items[2].checked = true;
  const next = interactiveModeMenu(f.menus);
  assert.equal(next.items[0].checked, true);
  assert.equal(next.items[1].checked, false);
});

test("a missing reference choice is reported instead of silently dropping part of the popup", () =>
{
  const f = fixture();
  f.items.splice(3, 1);
  assert.throws(() => interactiveModeMenu(f.menus), /mnIntAC/);
});
