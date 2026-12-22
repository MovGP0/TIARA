const assert = require("node:assert/strict");
const { test } = require("node:test");
const { referenceMenus } = require("../src/referenceMenus.ts");

test("Import offers application-level TINA migration when sheet-level import is unavailable", () =>
{
  function menu(disabled, empty)
  {
    const menus = referenceMenus({
      Import: { disabled },
      ImportUserLibs: { run: () => {} },
      mnLTSpiceImport: { disabled: empty, run: () => {} },
    });
    return menus.flatMap((entry) => entry.items).find((entry) => entry.id === "Import");
  }
  assert.equal(menu(true, false).disabled, true);
  const enabled = menu(false, true);
  assert.equal(enabled.disabled, false);
  assert.ok(!enabled.children.find((entry) => entry.id === "ImportUserLibs").disabled);
  assert.equal(enabled.children.find((entry) => entry.id === "mnLTSpiceImport").disabled, true);
  assert.equal(menu(false, false).children.find((entry) => entry.id === "mnLTSpiceImport").disabled, false);
});
