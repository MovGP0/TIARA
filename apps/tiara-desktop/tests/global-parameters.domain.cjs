const assert = require("node:assert/strict");
const { test } = require("node:test");
const { insertParameterRow, deleteParameterRow, parameterNameIsLocked } = require("../src/global-parameters/domain.ts");

const rows = [{ id: "row-0", name: "Supply", value: "12", visible: false }, { id: "row-1", name: "Bias", value: "6", visible: true }];

test("Add inserts one empty visible row after selection and preserves the other rows", () =>
{
  const result = insertParameterRow(rows, 0, "new-1");
  assert.equal(result.selected, 1);
  assert.deepEqual(result.rows, [rows[0], { id: "new-1", name: "", value: "", visible: true }, rows[1]]);
  assert.equal(rows.length, 2);
  assert.equal(insertParameterRow(rows, 99, "new-2").selected, 2);
});

test("Delete retains one editable row and selects the nearest remaining row", () =>
{
  const one = deleteParameterRow(rows, 1);
  assert.deepEqual(one, { rows: [rows[0]], selected: 0 });
  assert.deepEqual(deleteParameterRow(one.rows, 0), one);
  assert.deepEqual(deleteParameterRow(rows, 0), { rows: [rows[1]], selected: 0 });
});

test("runtime names use the source ASCII case-insensitive lock", () =>
{
  assert.equal(parameterNameIsLocked("sUPPLY", ["Supply"]), true);
  assert.equal(parameterNameIsLocked("Other", ["Supply"]), false);
  assert.equal(parameterNameIsLocked(" supply", ["Supply"]), false);
  assert.equal(parameterNameIsLocked("é", ["É"]), false);
});
