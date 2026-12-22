const assert = require("node:assert/strict");
const { test } = require("node:test");
const { currentLastComponent } = require("../src/lastComponent.ts");

test("the current choice keeps its exact basic, registry or model placement tool", () =>
{
  for (const tool of ["R", "L", "component:library-2:owned@77", "model:357"])
  {
    const choice = { owner: "document-1:[]", tool, name: "Chosen part" };
    assert.equal(currentLastComponent(choice, choice.owner), choice);
  }
});

test("late choices from another document or macro scope cannot change the tool", () =>
{
  const choice = { owner: "document-1:[]", tool: "model:357", name: "Comparator" };
  for (const owner of [undefined, "document-2:[]", "document-1:[macro]"])
  {
    assert.throws(() => currentLastComponent(choice, owner), /circuit or scope changed/);
  }
});
