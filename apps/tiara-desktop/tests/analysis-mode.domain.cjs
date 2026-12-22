const assert = require("node:assert/strict");
const { test } = require("node:test");
const { modeChoices, listControls } = require("../src/analysis-mode/domain.ts");
const { ModalEntry } = require("../src/shared/modalEntry.ts");

test("Analysis Mode exposes all five reference pages in their resource order", () =>
{
  assert.deepEqual(modeChoices, [
    { value: "single", label: "Single" },
    { value: "temperatureStepping", label: "Temperature stepping" },
    { value: "parameterStepping", label: "Parameter stepping" },
    { value: "worstCase", label: "Worst Case" },
    { value: "monteCarlo", label: "Monte Carlo" },
  ]);
});

test("temperature-list controls preserve the reference capacity, two-row removal floor and close guard", () =>
{
  for (const rows of [0, 1, 2, 3, 999, 1000])
  {
    assert.deepEqual(listControls(rows), { canAdd: rows < 1000, canRemove: rows > 2, canClose: rows > 1 });
  }
});

test("Mode entry reserves a pending provider and visible modal until its exact owner closes it", async () =>
{
  const entry = new ModalEntry("Analysis Mode Selection"); let resolve; let calls = 0; let shown;
  const provider = new Promise((done) => { resolve = done; });
  const opening = entry.open("schematic", () => { calls++; return provider; }, (info) => { shown = info; });
  assert.equal(entry.active, true);
  await assert.rejects(entry.open("netlist", async () => { calls++; return { session: "wrong" }; }, () => {}), /Analysis Mode Selection is already open/);
  resolve({ session: "mode-1" }); await opening; assert.equal(calls, 1); assert.equal(shown.session, "mode-1");
  assert.equal(entry.close("obsolete"), null); assert.equal(entry.active, true);
  assert.equal(entry.close("mode-1"), "schematic"); assert.equal(entry.active, false);
  await assert.rejects(entry.open("schematic", async () => null, () => {}), /Analysis Mode Selection did not open/);
  assert.equal(entry.active, false);
});
