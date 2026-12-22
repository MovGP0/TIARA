const assert = require("node:assert/strict");
const { test } = require("node:test");
const { chooseIntegration, integrationOrders } = require("../src/steady-state-analysis/domain.ts");

test("steady-state integration lists contain the exact reference orders", () =>
{
  assert.deepEqual(integrationOrders("trapezoidal"), [1, 2]);
  assert.deepEqual(integrationOrders("gear"), [1, 2, 3, 4, 5, 6]);
});

test("changing integration method resets order two and preserves every other edit", () =>
{
  const current = {
    values: ["0.25", "2", "4", "0.5"], transientControl: "useInitialConditions", drawExcitation: true,
    integrationMethod: "gear", integrationOrder: 6, method: "broydenUpdateJacobian",
  };
  const before = structuredClone(current);
  for (const method of ["trapezoidal", "gear"])
  {
    assert.deepEqual(chooseIntegration(current, method), { ...before, integrationMethod: method, integrationOrder: 2 });
    assert.deepEqual(current, before);
  }
});
