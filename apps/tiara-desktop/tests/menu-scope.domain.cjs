const assert = require("node:assert/strict");
const { test } = require("node:test");
const { nearestMenuScope, ownsMenuAccelerator } = require("../src/menuScope.ts");

const first = Symbol("Netlist Editor");
const second = Symbol("Analysis results");

function responders(bars, focused, modal = null)
{
  return bars.filter((owner) => ownsMenuAccelerator({ owner, focused,
    modalActive: modal !== null, insideModal: owner === modal }));
}

test("only the focused tool window owns a shared Alt accelerator regardless of listener order", () =>
{
  for (const bars of [[null, first, second], [second, first, null], [first, null, second]])
  {
    assert.deepEqual(responders(bars, first), [first]);
    assert.deepEqual(responders(bars, second), [second]);
  }
});

test("tool menus do not take the workbench accelerator after focus returns to the schematic", () =>
{
  assert.deepEqual(responders([first, second, null], null), [null]);
});

test("the modal boundary excludes underlying bars even when their focus state is stale", () =>
{
  assert.deepEqual(responders([null, first, second], second, second), [second]);
  assert.deepEqual(responders([null, first, second], first, second), []);
  const question = Symbol("Question without a menu");
  assert.deepEqual(responders([null, first, second], null, question), []);
});

test("fixed-position popup rows and nested panes retain their owning window menu", () =>
{
  const pane = Symbol("Nested pane");
  const parents = new Map([[pane, first], [first, null]]);
  const scope = nearestMenuScope(pane, (item) => parents.get(item) ?? null, (item) => item === first);
  assert.equal(scope, first);
  assert.deepEqual(responders([null, first, second], scope), [first]);
});

test("a pane without a menu falls back to the workbench while a menu-bearing ancestor wins", () =>
{
  const pane = Symbol("Component explorer");
  assert.equal(nearestMenuScope(pane, () => null, () => false), null);
  assert.deepEqual(responders([first, null], null), [null]);
  assert.equal(nearestMenuScope(pane, (item) => item === pane ? second : null, (item) => item === second), second);
});
